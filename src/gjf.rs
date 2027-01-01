pub mod builder;
pub mod cleanups;
pub mod comments;
pub mod doc;
mod escapes;
pub mod imports;
pub mod input;
pub mod javadoc;
mod ordered;
pub mod output;
pub mod partial;
pub mod reflow;
pub mod unused_imports;
pub mod utf16;
pub mod visitor;
pub mod walk;
mod width;

use std::cell::{Cell, OnceCell};
use std::collections::HashMap;
use std::ops::Deref;
use std::rc::Rc;

use builder::{Builder, Op, Unformatted};
use input::{CommentKind, Input};
use ordered::{Ordered, order_imports};
use output::{JavaOutput, Lines, Pending};
use partial::Formatted;
use utf16::Utf16;
use visitor::{Marked, Thrown, Visitor};

use crate::lexer::token::Token;
use crate::parser::{self, ParseError, Unit};
use crate::pipeline::{LineColumn, Located, Position, Rejection, Text, TextStep, View};

#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub reflow_long_strings: bool,
}

struct Parsed {
    text: String,
    unit: Unit,
    tokens: Vec<Token>,
}

enum Parse {
    ImportsOrdered(Ordered),
    ImportsUnread(Rc<Parsed>),
}

impl Deref for Parse {
    type Target = Parsed;

    fn deref(&self) -> &Parsed {
        match self {
            Parse::ImportsOrdered(ordered) => ordered,
            Parse::ImportsUnread(unread) => unread,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Refused {
    text: String,
    error: ParseError,
}

enum Stepped {
    Parsed(Parse),
    Unparsed(String),
}

impl TryFrom<String> for Parsed {
    type Error = Refused;

    fn try_from(text: String) -> Result<Self, Refused> {
        match parser::parse(&text) {
            Ok(unit) => Ok(Parsed {
                tokens: unit.tokens(),
                text,
                unit,
            }),
            Err(error) => Err(Refused { text, error }),
        }
    }
}

impl TryFrom<Stepped> for Parse {
    type Error = Refused;

    fn try_from(stepped: Stepped) -> Result<Self, Refused> {
        match stepped {
            Stepped::Parsed(parse) => Ok(parse),
            Stepped::Unparsed(text) => {
                Parsed::try_from(text).map(|parsed| Parse::ImportsUnread(Rc::new(parsed)))
            }
        }
    }
}

impl Parse {
    fn stepped(self, text: String) -> Stepped {
        match text == self.text {
            true => Stepped::Parsed(self),
            false => Stepped::Unparsed(text),
        }
    }
}

pub struct Step<F>(F);

impl<F> Step<F>
where
    F: Fn(&str, &Utf16) -> Result<String, Located>,
{
    fn placed(&self, text: &Text, avoided: Vec<char>) -> Result<Text, Located> {
        let view = View::avoiding(text, &avoided)?;
        self.run(text, Some(&view), &view.string()(text), avoided)
    }

    fn run(
        &self,
        text: &Text,
        view: Option<&View>,
        string: &str,
        avoided: Vec<char>,
    ) -> Result<Text, Located> {
        let utf16 = Utf16 {
            view,
            ..Utf16::default()
        };
        let formatted = self.0(string, &utf16);
        match utf16.claimed.into_inner() {
            Some(claimed) => self.placed(text, [avoided, claimed].concat()),
            None => match view {
                None => formatted.map(Text::Paired),
                Some(view) => {
                    formatted
                        .map(|formatted| view.back()(&formatted))
                        .map_err(|located| Located {
                            message: view.back()(&located.message).to_string(),
                            ..located
                        })
                }
            },
        }
    }
}

impl<F> TextStep for Step<F>
where
    F: Fn(&str, &Utf16) -> Result<String, Located>,
{
    fn apply(&self, text: &Text) -> Result<Text, Located> {
        match text {
            Text::Paired(paired) => self.run(text, None, paired, Vec::new()),
            Text::Unpaired(_) => self.placed(text, Vec::new()),
        }
    }
}

pub fn step(options: Options) -> Step<impl Fn(&str, &Utf16) -> Result<String, Located>> {
    let last = Cell::new(None::<Parse>);
    Step(move |text: &str, utf16: &Utf16| {
        let Options {
            reflow_long_strings,
        } = options;
        let entering = match last.take() {
            Some(parse) => parse.stepped(text.to_owned()),
            None => Stepped::Unparsed(text.to_owned()),
        };
        let ordered = format(
            Parse::try_from(entering).map_err(|refused| utf16.located(refused))?,
            utf16,
        );
        let stepped = match reflow_long_strings {
            true => ordered.and_then(|ordered| reflow_strings(ordered, utf16)),
            false => ordered,
        };
        match stepped {
            Ok(Stepped::Parsed(parse)) => {
                let formatted = parse.text.clone();
                last.set(Some(parse));
                Ok(formatted)
            }
            Ok(Stepped::Unparsed(formatted)) => Ok(formatted),
            Err(Located {
                line_column,
                message,
            }) => Err(Located {
                line_column,
                message: match message.split_once('\n') {
                    Some((first, _)) => format!("{first} (...)"),
                    None => message,
                },
            }),
        }
    })
}

fn pass<'s>(cleaned: &'s Parse, input: Input<'s>, utf16: &Utf16) -> Result<Stepped, Located> {
    let formatted =
        format_cleaned(cleaned, input, utf16).map_err(|error| located_in(&cleaned.text, error))?;
    let replacements =
        formatted.replacements(&cleaned.text, std::iter::once((0, cleaned.text.len())))?;
    let text = reflow::apply(&cleaned.text, &replacements);
    match (text == cleaned.text, cleaned) {
        (true, Parse::ImportsOrdered(ordered)) => {
            Ok(Stepped::Parsed(Parse::ImportsOrdered(ordered.clone())))
        }
        (true, Parse::ImportsUnread(unread)) => order_imports(unread, || formatted.input.toks),
        (false, Parse::ImportsOrdered(_) | Parse::ImportsUnread(_)) => {
            let reparsed =
                Rc::new(Parsed::try_from(text).map_err(|refused| utf16.located(refused))?);
            order_imports(&reparsed, || {
                let (toks, _, _) = input::toks(&reparsed.text, &reparsed.tokens);
                toks
            })
        }
    }
}

const TERRIBLY_WRONG: &str = "Something has gone terribly wrong. We planned to make the below formatting change, but have aborted because";

fn reflow_strings(ordered: Stepped, utf16: &Utf16) -> Result<Stepped, Located> {
    let text = match &ordered {
        Stepped::Parsed(parse) => &parse.text,
        Stepped::Unparsed(text) => text,
    };
    let too_long = text.lines().any(|line| line.encode_utf16().count() > 100);
    if !too_long {
        return Ok(ordered);
    }
    let parse = Parse::try_from(ordered).map_err(|refused| utf16.located(refused))?;
    let replacements = reflow::wrap(&parse.text, &parse.unit.unit);
    if replacements.is_empty() {
        return Ok(Stepped::Parsed(parse));
    }
    let ranges = replacements.iter().map(|(range, _)| *range);
    let first_pass = reflow::apply(
        &parse.text,
        &format_cleaned(&parse, input::build(&parse.text, &parse.tokens), utf16)
            .map_err(|error| located_in(&parse.text, error))?
            .replacements(&parse.text, ranges)?,
    );
    let (parse, replacements) = match parse.stepped(first_pass) {
        Stepped::Parsed(parse) => (parse, replacements),
        Stepped::Unparsed(first_pass) => {
            let parsed = Parsed::try_from(first_pass).map_err(|refused| utf16.located(refused))?;
            let replacements = reflow::wrap(&parsed.text, &parsed.unit.unit);
            (Parse::ImportsUnread(Rc::new(parsed)), replacements)
        }
    };
    let wrapped = reflow::apply(&parse.text, &replacements);
    if wrapped == parse.text {
        return Ok(Stepped::Parsed(parse));
    }
    let reparsed = parser::parse(&wrapped).map_err(|error| {
        let located = utf16.located(Refused {
            text: wrapped.clone(),
            error,
        });
        let diagnostic = Located {
            message: format!("error: {}", located.message),
            ..located
        };
        Located {
            line_column: None,
            message: format!(
                "{TERRIBLY_WRONG} it would produce code that does not parse ({diagnostic}). (...)"
            ),
        }
    })?;
    match reflow::folded(&parse.text, &parse.unit) == reflow::folded(&wrapped, &reparsed) {
        true => Ok(Stepped::Unparsed(wrapped)),
        false => Err(Located {
            line_column: None,
            message: format!("{TERRIBLY_WRONG} it would unexpectedly change the AST. (...)"),
        }),
    }
}

fn located_in(text: &str, unformatted: Unformatted) -> Located {
    let lines = text
        .strip_suffix("\r\n")
        .or_else(|| text.strip_suffix(['\n', '\r']))
        .unwrap_or(text);
    match unformatted {
        Unformatted::Rejected { offset, message } => {
            let within = offset.min(lines.len());
            let located = Located::at(
                lines,
                Rejection {
                    position: Position::Offset(within),
                    message,
                },
            );
            Located {
                line_column: located.line_column.map(|place| LineColumn {
                    column: place.column + (offset - within),
                    ..place
                }),
                ..located
            }
        }
        Unformatted::Unsynced => {
            let breaks = lines.matches(['\n', '\r']).count() - lines.matches("\r\n").count();
            Located {
                line_column: None,
                message: format!("Index -1 out of bounds for length {} (...)", breaks + 1),
            }
        }
        Unformatted::RejectedAt(located) => located,
    }
}

fn format(parse: Parse, utf16: &Utf16) -> Result<Stepped, Located> {
    let clean = cleanups::ast_cleanups(&parse.text, &parse.unit, &parse.tokens);
    let reparsed = |text: String| -> Result<Stepped, Located> {
        let cleaned = Parse::ImportsUnread(Rc::new(
            Parsed::try_from(text).map_err(|refused| utf16.located(refused))?,
        ));
        pass(
            &cleaned,
            input::build(&cleaned.text, &cleaned.tokens),
            utf16,
        )
    };
    match clean == parse.text {
        true => {
            drop(clean);
            let input = input::build(&parse.text, &parse.tokens);
            let ordered = cleanups::in_jls_order(&parse.text, &input);
            match ordered == parse.text {
                true => pass(&parse, input, utf16),
                false => reparsed(ordered),
            }
        }
        false => {
            let ordered = cleanups::reorder_modifiers(&parse.text, &parse.tokens, &clean)
                .map_err(|error| located_in(&clean, error))?;
            drop(parse);
            reparsed(ordered)
        }
    }
}

fn format_cleaned<'s>(
    parsed: &Parsed,
    input: Input<'s>,
    utf16: &Utf16,
) -> Result<Formatted<'s>, Unformatted> {
    let mut visitor = Visitor {
        builder: Builder::from(&input),
        source: &parsed.text,
        decoded: &parsed.unit.text,
        hug_points: std::collections::HashMap::new(),
        not_huggable: std::collections::HashSet::new(),
        type_annotations: std::collections::HashSet::new(),
        markdown_positions: std::collections::HashMap::new(),
        enclosing: visitor::Enclosing::Declaration,
        utf16,
    };
    visitor.compilation_unit(&parsed.unit.unit)?;
    visitor.builder.add(Op::Sync(parsed.text.len()))?;
    let builder::Document {
        doc,
        blank_lines,
        regions,
    } = visitor.builder.build()?;
    let documented: Vec<(usize, Result<String, Thrown>)> = input
        .toks
        .iter()
        .filter_map(|tok| match tok.comment()? {
            CommentKind::Doc => {
                let text = javadoc::text::classic_comment_text(tok.text)
                    .ok_or_else(|| Thrown::Unclosed(tok.text.to_owned()));
                Some((tok.position, text))
            }
            CommentKind::MarkdownDoc | CommentKind::Line | CommentKind::Block => None,
        })
        .collect();
    let javadocs: HashMap<
        usize,
        Result<Result<Vec<javadoc::lexer::Token>, javadoc::lexer::Refused>, &Thrown>,
    > = documented
        .iter()
        .map(|(position, text)| {
            let lexed = text
                .as_ref()
                .map(|text| javadoc::lexer::lex(text, javadoc::lexer::Flavor::Classic));
            (*position, lexed)
        })
        .collect();
    let thrown = OnceCell::new();
    let rewrite = |text: &str, position: usize, max_width: usize, column: usize| {
        let throw = |error: &Thrown| {
            thrown.get_or_init(|| Unformatted::from(error));
            text.to_owned()
        };
        let written = |lexed: &Result<Vec<javadoc::lexer::Token>, javadoc::lexer::Refused>,
                       flavor: javadoc::lexer::Flavor| match lexed {
            Ok(tokens) => javadoc::writer::render(tokens, flavor, column, max_width),
            Err(javadoc::lexer::Refused::Unbalanced) => text.to_owned(),
            Err(javadoc::lexer::Refused::Unverified) => throw(&Thrown::Unverified),
            Err(javadoc::lexer::Refused::Unconsumed(token)) => {
                throw(&Thrown::Unconsumed(token.clone()))
            }
        };
        match visitor.markdown_positions.get(&position) {
            Some(Ok(Marked::Javadoc {
                text: comment,
                positions,
            })) => {
                let flavor = javadoc::lexer::Flavor::Markdown(positions);
                written(&javadoc::lexer::lex(comment, flavor), flavor)
            }
            Some(Ok(Marked::Unsupported)) => text.to_owned(),
            Some(Ok(Marked::LineComment)) => text
                .split('\n')
                .map(|line| {
                    line.trim_matches(char::is_whitespace)
                        .trim_matches(|c: char| c <= ' ')
                })
                .collect::<Vec<_>>()
                .join(&format!("\n{}", " ".repeat(column))),
            Some(Err(error)) => throw(error),
            None => match javadocs.get(&position) {
                Some(Ok(lexed)) => {
                    let formatted = written(lexed, javadoc::lexer::Flavor::Classic);
                    comments::rewrite(&formatted, max_width, column)
                }
                Some(Err(error)) => throw(error),
                None => comments::rewrite(text, max_width, column),
            },
        }
    };
    let layout = doc::solve(&doc, 100, &rewrite);
    if let Some(error) = thrown.into_inner() {
        return Err(error);
    }
    let mut output = JavaOutput {
        input_lines: input.line_ranges.clone(),
        blank_lines,
        taken: layout.taken.clone(),
        pending: Pending::default(),
        eof: input.eof.index,
    };
    layout.replay(&mut output);
    Ok(Formatted {
        lines: Lines::from(output),
        input,
        regions,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser;
    use crate::parser::compilation_unit::Item;
    use crate::parser::declarations::{Initializer, Member};
    use crate::parser::lambdas::Parameters;
    use crate::parser::operators::{Operand, Operation};
    use crate::parser::type_declarations::Form;

    #[test]
    fn when_format_with_oracle_fixtures_then_returns_what_google_java_format_returns() {
        let cases = [
            (
                include_str!("../tests/fixtures/gjf/decl-type-annotation-array-values/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/decl-type-annotation-array-values/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/decl-annotation-array-creation-value-rows/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/decl-annotation-array-creation-value-rows/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/decl-annotation-named-array-creation-value-rows/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/decl-annotation-named-array-creation-value-rows/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/decl-annotation-array-creation-enclosed-values/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/decl-annotation-array-creation-enclosed-values/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/decl-annotation-default-array-creations/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/decl-annotation-default-array-creations/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/decl-annotation-default-array-creations-after-comments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/decl-annotation-default-array-creations-after-comments/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/decl-annotation-default-array-creations-enclosed/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/decl-annotation-default-array-creations-enclosed/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/comment-block-lines-before-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/comment-block-lines-before-block-lambda/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/comment-block-lines-before-block-lambda-and-argument/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/comment-block-lines-before-block-lambda-and-argument/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/comment-block-lines-before-expression-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/comment-block-lines-before-expression-lambda/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/comment-block-lines-in-lambda-parameters/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/comment-block-lines-in-lambda-parameters/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/lambda-parameter-primitive-selects/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/lambda-parameter-primitive-selects/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/lambda-parameter-var-select-named-var/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/lambda-parameter-var-select-named-var/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/lambda-parameter-var-generic-named-var/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/lambda-parameter-var-generic-named-var/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/catch-parameter-var-select-named-var/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/catch-parameter-var-select-named-var/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/variable-var-select-named-var/input.java"),
                include_str!("../tests/fixtures/gjf/variable-var-select-named-var/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/pattern-var-type-named-var/input.java"),
                include_str!("../tests/fixtures/gjf/pattern-var-type-named-var/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/type-test-var-array-select/input.java"),
                include_str!("../tests/fixtures/gjf/type-test-var-array-select/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/parameter-primitive-selects/input.java"),
                include_str!("../tests/fixtures/gjf/parameter-primitive-selects/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-annotated-name-selects/input.java"),
                include_str!("../tests/fixtures/gjf/expr-annotated-name-selects/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-annotated-name-suffixes/input.java"),
                include_str!("../tests/fixtures/gjf/expr-annotated-name-suffixes/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-annotated-name-segments/input.java"),
                include_str!("../tests/fixtures/gjf/expr-annotated-name-segments/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/annotated-super-method-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/annotated-super-method-reference-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/annotated-this-method-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/annotated-this-method-reference-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/annotated-name-method-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/annotated-name-method-reference-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/annotated-generic-name-method-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/annotated-generic-name-method-reference-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/annotated-twice-method-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/annotated-twice-method-reference-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/annotated-type-arguments-method-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/annotated-type-arguments-method-reference-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/annotated-literal-method-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/annotated-literal-method-reference-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/annotated-lambda-method-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/annotated-lambda-method-reference-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/annotated-primitive-method-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/annotated-primitive-method-reference-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/annotated-generic-void-method-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/annotated-generic-void-method-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/annotated-generic-primitive-method-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/annotated-generic-primitive-method-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/decl-field-annotated-type-dimension/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/decl-field-annotated-type-dimension/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/decl-field-annotated-name-dimension/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/decl-field-annotated-name-dimension/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/decl-field-annotated-dimensions-around-name/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/decl-field-annotated-dimensions-around-name/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/decl-field-annotated-dimension-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/decl-field-annotated-dimension-after-newline/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/instanceof-long-array-type/input.java"),
                include_str!("../tests/fixtures/gjf/instanceof-long-array-type/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/case-label-long-array-type/input.java"),
                include_str!("../tests/fixtures/gjf/case-label-long-array-type/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/record-pattern-long-array-type/input.java"),
                include_str!("../tests/fixtures/gjf/record-pattern-long-array-type/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/catch-union-long-array-type/input.java"),
                include_str!("../tests/fixtures/gjf/catch-union-long-array-type/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-fields-long-array-type/input.java"),
                include_str!("../tests/fixtures/gjf/decl-fields-long-array-type/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/local-long-array-type-of-several-declarators/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/local-long-array-type-of-several-declarators/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-fields-annotated-dimensions/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/decl-fields-annotated-dimensions/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/annotated-generic-primitive-array-method-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/annotated-generic-primitive-array-method-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/annotated-generic-class-array-method-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/annotated-generic-class-array-method-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/decl-annotated-varargs-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/decl-annotated-varargs-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/decl-parameter-annotated-dimensions/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/decl-parameter-annotated-dimensions/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-qualified-receiver-parameter/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/decl-qualified-receiver-parameter/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-qualified-receiver-comments/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/decl-qualified-receiver-comments/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-qualified-receiver-long/input.java"),
                include_str!("../tests/fixtures/gjf/decl-qualified-receiver-long/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-receiver-comment-after-type/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/decl-receiver-comment-after-type/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-receiver-parameter/input.java"),
                include_str!("../tests/fixtures/gjf/decl-receiver-parameter/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/decl-varargs-javadoc-before-ellipsis/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/decl-varargs-javadoc-before-ellipsis/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-void-parameter/input.java"),
                include_str!("../tests/fixtures/gjf/decl-void-parameter/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/annotated-generic-local-class-method-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/annotated-generic-local-class-method-after-newline/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-if-else-unbraced/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-if-else-unbraced/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-do-unbraced/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-do-unbraced/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-labeled-expression/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-labeled-expression/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-for-expression-lists/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-for-expression-lists/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-annotated-multi-catch/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-annotated-multi-catch/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-try-finally-multi-catch/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-try-finally-multi-catch/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/try-catch-array-parameter/input.java"),
                include_str!("../tests/fixtures/gjf/try-catch-array-parameter/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/accept-yield-statement-outside-switch/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/accept-yield-statement-outside-switch/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/local-final-annotated-multiple-declarators/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/local-final-annotated-multiple-declarators/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/local-type-annotated-multiple-declarators/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/local-type-annotated-multiple-declarators/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/local-imported-type-annotation-declarators/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/local-imported-type-annotation-declarators/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/local-annotated-multiple-declarators/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/local-annotated-multiple-declarators/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/stmt-try-resource-expression-trailing-semicolon/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/stmt-try-resource-expression-trailing-semicolon/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-try-resource-declarator-dims/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/stmt-try-resource-declarator-dims/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/try-resource-comment-after-array-type/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/try-resource-comment-after-array-type/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/try-resource-comment-after-type/input.java"),
                include_str!("../tests/fixtures/gjf/try-resource-comment-after-type/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/try-resource-long-array-type/input.java"),
                include_str!("../tests/fixtures/gjf/try-resource-long-array-type/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/void-final-local-after-newline/input.java"),
                include_str!("../tests/fixtures/gjf/void-final-local-after-newline/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/record-component-annotated-dims/input.java"),
                include_str!("../tests/fixtures/gjf/record-component-annotated-dims/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/record-component-annotated-varargs/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/record-component-annotated-varargs/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-primaries-in-declarators/input.java"),
                include_str!("../tests/fixtures/gjf/expr-primaries-in-declarators/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-parenthesized-primaries/input.java"),
                include_str!("../tests/fixtures/gjf/expr-parenthesized-primaries/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/lambda-varargs-parameters/input.java"),
                include_str!("../tests/fixtures/gjf/lambda-varargs-parameters/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/lambda-typed-parameters/input.java"),
                include_str!("../tests/fixtures/gjf/lambda-typed-parameters/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/lambda-annotated-varargs-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/lambda-annotated-varargs-parameter-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/lambda-annotated-varargs-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/lambda-annotated-varargs-parameter-after-comment/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/anonymous-class-annotated-field-dimension/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/anonymous-class-annotated-field-dimension/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/anonymous-class-method-annotations-after-type-parameters/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/anonymous-class-method-annotations-after-type-parameters/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/type-annotation-values/input.java"),
                include_str!("../tests/fixtures/gjf/type-annotation-values/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/type-annotation-array-creation-values/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/type-annotation-array-creation-values/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/type-annotation-sized-array-creation-values/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/type-annotation-sized-array-creation-values/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/decl-annotation-array-creation-values/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/decl-annotation-array-creation-values/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/instanceof-binding-annotation-array-creation-value/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/instanceof-binding-annotation-array-creation-value/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/instanceof-void-record-pattern/input.java"),
                include_str!("../tests/fixtures/gjf/instanceof-void-record-pattern/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/instanceof-array-select-forms/input.java"),
                include_str!("../tests/fixtures/gjf/instanceof-array-select-forms/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/instanceof-annotated-array-generic-type/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/instanceof-annotated-array-generic-type/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/instanceof-annotated-member-type/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/instanceof-annotated-member-type/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/instanceof-annotated-member-select/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/instanceof-annotated-member-select/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/annotated-member-name-chain-types/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/annotated-member-name-chain-types/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/instanceof-primitive-select/input.java"),
                include_str!("../tests/fixtures/gjf/instanceof-primitive-select/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/instanceof-primitive-type/input.java"),
                include_str!("../tests/fixtures/gjf/instanceof-primitive-type/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/instanceof-annotated-primitive-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/instanceof-annotated-primitive-select/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/void-instanceof-pattern-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/void-instanceof-pattern-after-newline/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/case-label-void-pattern/input.java"),
                include_str!("../tests/fixtures/gjf/case-label-void-pattern/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/instanceof-generic-array-method-reference-patterns/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/instanceof-generic-array-method-reference-patterns/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/instanceof-generic-array-method-reference-operators/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/instanceof-generic-array-method-reference-operators/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/instanceof-annotated-method-reference-operator-patterns/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/instanceof-annotated-method-reference-operator-patterns/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/instanceof-method-reference-operator-patterns/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/instanceof-method-reference-operator-patterns/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/instanceof-generic-array-method-reference-selectors/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/instanceof-generic-array-method-reference-selectors/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/instanceof-generic-member-array-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/instanceof-generic-member-array-method-reference/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/instanceof-array-select-array-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/instanceof-array-select-array-method-reference/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/instanceof-annotation-array-method-reference-binding/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/instanceof-annotation-array-method-reference-binding/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/instanceof-annotated-generic-array-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/instanceof-annotated-generic-array-method-reference/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/instanceof-array-type-arguments-forms/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/instanceof-array-type-arguments-forms/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/case-label-void-record-pattern/input.java"),
                include_str!("../tests/fixtures/gjf/case-label-void-record-pattern/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/decl-modifier-annotation-array-creation-values/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/decl-modifier-annotation-array-creation-values/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-array-creations-annotated/input.java"),
                include_str!("../tests/fixtures/gjf/expr-array-creations-annotated/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/expr-array-creation-annotated-empty-dimension/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/expr-array-creation-annotated-empty-dimension/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/types-typed-arguments/input.java"),
                include_str!("../tests/fixtures/gjf/types-typed-arguments/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/types-argument-member-select/input.java"),
                include_str!("../tests/fixtures/gjf/types-argument-member-select/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/types-void-argument/input.java"),
                include_str!("../tests/fixtures/gjf/types-void-argument/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-instanceof-void-member-types/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/expr-instanceof-void-member-types/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-instanceof-generic-array/input.java"),
                include_str!("../tests/fixtures/gjf/expr-instanceof-generic-array/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-switch-guard/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-switch-guard/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-jumps-in-block/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-jumps-in-block/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/imports-static-single/input.java"),
                include_str!("../tests/fixtures/gjf/imports-static-single/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/imports-static-type-wildcard/input.java"),
                include_str!("../tests/fixtures/gjf/imports-static-type-wildcard/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/modern-implicit-class-import/input.java"),
                include_str!("../tests/fixtures/gjf/modern-implicit-class-import/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/modern-implicit-class-members/input.java"),
                include_str!("../tests/fixtures/gjf/modern-implicit-class-members/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/modern-implicit-class-leading-semicolon/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/modern-implicit-class-leading-semicolon/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-type-parameter-annotations/input.java"),
                include_str!("../tests/fixtures/gjf/decl-type-parameter-annotations/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-varargs-annotations/input.java"),
                include_str!("../tests/fixtures/gjf/decl-varargs-annotations/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/modern-record-empty-compact-constructor/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/modern-record-empty-compact-constructor/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/record-compact-constructor-type-parameters/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/record-compact-constructor-type-parameters/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/record-compact-constructor-type-parameters-other-name/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/record-compact-constructor-type-parameters-other-name/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/imports-module-single/input.java"),
                include_str!("../tests/fixtures/gjf/imports-module-single/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/cleanup-enum-constant-body/input.java"),
                include_str!("../tests/fixtures/gjf/cleanup-enum-constant-body/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/imports-module-type-annotation/input.java"),
                include_str!("../tests/fixtures/gjf/imports-module-type-annotation/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/imports-single-name-wildcard/input.java"),
                include_str!("../tests/fixtures/gjf/imports-single-name-wildcard/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/accept-implicit-class-field/input.java"),
                include_str!("../tests/fixtures/gjf/accept-implicit-class-field/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/comment-between-members/input.java"),
                include_str!("../tests/fixtures/gjf/comment-between-members/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/comment-block/input.java"),
                include_str!("../tests/fixtures/gjf/comment-block/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/comment-block-indent/input.java"),
                include_str!("../tests/fixtures/gjf/comment-block-indent/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/comment-end-of-file/input.java"),
                include_str!("../tests/fixtures/gjf/comment-end-of-file/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/comment-header/input.java"),
                include_str!("../tests/fixtures/gjf/comment-header/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/comment-in-arguments/input.java"),
                include_str!("../tests/fixtures/gjf/comment-in-arguments/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/comment-in-empty-block/input.java"),
                include_str!("../tests/fixtures/gjf/comment-in-empty-block/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/comment-in-expression/input.java"),
                include_str!("../tests/fixtures/gjf/comment-in-expression/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/comment-javadoc-like/input.java"),
                include_str!("../tests/fixtures/gjf/comment-javadoc-like/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/comment-line/input.java"),
                include_str!("../tests/fixtures/gjf/comment-line/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/comment-long-line/input.java"),
                include_str!("../tests/fixtures/gjf/comment-long-line/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/comment-positions/input.java"),
                include_str!("../tests/fixtures/gjf/comment-positions/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-annotation-arguments/input.java"),
                include_str!("../tests/fixtures/gjf/decl-annotation-arguments/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-annotation-arrays/input.java"),
                include_str!("../tests/fixtures/gjf/decl-annotation-arrays/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-annotation-element-value-rows/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/decl-annotation-element-value-rows/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-annotation-members/input.java"),
                include_str!("../tests/fixtures/gjf/decl-annotation-members/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-annotation-type/input.java"),
                include_str!("../tests/fixtures/gjf/decl-annotation-type/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-annotations/input.java"),
                include_str!("../tests/fixtures/gjf/decl-annotations/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-blank-lines/input.java"),
                include_str!("../tests/fixtures/gjf/decl-blank-lines/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-class-modifiers/input.java"),
                include_str!("../tests/fixtures/gjf/decl-class-modifiers/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-constructor/input.java"),
                include_str!("../tests/fixtures/gjf/decl-constructor/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-enum/input.java"),
                include_str!("../tests/fixtures/gjf/decl-enum/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-enum-forms/input.java"),
                include_str!("../tests/fixtures/gjf/decl-enum-forms/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-field-forms/input.java"),
                include_str!("../tests/fixtures/gjf/decl-field-forms/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-fields/input.java"),
                include_str!("../tests/fixtures/gjf/decl-fields/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-generics/input.java"),
                include_str!("../tests/fixtures/gjf/decl-generics/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-interface/input.java"),
                include_str!("../tests/fixtures/gjf/decl-interface/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-long-signature/input.java"),
                include_str!("../tests/fixtures/gjf/decl-long-signature/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-method-forms/input.java"),
                include_str!("../tests/fixtures/gjf/decl-method-forms/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-methods/input.java"),
                include_str!("../tests/fixtures/gjf/decl-methods/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-nested-classes/input.java"),
                include_str!("../tests/fixtures/gjf/decl-nested-classes/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-package-annotations/input.java"),
                include_str!("../tests/fixtures/gjf/decl-package-annotations/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-type-clauses/input.java"),
                include_str!("../tests/fixtures/gjf/decl-type-clauses/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-assignment-ops/input.java"),
                include_str!("../tests/fixtures/gjf/expr-assignment-ops/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-binary-long/input.java"),
                include_str!("../tests/fixtures/gjf/expr-binary-long/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-dotted-chains/input.java"),
                include_str!("../tests/fixtures/gjf/expr-dotted-chains/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-flogger-chain/input.java"),
                include_str!("../tests/fixtures/gjf/expr-flogger-chain/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-format-escapes/input.java"),
                include_str!("../tests/fixtures/gjf/expr-format-escapes/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-long-arguments/input.java"),
                include_str!("../tests/fixtures/gjf/expr-long-arguments/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-item-size-units/input.java"),
                include_str!("../tests/fixtures/gjf/expr-item-size-units/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-nested-calls/input.java"),
                include_str!("../tests/fixtures/gjf/expr-nested-calls/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-operator-precedence/input.java"),
                include_str!("../tests/fixtures/gjf/expr-operator-precedence/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-tabular-arguments/input.java"),
                include_str!("../tests/fixtures/gjf/expr-tabular-arguments/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-tabular-typed-arguments/input.java"),
                include_str!("../tests/fixtures/gjf/expr-tabular-typed-arguments/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/expr-tabular-rows-without-trailing-comma/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/expr-tabular-rows-without-trailing-comma/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-unary/input.java"),
                include_str!("../tests/fixtures/gjf/expr-unary/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/modern-implicit-class/input.java"),
                include_str!("../tests/fixtures/gjf/modern-implicit-class/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/modern-sealed/input.java"),
                include_str!("../tests/fixtures/gjf/modern-sealed/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-local-vars/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-local-vars/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-return-long/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-return-long/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-if-else/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-if-else/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-empty-blocks/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-empty-blocks/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/comment-before-else/input.java"),
                include_str!("../tests/fixtures/gjf/comment-before-else/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-loops/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-loops/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-labels/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-labels/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-try/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-try/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-switch-old/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-switch-old/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/comment-in-switch/input.java"),
                include_str!("../tests/fixtures/gjf/comment-in-switch/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/string-switch-case/input.java"),
                include_str!("../tests/fixtures/gjf/string-switch-case/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-synchronized/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-synchronized/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-assert-plain/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-assert-plain/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-synchronized-wrap/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-synchronized-wrap/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-local-class-plain/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-local-class-plain/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-lambda/input.java"),
                include_str!("../tests/fixtures/gjf/expr-lambda/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-method-ref/input.java"),
                include_str!("../tests/fixtures/gjf/expr-method-ref/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-array-access/input.java"),
                include_str!("../tests/fixtures/gjf/expr-array-access/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-array-access-anonymous-class/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/expr-array-access-anonymous-class/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-field-selects/input.java"),
                include_str!("../tests/fixtures/gjf/expr-field-selects/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-typed-calls/input.java"),
                include_str!("../tests/fixtures/gjf/expr-typed-calls/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-typed-generic-calls/input.java"),
                include_str!("../tests/fixtures/gjf/expr-typed-generic-calls/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-node-generic-calls/input.java"),
                include_str!("../tests/fixtures/gjf/expr-node-generic-calls/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-primary-selects/input.java"),
                include_str!("../tests/fixtures/gjf/expr-primary-selects/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-super-selects/input.java"),
                include_str!("../tests/fixtures/gjf/expr-super-selects/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-qualified-this-selects/input.java"),
                include_str!("../tests/fixtures/gjf/expr-qualified-this-selects/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-qualified-super-selects/input.java"),
                include_str!("../tests/fixtures/gjf/expr-qualified-super-selects/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-qualified-super-suffixes/input.java"),
                include_str!("../tests/fixtures/gjf/expr-qualified-super-suffixes/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/expr-qualified-super-reference-selects/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/expr-qualified-super-reference-selects/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-reference-selects/input.java"),
                include_str!("../tests/fixtures/gjf/expr-reference-selects/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-rest-super-calls/input.java"),
                include_str!("../tests/fixtures/gjf/expr-rest-super-calls/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-class-literal-selects/input.java"),
                include_str!("../tests/fixtures/gjf/expr-class-literal-selects/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-basic-type-selects/input.java"),
                include_str!("../tests/fixtures/gjf/expr-basic-type-selects/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-named-qualifier-selects/input.java"),
                include_str!("../tests/fixtures/gjf/expr-named-qualifier-selects/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-generic-qualifier-references/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/expr-generic-qualifier-references/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-generic-qualifier-types/input.java"),
                include_str!("../tests/fixtures/gjf/expr-generic-qualifier-types/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-generic-member-qualifiers/input.java"),
                include_str!("../tests/fixtures/gjf/expr-generic-member-qualifiers/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/expr-qualified-creation-after-selects/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/expr-qualified-creation-after-selects/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-qualified-creation-selects/input.java"),
                include_str!("../tests/fixtures/gjf/expr-qualified-creation-selects/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-argument-analyses/input.java"),
                include_str!("../tests/fixtures/gjf/expr-argument-analyses/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-typed-creator-arguments/input.java"),
                include_str!("../tests/fixtures/gjf/expr-typed-creator-arguments/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-typed-creator-type-arguments/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/expr-typed-creator-type-arguments/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-typed-creator-class-types/input.java"),
                include_str!("../tests/fixtures/gjf/expr-typed-creator-class-types/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/void-creator-type-argument-annotated-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/void-creator-type-argument-annotated-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/expr-node-anonymous-creation-selects/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/expr-node-anonymous-creation-selects/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-method-reference-qualifiers/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/expr-method-reference-qualifiers/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/cleanup-lambda-parens/input.java"),
                include_str!("../tests/fixtures/gjf/cleanup-lambda-parens/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/cleanup-enum-constant-arguments/input.java"),
                include_str!("../tests/fixtures/gjf/cleanup-enum-constant-arguments/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-lambda-hug-call/input.java"),
                include_str!("../tests/fixtures/gjf/expr-lambda-hug-call/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-lambda-hug-chain/input.java"),
                include_str!("../tests/fixtures/gjf/expr-lambda-hug-chain/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-lambda-params/input.java"),
                include_str!("../tests/fixtures/gjf/expr-lambda-params/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-new-array/input.java"),
                include_str!("../tests/fixtures/gjf/expr-new-array/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-switch-arrow/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-switch-arrow/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-assert-throw/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-assert-throw/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-new-class/input.java"),
                include_str!("../tests/fixtures/gjf/expr-new-class/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-casts/input.java"),
                include_str!("../tests/fixtures/gjf/expr-casts/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-instanceof-type/input.java"),
                include_str!("../tests/fixtures/gjf/expr-instanceof-type/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-ternary/input.java"),
                include_str!("../tests/fixtures/gjf/expr-ternary/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-method-chain/input.java"),
                include_str!("../tests/fixtures/gjf/expr-method-chain/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-anonymous-chain-head/input.java"),
                include_str!("../tests/fixtures/gjf/expr-anonymous-chain-head/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-anonymous-indexed-chain-head/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/expr-anonymous-indexed-chain-head/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-simple/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-simple/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-empty/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-empty/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-one-line-tag/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-one-line-tag/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-field/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-field/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-paragraphs/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-paragraphs/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-blank-lines/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-blank-lines/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-params/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-params/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-wrap/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-wrap/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-lists/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-lists/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-pre/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-pre/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-code/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-code/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-html-entities/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-html-entities/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/imports-javadoc-use/input.java"),
                include_str!("../tests/fixtures/gjf/imports-javadoc-use/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-markdown-bare/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-markdown-bare/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-markdown-short/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-markdown-short/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-markdown-text/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-markdown-text/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-markdown-paragraphs/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-markdown-paragraphs/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-markdown-heading/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-markdown-heading/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-markdown-setext-heading/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-markdown-setext-heading/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-markdown-thematic-break/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-markdown-thematic-break/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-markdown-indented-code/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-markdown-indented-code/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-markdown-link-definition/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/javadoc-markdown-link-definition/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-markdown-code-span/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-markdown-code-span/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-markdown-lists/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-markdown-lists/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-markdown-blockquote/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-markdown-blockquote/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-markdown-fenced-code/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-markdown-fenced-code/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-markdown-table/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-markdown-table/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-literal-lt/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-literal-lt/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-snippet/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-snippet/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-table/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-table/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-blockquote/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-blockquote/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-headers/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-headers/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-br/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-br/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-html-comment/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-html-comment/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-link/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-link/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-moe-strip/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-moe-strip/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/type-use-jspecify-method/input.java"),
                include_str!("../tests/fixtures/gjf/type-use-jspecify-method/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/type-use-checker-method/input.java"),
                include_str!("../tests/fixtures/gjf/type-use-checker-method/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/type-use-field/input.java"),
                include_str!("../tests/fixtures/gjf/type-use-field/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/type-use-local/input.java"),
                include_str!("../tests/fixtures/gjf/type-use-local/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/type-use-parameter/input.java"),
                include_str!("../tests/fixtures/gjf/type-use-parameter/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/type-use-type-parameters/input.java"),
                include_str!("../tests/fixtures/gjf/type-use-type-parameters/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/type-use-other-package/input.java"),
                include_str!("../tests/fixtures/gjf/type-use-other-package/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/string-text-block/input.java"),
                include_str!("../tests/fixtures/gjf/string-text-block/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/string-text-block-in-call/input.java"),
                include_str!("../tests/fixtures/gjf/string-text-block-in-call/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/modern-text-block-indent/input.java"),
                include_str!("../tests/fixtures/gjf/modern-text-block-indent/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/modern-record/input.java"),
                include_str!("../tests/fixtures/gjf/modern-record/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/modern-generic-record/input.java"),
                include_str!("../tests/fixtures/gjf/modern-generic-record/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/stmt-local-class/input.java"),
                include_str!("../tests/fixtures/gjf/stmt-local-class/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/modern-switch-expression/input.java"),
                include_str!("../tests/fixtures/gjf/modern-switch-expression/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/modern-yield/input.java"),
                include_str!("../tests/fixtures/gjf/modern-yield/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/modern-record-pattern/input.java"),
                include_str!("../tests/fixtures/gjf/modern-record-pattern/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/modern-enhanced-for-pattern/input.java"),
                include_str!("../tests/fixtures/gjf/modern-enhanced-for-pattern/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/modern-unnamed/input.java"),
                include_str!("../tests/fixtures/gjf/modern-unnamed/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/modern-var/input.java"),
                include_str!("../tests/fixtures/gjf/modern-var/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-instanceof/input.java"),
                include_str!("../tests/fixtures/gjf/expr-instanceof/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/modern-module/input.java"),
                include_str!("../tests/fixtures/gjf/modern-module/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/string-annotation-value/input.java"),
                include_str!("../tests/fixtures/gjf/string-annotation-value/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/string-char-literals/input.java"),
                include_str!("../tests/fixtures/gjf/string-char-literals/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/string-concat-in-args/input.java"),
                include_str!("../tests/fixtures/gjf/string-concat-in-args/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/string-concat-long/input.java"),
                include_str!("../tests/fixtures/gjf/string-concat-long/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/string-empty/input.java"),
                include_str!("../tests/fixtures/gjf/string-empty/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/string-escapes/input.java"),
                include_str!("../tests/fixtures/gjf/string-escapes/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/string-in-call-long/input.java"),
                include_str!("../tests/fixtures/gjf/string-in-call-long/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/string-long-literal/input.java"),
                include_str!("../tests/fixtures/gjf/string-long-literal/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/string-long-no-spaces/input.java"),
                include_str!("../tests/fixtures/gjf/string-long-no-spaces/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/decl-annotation-between-modifiers/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/decl-annotation-between-modifiers/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-tabular-split-operators/input.java"),
                include_str!("../tests/fixtures/gjf/expr-tabular-split-operators/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/string-escaped-quote/input.java"),
                include_str!("../tests/fixtures/gjf/string-escaped-quote/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/expr-type-prefix-supplementary/input.java"),
                include_str!("../tests/fixtures/gjf/expr-type-prefix-supplementary/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/cleanup-annotation-parens/input.java"),
                include_str!("../tests/fixtures/gjf/cleanup-annotation-parens/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/cleanup-empty-statements/input.java"),
                include_str!("../tests/fixtures/gjf/cleanup-empty-statements/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/cleanup-member-semicolons/input.java"),
                include_str!("../tests/fixtures/gjf/cleanup-member-semicolons/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/cleanup-modifier-order/input.java"),
                include_str!("../tests/fixtures/gjf/cleanup-modifier-order/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/cleanup-top-level-semicolons/input.java"),
                include_str!("../tests/fixtures/gjf/cleanup-top-level-semicolons/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/cleanup-escaped-modifier/input.java"),
                include_str!("../tests/fixtures/gjf/cleanup-escaped-modifier/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/types-annotated-arguments/input.java"),
                include_str!("../tests/fixtures/gjf/types-annotated-arguments/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/types-annotated-wildcard/input.java"),
                include_str!("../tests/fixtures/gjf/types-annotated-wildcard/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/types-annotated-generic-arguments/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/types-annotated-generic-arguments/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/primitive-cast-annotated-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/primitive-cast-annotated-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/primitive-cast-intersection-annotated-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/primitive-cast-intersection-annotated-after-newline/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/void-cast-annotated-after-comment/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/void-cast-annotated-after-comment/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/void-cast-annotated-after-newline/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/void-cast-annotated-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/void-cast-intersection-annotated-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/void-cast-intersection-annotated-after-comment/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/void-cast-intersection-annotated-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/void-cast-intersection-annotated-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/void-cast-intersection-annotations-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/void-cast-intersection-annotations-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/void-cast-intersection-first-annotated-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/void-cast-intersection-first-annotated-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/void-type-argument-annotated-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/void-type-argument-annotated-after-comment/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/void-type-argument-annotated-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/void-type-argument-annotated-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/void-type-parameter-bound-annotated-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/void-type-parameter-bound-annotated-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/void-wildcard-bound-annotated-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/void-wildcard-bound-annotated-after-comment/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/void-wildcard-bound-annotated-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/void-wildcard-bound-annotated-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/void-instanceof-annotated-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/void-instanceof-annotated-after-newline/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/void-method-type-argument-annotated-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/void-method-type-argument-annotated-after-comment/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/void-method-type-argument-annotated-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/void-method-type-argument-annotated-after-newline/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/instanceof-annotated-type/input.java"),
                include_str!("../tests/fixtures/gjf/instanceof-annotated-type/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/instanceof-generic-array-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/instanceof-generic-array-method-reference/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/cast-primitive-selects/input.java"),
                include_str!("../tests/fixtures/gjf/cast-primitive-selects/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/case-label-primitive-selects/input.java"),
                include_str!("../tests/fixtures/gjf/case-label-primitive-selects/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/method-type-parameters-annotated-member-return-type/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/method-type-parameters-annotated-member-return-type/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/try-resource-type-annotated-member/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/try-resource-type-annotated-member/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/empty-input/input.java"),
                include_str!("../tests/fixtures/gjf/empty-input/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/whitespace-spaces/input.java"),
                include_str!("../tests/fixtures/gjf/whitespace-spaces/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/whitespace-newlines/input.java"),
                include_str!("../tests/fixtures/gjf/whitespace-newlines/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/whitespace-form-feeds/input.java"),
                include_str!("../tests/fixtures/gjf/whitespace-form-feeds/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/semicolon-only/input.java"),
                include_str!("../tests/fixtures/gjf/semicolon-only/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/javadoc-wrap-wide-characters/input.java"),
                include_str!("../tests/fixtures/gjf/javadoc-wrap-wide-characters/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf/comment-line-wrap-wide-characters/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/comment-line-wrap-wide-characters/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/cleanup-kept-comments/input.java"),
                include_str!("../tests/fixtures/gjf/cleanup-kept-comments/expected.java"),
            ),
        ];
        for (input, expected) in cases {
            let parsed = Parsed::try_from(input.to_owned()).ok();

            let formatted = parsed.map(|parsed| {
                format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).map(|formatted| {
                    match formatted {
                        Stepped::Parsed(parse) => parse.text.clone(),
                        Stepped::Unparsed(text) => text,
                    }
                })
            });

            assert_eq!(formatted, Some(Ok(expected.to_owned())), "{input}");
        }
    }

    #[test]
    fn when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_message() {
        let cases = [
            (
                include_str!("../tests/fixtures/gjf/reject-annotated-segment-call/input.java"),
                include_str!("../tests/fixtures/gjf/reject-annotated-segment-call/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-chained-call/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-chained-call/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-qualified-call/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-qualified-call/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotations/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotations/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-value/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-value/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-pairs/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-pairs/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-array/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-array/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-nested/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-nested/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-integers/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-integers/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-texts/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-texts/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-text-block/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-text-block/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-calls/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-calls/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-doubles/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-doubles/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-floats/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-floats/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-hexadecimal-floats/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-hexadecimal-floats/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-empty/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-empty/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-unary/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-unary/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-binary/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-binary/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-conditional/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-conditional/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-parenthesized/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-parenthesized/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-casts/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-casts/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-generic-this-invocation/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-generic-this-invocation/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-generic-super-invocation/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-generic-super-invocation/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-typed-segment-call/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-typed-segment-call/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-typed-segment-class-literal/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-typed-segment-class-literal/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-nameless-lambda-parameter/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-nameless-lambda-parameter/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand-names/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand-names/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand-basics/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand-basics/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand-typed-names/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand-typed-names/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand-selectors/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand-selectors/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand-lambda/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-class-literals/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-class-literals/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-selectors/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-selectors/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-intersection-casts/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-intersection-casts/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-void-casts/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-void-casts/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-casts/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-casts/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-member-casts/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-member-casts/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-array-casts/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-array-casts/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-type-tests/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-type-tests/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-void-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-void-type-tests/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-this/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-this/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-array-accesses/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-array-accesses/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-assignment-arguments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-assignment-arguments/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-explicit-type-argument-calls/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-explicit-type-argument-calls/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-literal-calls/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-literal-calls/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-inner-creations/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-inner-creations/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-inner-empty-bodies/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-inner-empty-bodies/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-inner-class-members/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-inner-class-members/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-super-references/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-super-references/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-qualified-super-references/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-qualified-super-references/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-super-selects/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-super-selects/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-qualified-super-selects/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-qualified-super-selects/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-super-calls/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-super-calls/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-selected-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-selected-type-tests/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-reference-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-reference-type-tests/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-selected-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-selected-type-tests/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-argued-array-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-argued-array-type-tests/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-argued-array-selected-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-argued-array-selected-type-tests/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-reference-type-test-selectors/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-reference-type-test-selectors/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-binding-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-binding-type-tests/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-binding-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-binding-type-tests/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-record-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-record-type-tests/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-method-references/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-method-references/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-method-references/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-method-references/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-generic-method-references/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-generic-method-references/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-argued-method-references/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-argued-method-references/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-this-calls/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-this-calls/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-selector-super-calls/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-selector-super-calls/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-parameterized-casts/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-parameterized-casts/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-type-argument-casts/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-type-argument-casts/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-selected-type-argument-casts/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-selected-type-argument-casts/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-selected-type-annotations/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-selected-type-annotations/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-primitive-array-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-primitive-array-method-reference/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-named-array-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-named-array-method-reference/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-array-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-array-method-reference/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-member-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-member-method-reference/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-name-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-name-method-reference/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-this-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-this-method-reference/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-super-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-super-method-reference/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-super-select-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-super-select-method-reference/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-super-select-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-super-select-method-reference/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-field-select-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-field-select-method-reference/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-class-literal-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-class-literal-method-reference/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-typed-segment-class-literal-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-typed-segment-class-literal-method-reference/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-primitive-class-literal-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-primitive-class-literal-method-reference/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-typed-segment-class-literal/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-class-literal/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-inner-creation/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-inner-creation/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-typed-segment-this/input.java"),
                include_str!("../tests/fixtures/gjf/reject-typed-segment-this/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-typed-segment-super-select/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-super-select/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-typed-segment-super-call/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-super-call/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-super-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-super-reference/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-typed-segment-generic-call/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-generic-call/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-switch-expression-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-switch-expression-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-negative-literal-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-negative-literal-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-type-type-parameters/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-type-type-parameters/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-annotation-type-extends/input.java"),
                include_str!("../tests/fixtures/gjf/reject-annotation-type-extends/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-super-call-after-field-type-arguments-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-super-call-after-field-type-arguments-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-super-call-after-field-type-arguments-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-super-call-after-field-type-arguments-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-this-after-field-type-arguments-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-this-after-field-type-arguments-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-this-after-field-type-arguments-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-this-after-field-type-arguments-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-annotated-array-local-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-annotated-array-local-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-annotated-array-for-variable-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-annotated-array-for-variable-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-annotated-array-resource-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-annotated-array-resource-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-var-annotated-array-local-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-var-annotated-array-local-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-var-annotated-array-for-variable-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-var-annotated-array-for-variable-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-var-annotated-array-resource-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-var-annotated-array-resource-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-var-annotated-array-local-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-var-annotated-array-local-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-var-annotated-array-for-variable-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-var-annotated-array-for-variable-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-var-annotated-array-resource-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-var-annotated-array-resource-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-var-annotated-array-for-variable-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-var-annotated-array-for-variable-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-var-annotated-array-local-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-var-annotated-array-local-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-var-annotated-array-resource-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-var-annotated-array-resource-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-var-annotated-array-for-variable-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-var-annotated-array-for-variable-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-var-annotated-array-local-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-var-annotated-array-local-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-var-annotated-array-resource-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-var-annotated-array-resource-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-annotated-array-after-brace-line/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-annotated-array-after-brace-line/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-annotated-array-after-final-line/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-annotated-array-after-final-line/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-annotated-array-after-for-line/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-annotated-array-after-for-line/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-annotated-array-for-variable-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-annotated-array-for-variable-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-annotated-array-local-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-annotated-array-local-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-annotated-array-resource-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-annotated-array-resource-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-annotated-dimension-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-annotated-dimension-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-annotated-dimension-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-annotated-dimension-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-annotated-second-dimension-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-annotated-second-dimension-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-annotated-second-dimension-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-annotated-second-dimension-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-escaped-char-literal/input.java"),
                include_str!("../tests/fixtures/gjf/reject-escaped-char-literal/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-escaped-whitespace/input.java"),
                include_str!("../tests/fixtures/gjf/reject-escaped-whitespace/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-escaped-comment/input.java"),
                include_str!("../tests/fixtures/gjf/reject-escaped-comment/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-escaped-identifier-start/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-escaped-identifier-start/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-escaped-identifier-part/input.java"),
                include_str!("../tests/fixtures/gjf/reject-escaped-identifier-part/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-escaped-keyword/input.java"),
                include_str!("../tests/fixtures/gjf/reject-escaped-keyword/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-escaped-operator/input.java"),
                include_str!("../tests/fixtures/gjf/reject-escaped-operator/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/ident-supplementary/input.java"),
                include_str!("../tests/fixtures/gjf/ident-supplementary/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-supplementary-separator/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-supplementary-separator/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-annotation-before-index/input.java"),
                include_str!("../tests/fixtures/gjf/reject-annotation-before-index/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-method-reference/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-name-annotation-before-index/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-name-annotation-before-index/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-operand-annotation-before-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-operand-annotation-before-method-reference/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-arguments-before-inner-creation/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-arguments-before-inner-creation/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-arguments-before-select-after-index/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-arguments-before-select-after-index/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-arguments-before-select-call/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-arguments-before-select-call/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-arguments-before-select-field/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-arguments-before-select-field/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-call-index/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-call-index/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-class-literal/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-class-literal/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-creation/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-creation/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-index/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-index/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-select-call/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-select-call/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-select-index/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-select-index/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-this/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-this/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-method-reference-after-literal/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-method-reference-after-literal/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-method-reference-after-parenthesized/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-method-reference-after-parenthesized/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-type-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-type-annotation-block-lambda/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-class-extends-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-class-extends-annotation-block-lambda/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-class-implements-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-class-implements-annotation-block-lambda/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-class-type-parameter-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-class-type-parameter-annotation-block-lambda/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-annotation-block-lambda/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-interface-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-interface-annotation-block-lambda/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-interface-extends-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-interface-extends-annotation-block-lambda/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-class-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-class-annotation-block-lambda/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-nested-class-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-nested-class-annotation-block-lambda/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-record-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-annotation-block-lambda/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-record-component-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-component-annotation-block-lambda/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-record-implements-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-implements-annotation-block-lambda/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-annotation-block-lambda-return/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-annotation-block-lambda-return/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-annotation-block-lambda-statement/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-annotation-block-lambda-statement/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-annotation-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-annotation-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-annotation-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-annotation-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-unclosed-annotation/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-unclosed-annotation/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-annotation-int/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-annotation-int/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-annotation-class-type/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-annotation-class-type/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-annotations/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-annotations/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-annotation-type-parameters-then-annotation/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-annotation-type-parameters-then-annotation/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-constructor-type-parameters-then-annotation-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-constructor-type-parameters-then-annotation-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-constructor-type-parameters-then-annotation-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-constructor-type-parameters-then-annotation-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-member-constructor-type-parameters-then-annotation-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-member-constructor-type-parameters-then-annotation-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-member-constructor-type-parameters-then-annotation-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-member-constructor-type-parameters-then-annotation-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-compact-constructor-other-name/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-compact-constructor-other-name/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-array-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-array-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-array-select-annotation-arguments-before-dot/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-array-select-annotation-arguments-before-dot/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-cast-selected-type-argument-empty-annotation-arguments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cast-selected-type-argument-empty-annotation-arguments/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-selected-type-argument-empty-annotation-arguments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-selected-type-argument-empty-annotation-arguments/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-array-select-annotation-before-dot/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-array-select-annotation-before-dot/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-cast-selected-type-argument-annotation-arguments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cast-selected-type-argument-annotation-arguments/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-selected-type-argument-annotation-arguments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-selected-type-argument-annotation-arguments/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-parameter-var-select/input.java"),
                include_str!("../tests/fixtures/gjf/reject-parameter-var-select/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-record-component-var-select/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-component-var-select/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-parameter-var-array-select/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-parameter-var-array-select/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-receiver-var-select/input.java"),
                include_str!("../tests/fixtures/gjf/reject-receiver-var-select/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-receiver-var-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-receiver-var-select/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-lambda-parameter-var-select/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-var-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-var-array-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-var-array-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-var-type-arguments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-var-type-arguments/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-catch-parameter-var-select/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-catch-parameter-var-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-catch-parameter-union-var-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-catch-parameter-union-var-select/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-field-var-select/input.java"),
                include_str!("../tests/fixtures/gjf/reject-field-var-select/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-local-var-select/input.java"),
                include_str!("../tests/fixtures/gjf/reject-local-var-select/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-for-variable-var-select/input.java"),
                include_str!("../tests/fixtures/gjf/reject-for-variable-var-select/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-pattern-var-select/input.java"),
                include_str!("../tests/fixtures/gjf/reject-pattern-var-select/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-array-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-array-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-pattern-var-select-named-var/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-pattern-var-select-named-var/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-select-named-var/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-select-named-var/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-array-select-named-var/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-array-select-named-var/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-annotated-array-select-named-var/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-annotated-array-select-named-var/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-array-annotated-array-select-named-var/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-array-annotated-array-select-named-var/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-test-component-pattern-var-select-named-var/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-test-component-pattern-var-select-named-var/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-record-pattern-var-select/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-pattern-var-select/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-pattern-var-array-select/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-pattern-var-array-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-record-pattern-var-array-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-pattern-var-array-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-array-type-arguments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-array-type-arguments/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-array-type-arguments-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-array-type-arguments-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-final-underscore-component/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-final-underscore-component/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-generic-annotated-array-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-generic-annotated-array-method-reference/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-member-annotated-array-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-member-annotated-array-method-reference/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-annotation-creator-pushback/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-annotation-creator-pushback/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-type-argument-annotated-creator/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-type-argument-annotated-creator/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-qualified-annotated-creator/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-qualified-annotated-creator/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-qualified-bracketed-annotated-creator/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-qualified-bracketed-annotated-creator/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-direct-annotation-annotated-creator/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-direct-annotation-annotated-creator/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-record-varargs-type-argument-annotated-creator/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-varargs-type-argument-annotated-creator/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-record-varargs-annotation-creator-pushback/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-varargs-annotation-creator-pushback/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-varargs-type-argument-annotated-creator/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-varargs-type-argument-annotated-creator/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-varargs-annotation-creator-pushback/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-varargs-annotation-creator-pushback/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-markdown-list-marker-past-tab/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-markdown-list-marker-past-tab/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-markdown-list-marker-past-partial-tab/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-markdown-list-marker-past-partial-tab/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-markdown-list-marker-past-unspaced/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-markdown-list-marker-past-unspaced/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-whitespace-form-feed-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-whitespace-form-feed-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-whitespace-newline-form-feed/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-whitespace-newline-form-feed/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-fields-annotated-dimensions-around-first-name/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-fields-annotated-dimensions-around-first-name/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-locals-annotated-dimensions-around-first-name/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-locals-annotated-dimensions-around-first-name/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-form-feed-line-after-class/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-form-feed-line-after-class/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-form-feed-line-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-form-feed-line-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments-at-class-end/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments-at-class-end/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments-before-first-class/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments-before-first-class/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments-behind-field/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments-behind-field/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments-behind-import/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments-behind-import/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments-between-classes/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments-between-classes/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments-between-methods/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments-between-methods/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments-four-slashes/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments-four-slashes/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments-in-enum/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments-in-enum/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments-in-method/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments-in-method/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments-same-line/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments-same-line/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-malformed-literal-with-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-malformed-literal-with-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotations-without-declaration/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotations-without-declaration/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotations-without-declaration-after-dropped-semicolon/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotations-without-declaration-after-dropped-semicolon/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-without-name/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-without-name/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-without-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-without-name-after-comment/expected.error"
                ),
            ),
        ];
        for (input, expected) in cases {
            let message = crate::pipeline::Profile::Gjf.pipeline()(input)
                .err()
                .map(|rejection| rejection.message)
                .unwrap_or_default();

            assert!(
                !message.is_empty() && expected.contains(&message),
                "{input}: {message}"
            );
        }
    }

    #[test]
    fn when_format_with_javadoc_text_then_returns_the_oracle_output() {
        let input = "class A {\n  /**\n   * <p>Leading paragraph with a well-\n   * known word, a dash-\n   * and pair, plus foo @bar here, x\u{b2}-\n   * foo, \u{1d400}-\n   * bar, \u{e9}-\n   * tude.\n   *\n   * Inferred paragraph.</p>\n   * <p class=\"x\">Classed.\n   *\n   * @param <T> the type parameter whose description is long enough that it has to wrap onto another line\n   * @param a the a\n   *\n   * still a\n   */\n  <T> void f(int a) {}\n\n  /** @hide */\n  int w;\n\n  /** a\u{2028}b */\n  int v;\n\n  int x; /** trailing */\n\n  int y, /** b */ z;\n\n  void g(int a) {\n    g(a, /** b */ 1);\n  }\n}\n";
        let parsed = Parsed::try_from(input.to_owned()).ok();

        let formatted = parsed.map(|parsed| {
            format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).map(|formatted| {
                match formatted {
                    Stepped::Parsed(Parse::ImportsOrdered(parsed)) => (true, parsed.text.clone()),
                    Stepped::Parsed(Parse::ImportsUnread(parsed)) => (false, parsed.text.clone()),
                    Stepped::Unparsed(text) => (false, text),
                }
            })
        });

        let expected = "class A {\n  /**\n   * Leading paragraph with a well-known word, a dash- and pair, plus foo @bar here, x\u{b2}- foo, \u{1d400}-\n   * bar, \u{e9}-tude.\n   *\n   * <p>Inferred paragraph.\n   *\n   * <p class=\"x\">Classed.\n   *\n   * @param <T> the type parameter whose description is long enough that it has to wrap onto another\n   *     line\n   * @param a the a\n   *     <p>still a\n   */\n  <T> void f(int a) {}\n\n  /** @hide */\n  int w;\n\n  /**\n   * a\u{2028}b\n   */\n  int v;\n\n  int x;\n\n  /** trailing */\n  int y,\n      /** b */\n      z;\n\n  void g(int a) {\n    g(\n        a,\n        /** b */\n        1);\n  }\n}\n";
        assert_eq!(formatted, Some(Ok((true, expected.to_owned()))));
    }

    #[test]
    fn when_format_with_javadoc_markup_then_returns_the_oracle_output() {
        let input = "class B {\n  /**\n   * Outer:\n   * <ul>\n   * <li>first item text that is long enough to wrap past the line limit of one hundred columns here\n   * <li>nested:\n   *   <ol>\n   *   <li>inner\n   *   </ol>\n   * </li>\n   * </ul>\n   * After {@link Map#get(Object) the {nested} braces} and <code>x  y\n   * z</code> plus { lone } and {@code a}.\n   * See {@link a {@snippet b} c} and a break<br clear=\"all\">here.\n   *\n   * <pre>{@code\n   *     int a = 1;\n   *       int b;\n   * }</pre>\n   *\n   * <pre>\n   * {@code\n   *   tail();}\n   * </pre>\n   *\n   * <pre>{@code}</pre>\n   *\n   * <pre>{@code\n   *   x\n   * } more\n   * </pre>\n   *\n   * <pre>\n   *   plain <code>c</code> d\n   * </pre>\n   *\n   * @param a uses <ul><li>one</ul>\n   */\n  void f(int a) {}\n\n  /** Unbalanced <pre> then @return x */\n  int g() { return 0; }\n\n  /**\n   *   Open {@code\n   * @return x}\n   */\n  int h() { return 0; }\n}\n";
        let parsed = Parsed::try_from(input.to_owned()).ok();

        let formatted = parsed.map(|parsed| {
            format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).map(|formatted| {
                match formatted {
                    Stepped::Parsed(Parse::ImportsOrdered(parsed)) => (true, parsed.text.clone()),
                    Stepped::Parsed(Parse::ImportsUnread(parsed)) => (false, parsed.text.clone()),
                    Stepped::Unparsed(text) => (false, text),
                }
            })
        });

        let expected = "class B {\n  /**\n   * Outer:\n   *\n   * <ul>\n   *   <li>first item text that is long enough to wrap past the line limit of one hundred columns\n   *       here\n   *   <li>nested:\n   *       <ol>\n   *         <li>inner\n   *       </ol>\n   * </ul>\n   *\n   * After {@link Map#get(Object) the {nested} braces} and <code>x  y\n   * z</code> plus { lone } and {@code a}. See {@link a {@snippet b} c} and a break<br clear=\"all\">\n   * here.\n   *\n   * <pre>{@code\n   * int a = 1;\n   *   int b;\n   * }</pre>\n   *\n   * <pre>{@code\n   * tail();\n   * }</pre>\n   *\n   * <pre>{@code}</pre>\n   *\n   * <pre>{@code\n   *   x\n   * } more\n   * </pre>\n   *\n   * <pre>\n   *   plain <code>c</code> d\n   * </pre>\n   *\n   * @param a uses\n   *     <ul>\n   *       <li>one\n   *     </ul>\n   */\n  void f(int a) {}\n\n  /** Unbalanced <pre> then @return x */\n  int g() {\n    return 0;\n  }\n\n  /**\n   *   Open {@code\n   * @return x}\n   */\n  int h() {\n    return 0;\n  }\n}\n";
        assert_eq!(formatted, Some(Ok((true, expected.to_owned()))));
    }

    #[test]
    fn when_format_with_slash_slash_slash_comments_then_returns_the_oracle_output() {
        let input = "class A {\n  void f() {\n    g(); ///\n    g(); //w\n    g(); ///ab\n    g(); ////ab\n    ///one\n    ///two\n    g();\n///three\n///four\n    g();\n    ///x\n    int a = 1;\n    /// local doc\n    int b = 2;\n  }\n\n  ///y\n  int c, d;\n\n  /// many doc\n  int e, f;\n\n  int x; ///w\n  int y;\n\n  ///x\n  int z;\n\n  ////long four slashes at a declaration\n  void h() {}\n}\n";
        let parsed = Parsed::try_from(input.to_owned()).ok();

        let formatted = parsed.map(|parsed| {
            format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).map(|formatted| {
                match formatted {
                    Stepped::Parsed(Parse::ImportsOrdered(parsed)) => (true, parsed.text.clone()),
                    Stepped::Parsed(Parse::ImportsUnread(parsed)) => (false, parsed.text.clone()),
                    Stepped::Unparsed(text) => (false, text),
                }
            })
        });

        let expected = "class A {\n  void f() {\n    g(); ///\n    g(); // w\n    g();\n    /// ab\n    g(); //// ab\n         /// one\n         /// two\n    g();\n    /// three\n    /// four\n    g();\n    /// x\n    int a = 1;\n    /// local doc\n    int b = 2;\n  }\n\n  /// y\n  int c, d;\n\n  /// many doc\n  int e, f;\n\n  int x; // /w\n  int y;\n\n  ///x\n  int z;\n\n  ////long four slashes at a declaration\n  void h() {}\n}\n";
        assert_eq!(formatted, Some(Ok((true, expected.to_owned()))));
    }

    #[test]
    fn when_format_with_type_use_annotations_then_returns_the_oracle_output() {
        let input = "import java.util.Map;\nimport org.jspecify.annotations.NonNull;\nimport org.jspecify.annotations.Nullable;\n\n@Deprecated @Nullable class B {\n  @Nullable @NonNull Object f() { return null; }\n  @Deprecated @Nullable <T> T g() { return null; }\n  @Nullable Object a, b;\n  void p(@Nullable Map<String, Map<String, Map<String, Map<String, String>>>> someLongParameterName) {}\n  @Deprecated @Nullable B() {}\n  @Deprecated @Nullable enum E { X }\n  @Deprecated @Nullable @interface I {}\n  void h() { try { h(); } catch (@Nullable RuntimeException | Error e) {} }\n}\n";
        let parsed = Parsed::try_from(input.to_owned()).ok();

        let formatted = parsed.map(|parsed| {
            format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).map(|formatted| {
                match formatted {
                    Stepped::Parsed(Parse::ImportsOrdered(parsed)) => (true, parsed.text.clone()),
                    Stepped::Parsed(Parse::ImportsUnread(parsed)) => (false, parsed.text.clone()),
                    Stepped::Unparsed(text) => (false, text),
                }
            })
        });

        let expected = "import java.util.Map;\nimport org.jspecify.annotations.NonNull;\nimport org.jspecify.annotations.Nullable;\n\n@Deprecated\n@Nullable\nclass B {\n  @Nullable @NonNull Object f() {\n    return null;\n  }\n\n  @Deprecated\n  @Nullable <T> T g() {\n    return null;\n  }\n\n  @Nullable Object a, b;\n\n  void p(\n      @Nullable Map<String, Map<String, Map<String, Map<String, String>>>> someLongParameterName) {}\n\n  @Deprecated\n  @Nullable\n  B() {}\n\n  @Deprecated\n  @Nullable\n  enum E {\n    X\n  }\n\n  @Deprecated\n  @Nullable\n  @interface I {}\n\n  void h() {\n    try {\n      h();\n    } catch (@Nullable RuntimeException | Error e) {\n    }\n  }\n}\n";
        assert_eq!(formatted, Some(Ok((true, expected.to_owned()))));
    }

    #[test]
    fn when_format_with_text_blocks_then_returns_the_oracle_output() {
        let input = "class A {\n  String a = \"\"\"\n  x\"\"\";\n  String b = \"\"\"\n    one\n\n    two   \n\"\"\";\n  String c = \"\"\"   \n      deep\n    \"\"\";\n}\n";
        let parsed = Parsed::try_from(input.to_owned()).ok();

        let formatted = parsed.map(|parsed| {
            format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).map(|formatted| {
                match formatted {
                    Stepped::Parsed(Parse::ImportsOrdered(parsed)) => (true, parsed.text.clone()),
                    Stepped::Parsed(Parse::ImportsUnread(parsed)) => (false, parsed.text.clone()),
                    Stepped::Unparsed(text) => (false, text),
                }
            })
        });

        let expected = "class A {\n  String a =\n      \"\"\"\n      x\\\n      \"\"\";\n  String b =\n\"\"\"\n    one\n\n    two\n\"\"\";\n  String c =\n      \"\"\"\n        deep\n      \"\"\";\n}\n";
        assert_eq!(formatted, Some(Ok((true, expected.to_owned()))));
    }

    #[test]
    fn when_format_with_text_block_whitespace_then_returns_the_oracle_output() {
        let input = "class A {\n  String s0 = \"\"\"\n\u{85}    a\u{85}\n    b\n    \"\"\";\n  String s1 = \"\"\"\n\u{a0}    a\u{a0}\n    b\n    \"\"\";\n  String s2 = \"\"\"\n\u{2007}    a\u{2007}\n    b\n    \"\"\";\n  String s3 = \"\"\"\n\u{202f}    a\u{202f}\n    b\n    \"\"\";\n  String s4 = \"\"\"\n\u{1c}    a\u{1c}\n    b\n    \"\"\";\n  String s5 = \"\"\"\n\u{1f}    a\u{1f}\n    b\n    \"\"\";\n  String s6 = \"\"\"\n\u{3000}    a\u{3000}\n    b\n    \"\"\";\n  String s7 = \"\"\"\n\t    a\t\n    b\n    \"\"\";\n}\n";
        let parsed = Parsed::try_from(input.to_owned()).ok();

        let formatted = parsed.map(|parsed| {
            format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).map(|formatted| {
                match formatted {
                    Stepped::Parsed(Parse::ImportsOrdered(parsed)) => (true, parsed.text.clone()),
                    Stepped::Parsed(Parse::ImportsUnread(parsed)) => (false, parsed.text.clone()),
                    Stepped::Unparsed(text) => (false, text),
                }
            })
        });

        let expected = "class A {\n  String s0 =\n\"\"\"\n\u{85}    a\u{85}\n    b\n\"\"\";\n  String s1 =\n\"\"\"\n\u{a0}    a\u{a0}\n    b\n\"\"\";\n  String s2 =\n\"\"\"\n\u{2007}    a\u{2007}\n    b\n\"\"\";\n  String s3 =\n\"\"\"\n\u{202f}    a\u{202f}\n    b\n\"\"\";\n  String s4 =\n      \"\"\"\n       a\n      b\n      \"\"\";\n  String s5 =\n      \"\"\"\n       a\n      b\n      \"\"\";\n  String s6 =\n      \"\"\"\n       a\n      b\n      \"\"\";\n  String s7 =\n      \"\"\"\n       a\n      b\n      \"\"\";\n}\n";
        assert_eq!(formatted, Some(Ok((true, expected.to_owned()))));
    }

    #[test]
    fn when_format_with_records_then_returns_the_oracle_output() {
        let input = "import java.io.Serializable;\nimport java.util.List;\nclass A {\n  record Empty() {}\n  record Box<T>(T value) {}\n  record Var(int first, String... rest) implements Comparable<Var>, Serializable {\n    Var {\n      first = first + 1;\n    }\n    public int compareTo(Var other) { return 0; }\n  }\n  record LongHeader(List<String> someVeryLongComponentName, List<String> anotherVeryLongComponentName) {}\n  @Deprecated record Annotated(@Deprecated int value) {}\n  record Gen<T extends Comparable<T>>(T value) implements Comparable<Gen<T>> {\n    public int compareTo(Gen<T> other) { return 0; }\n  }\n}\n";
        let parsed = Parsed::try_from(input.to_owned()).ok();

        let formatted = parsed.map(|parsed| {
            format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).map(|formatted| {
                match formatted {
                    Stepped::Parsed(Parse::ImportsOrdered(parsed)) => (true, parsed.text.clone()),
                    Stepped::Parsed(Parse::ImportsUnread(parsed)) => (false, parsed.text.clone()),
                    Stepped::Unparsed(text) => (false, text),
                }
            })
        });

        let expected = "import java.io.Serializable;\nimport java.util.List;\n\nclass A {\n  record Empty() {}\n\n  record Box<T>(T value) {}\n\n  record Var(int first, String... rest) implements Comparable<Var>, Serializable {\n    Var {\n      first = first + 1;\n    }\n\n    public int compareTo(Var other) {\n      return 0;\n    }\n  }\n\n  record LongHeader(\n      List<String> someVeryLongComponentName, List<String> anotherVeryLongComponentName) {}\n\n  @Deprecated\n  record Annotated(@Deprecated int value) {}\n\n  record Gen<T extends Comparable<T>>(T value) implements Comparable<Gen<T>> {\n    public int compareTo(Gen<T> other) {\n      return 0;\n    }\n  }\n}\n";
        assert_eq!(formatted, Some(Ok((true, expected.to_owned()))));
    }

    #[test]
    fn when_format_with_switch_expressions_then_returns_the_oracle_output() {
        let input = "class A {\n  int f(Object o) {\n    if (o instanceof final String s) {}\n    if (o instanceof SomeVeryLongRecordName(SomeOtherLongRecordName(var firstComponent, var secondComponent), _)) {}\n    g(switch (o) { case Integer i -> i; default -> 0; }, 1);\n    return switch (o) {\n      case Integer i, Long l when o.hashCode() > 0 -> 1;\n      case String s -> {\n        yield s.length() + 1;\n      }\n      default -> throw new IllegalStateException();\n    };\n  }\n}\n";
        let parsed = Parsed::try_from(input.to_owned()).ok();

        let formatted = parsed.map(|parsed| {
            format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).map(|formatted| {
                match formatted {
                    Stepped::Parsed(Parse::ImportsOrdered(parsed)) => (true, parsed.text.clone()),
                    Stepped::Parsed(Parse::ImportsUnread(parsed)) => (false, parsed.text.clone()),
                    Stepped::Unparsed(text) => (false, text),
                }
            })
        });

        let expected = "class A {\n  int f(Object o) {\n    if (o instanceof final String s) {}\n    if (o\n        instanceof\n        SomeVeryLongRecordName(\n            SomeOtherLongRecordName(var firstComponent, var secondComponent),\n            _)) {}\n    g(\n        switch (o) {\n          case Integer i -> i;\n          default -> 0;\n        },\n        1);\n    return switch (o) {\n      case Integer i, Long l when o.hashCode() > 0 -> 1;\n      case String s -> {\n        yield s.length() + 1;\n      }\n      default -> throw new IllegalStateException();\n    };\n  }\n}\n";
        assert_eq!(formatted, Some(Ok((true, expected.to_owned()))));
    }

    #[test]
    fn when_format_with_modules_then_returns_the_oracle_output() {
        let cases = [
            (
                "import com.example.Ann;\n\n/** The app. */\n@Ann @Deprecated open module com.example.app {\n  requires static transitive java.sql;\n  requires java.base;\n  exports com.example.api to com.example.one, com.example.two;\n  provides com.example.Spi with com.example.A, com.example.B;\n  uses com.example.Spi;\n}\n",
                "import com.example.Ann;\n\n/** The app. */\n@Ann\n@Deprecated\nopen module com.example.app {\n  requires static transitive java.sql;\n  requires java.base;\n\n  exports com.example.api to\n      com.example.one,\n      com.example.two;\n\n  provides com.example.Spi with\n      com.example.A,\n      com.example.B;\n\n  uses com.example.Spi;\n}\n",
            ),
            (
                "module transitive {\n  requires transitive b;\n  requires static transitive c.transitive;\n  requires transitive static d;\n  requires transitive /* c */ e;\n  requires transitiveb;\n  exports transitive;\n  opens transitive.a to transitive, b;\n  uses transitive;\n  provides transitive.B with transitive.C;\n}\n",
                "module transitive {\n  requires transitive b;\n  requires static transitive c.transitive;\n  requires transitive static d;\n  requires transitive /* c */ e;\n  requires transitiveb;\n\n  exports transitive;\n\n  opens transitive.a to\n      transitive,\n      b;\n\n  uses transitive;\n\n  provides transitive.B with\n      transitive.C;\n}\n",
            ),
            ("module m {}\n", "module m {}\n"),
        ];
        for (input, expected) in cases {
            let parsed = Parsed::try_from(input.to_owned()).ok();

            let formatted = parsed.map(|parsed| {
                format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).map(|formatted| {
                    match formatted {
                        Stepped::Parsed(parse) => parse.text.clone(),
                        Stepped::Unparsed(text) => text,
                    }
                })
            });

            assert_eq!(formatted, Some(Ok(expected.to_owned())), "{input}");
        }
    }

    #[test]
    fn when_format_with_a_markdown_comment_on_a_module_then_returns_the_one_at_its_start_reflowed()
    {
        let cases = [
            (
                "import a.*;\n\n/// a\n/// b\nopen module m {}\n",
                "import a.*;\n\n/// a\n/// b\nopen module m {}\n",
            ),
            (
                "open\n/// a\n/// b\nmodule m {}\n",
                "open\n/// a b\nmodule m {}\n",
            ),
            (
                "/// a\n/// b\nopen module m {}\n",
                "/// a b\nopen module m {}\n",
            ),
            (
                "@X\n/// a\n/// b\nopen module m {}\n",
                "@X\n/// a\n/// b\nopen module m {}\n",
            ),
            (
                "@X\nopen\n/// a\n/// b\nmodule m {}\n",
                "@X\nopen\n/// a\n/// b\nmodule m {}\n",
            ),
            (
                "import a.*;\n\n/// a\n/// b\nmodule m {}\n",
                "import a.*;\n\n/// a b\nmodule m {}\n",
            ),
            (
                "import a.*;\n\n/// a\n/// b\n@X\nopen module m {}\n",
                "import a.*;\n\n/// a b\n@X\nopen module m {}\n",
            ),
            (
                "/// a\n/// b\nopen\n/// c\n/// d\nmodule m {}\n",
                "/// a b\nopen\n/// c d\nmodule m {}\n",
            ),
        ];
        for (input, expected) in cases {
            let parsed = Parsed::try_from(input.to_owned()).ok();

            let formatted = parsed.map(|parsed| {
                format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).map(|formatted| {
                    match formatted {
                        Stepped::Parsed(parse) => parse.text.clone(),
                        Stepped::Unparsed(text) => text,
                    }
                })
            });

            assert_eq!(formatted, Some(Ok(expected.to_owned())), "{input}");
        }
    }

    #[test]
    fn when_format_with_a_markdown_comment_around_the_modifiers_of_a_method_then_returns_the_one_in_front_reflowed()
     {
        let cases = [
            (
                "class A {\n  /// a\n  /// b\n  @X\n  void f() {}\n}\n",
                "class A {\n  /// a b\n  @X\n  void f() {}\n}\n",
            ),
            (
                "class A {\n  @X\n  /// a\n  /// b\n  void f() {}\n}\n",
                "class A {\n  @X\n  /// a\n  /// b\n  void f() {}\n}\n",
            ),
        ];
        for (input, expected) in cases {
            let parsed = Parsed::try_from(input.to_owned()).ok();

            let formatted = parsed.map(|parsed| {
                format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).map(|formatted| {
                    match formatted {
                        Stepped::Parsed(parse) => parse.text.clone(),
                        Stepped::Unparsed(text) => text,
                    }
                })
            });

            assert_eq!(formatted, Some(Ok(expected.to_owned())), "{input}");
        }
    }

    #[test]
    fn when_step_with_reflow_on_reflow_fixtures_then_returns_what_google_java_format_returns() {
        let cases = [
            (
                include_str!("../tests/fixtures/gjf-reflow/reflow-argument/input.java"),
                include_str!("../tests/fixtures/gjf-reflow/reflow-argument/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf-reflow/reflow-assignment/input.java"),
                include_str!("../tests/fixtures/gjf-reflow/reflow-assignment/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf-reflow/reflow-return/input.java"),
                include_str!("../tests/fixtures/gjf-reflow/reflow-return/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf-reflow/reflow-concatenation/input.java"),
                include_str!("../tests/fixtures/gjf-reflow/reflow-concatenation/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf-reflow/reflow-annotation/input.java"),
                include_str!("../tests/fixtures/gjf-reflow/reflow-annotation/expected.java"),
            ),
            (
                include_str!("../tests/fixtures/gjf-reflow/reflow-unchanged/input.java"),
                include_str!("../tests/fixtures/gjf-reflow/reflow-unchanged/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf-reflow/reflow-method-reference-pattern/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf-reflow/reflow-method-reference-pattern/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf-reflow/reflow-literal-positions/input.java"),
                include_str!("../tests/fixtures/gjf-reflow/reflow-literal-positions/expected.java"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf-reflow/reflow-first-pass-outside-ranges/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf-reflow/reflow-first-pass-outside-ranges/expected.java"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf-reflow/reflow-first-pass-changes-input/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf-reflow/reflow-first-pass-changes-input/expected.java"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf-reflow/reflow-module-annotation/input.java"),
                include_str!("../tests/fixtures/gjf-reflow/reflow-module-annotation/expected.java"),
            ),
        ];
        let reflowing = step(Options {
            reflow_long_strings: true,
        });
        for (input, expected) in cases {
            let twice = reflowing
                .apply(&Text::from(input))
                .and_then(|once| reflowing.apply(&once));
            let again = twice
                .as_ref()
                .map_or(None, |settled| reflowing.apply(settled).ok());

            assert_eq!(twice, Ok(Text::from(expected)), "{input}");
            assert_eq!(again, Some(Text::from(expected)), "{input}");
        }
    }

    #[test]
    fn when_step_with_reflow_on_escapes_then_returns_the_oracle_output() {
        let input = "class A {\n  String a = prefix() + \"A string after a call, long enough that the concatenation passes the limit of one hundred columns.\";\n  String b = \"A first literal that is long enough on its own to pass the column limit of one hundred, \" + \"and more\";\n  String c = \"Line one of a message that has escapes\\nline two\\r\\nline three\\tand a tab, also a backslash \\\\ in it, long.\";\n  String f = \"A first literal that is long enough on its own to pass the column limit of one hundred columns, \" + \"and more\";\n  String g = \"The first line of a long message that has to be wrapped to stay inside the limit\\n\" + \" and a second literal that starts with a space, long enough to pass the limit.\";\n  String h = \" A literal that starts with a space and is long enough to pass the limit of one hundred columns.\";\n  String i = \"A literal of many words that is long enough to pass the limit of one hundred columns by a lot\" + \"Suffix\";\n  String j = \"A long message that ends with a newline escape and passes the limit of one hundred columns.\\n\";\n  String d = \"Two  spaces  between  words  in  a  string  that  is  long  enough  to  pass  the  column  limit  here.\";\n  int e = \"A receiver literal that is long enough to pass the column limit of one hundred columns by far\".length();\n}\n";
        let reflowing = step(Options {
            reflow_long_strings: true,
        });

        let twice = reflowing
            .apply(&Text::from(input))
            .and_then(|once| reflowing.apply(&once));

        let expected = "class A {\n  String a =\n      prefix()\n          + \"A string after a call, long enough that the concatenation passes the limit of one\"\n          + \" hundred columns.\";\n  String b =\n      \"A first literal that is long enough on its own to pass the column limit of one hundred, \"\n          + \"and more\";\n  String c =\n      \"Line one of a message that has escapes\\n\"\n          + \"line two\\r\\n\"\n          + \"line three\\tand a tab, also a backslash \\\\ in it, long.\";\n  String f =\n      \"A first literal that is long enough on its own to pass the column limit of one hundred\"\n          + \" columns, and more\";\n  String g =\n      \"The first line of a long message that has to be wrapped to stay inside the limit\\n\"\n          + \" and a second literal that starts with a space, long enough to pass the limit.\";\n  String h =\n      \" A literal that starts with a space and is long enough to pass the limit of one hundred\"\n          + \" columns.\";\n  String i =\n      \"A literal of many words that is long enough to pass the limit of one hundred columns by a\"\n          + \" lotSuffix\";\n  String j =\n      \"A long message that ends with a newline escape and passes the limit of one hundred\"\n          + \" columns.\\n\";\n  String d =\n      \"Two  spaces  between  words  in  a  string  that  is  long  enough  to  pass  the  column \"\n          + \" limit  here.\";\n  int e =\n      \"A receiver literal that is long enough to pass the column limit of one hundred columns by far\"\n          .length();\n}\n";
        assert_eq!(twice, Ok(Text::from(expected)));
    }

    #[test]
    fn when_reflow_strings_with_a_wrap_that_does_not_parse_then_returns_the_oracle_message() {
        let cases = [
            (
                include_str!(
                    "../tests/fixtures/gjf-reflow/reject-reflow-text-block-operand/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf-reflow/reject-reflow-text-block-operand/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf-reflow/reject-reflow-text-block-operand-after-tab/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf-reflow/reject-reflow-text-block-operand-after-tab/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf-reflow/reject-reflow-text-block-operand-after-emoji/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf-reflow/reject-reflow-text-block-operand-after-emoji/expected.error"
                ),
            ),
        ];
        for (input, error) in cases {
            let reflowed = reflow_strings(Stepped::Unparsed(input.to_owned()), &Utf16::default());

            let expected = error
                .strip_prefix("LINE_UNDEFINED google-java-format(com.google.googlejavaformat.java.FormatterException) error: ")
                .and_then(|message| message.strip_suffix('\n'))
                .map(|message| {
                    Located {
                        line_column: None,
                        message: message.to_owned(),
                    }
                });
            assert_eq!(reflowed.err(), expected, "{input:?}");
        }
    }

    #[test]
    fn when_reflow_strings_with_unparsable_text_then_returns_the_parse_diagnostic_in_it() {
        let input = format!("class A {{ int x = ; // {}\n", "y".repeat(100));

        let reflowed = reflow_strings(Stepped::Unparsed(input), &Utf16::default()).err();

        assert_eq!(
            reflowed,
            Some(Located {
                line_column: Some(LineColumn {
                    line: 1,
                    column: 19
                }),
                message: "illegal start of expression".to_owned(),
            })
        );
    }

    #[test]
    fn when_reflow_strings_with_a_surrogate_as_code_of_the_text_then_returns_the_error_naming_it() {
        let view = View::avoiding(&Text::from(vec![0xDE00]), &[]).ok();
        let utf16 = Utf16 {
            view: view.as_ref(),
            ..Utf16::default()
        };
        let input = format!("class A {{ \u{E600} }} // {}\n", "y".repeat(100));

        let reflowed = reflow_strings(Stepped::Unparsed(input), &utf16).err();

        assert_eq!(
            reflowed,
            Some(Located {
                line_column: Some(LineColumn {
                    line: 1,
                    column: 11,
                }),
                message: r"illegal character: '\ude00'".to_owned(),
            })
        );
    }

    #[test]
    fn when_format_with_a_text_then_returns_its_output_parsed_if_its_last_parse_read_it() {
        let cases = [
            ("class A {}\n", true, "class A {}\n"),
            ("class A { }\n", true, "class A {}\n"),
            (
                "import a.A;\n\nclass C {\n  A a;\n}\n",
                true,
                "import a.A;\n\nclass C {\n  A a;\n}\n",
            ),
            (
                "import b.B;\nimport a.A;\n\nclass C {\n  A<B> a;\n}\n",
                false,
                "import a.A;\nimport b.B;\n\nclass C {\n  A<B> a;\n}\n",
            ),
            (
                "import a.A;\nimport c.C;\n\nclass D {\n  A a;\n}\n",
                false,
                "import a.A;\n\nclass D {\n  A a;\n}\n",
            ),
            (
                "import b.B;\nimport a.A;\n\nclass C { A<B> a; }\n",
                false,
                "import a.A;\nimport b.B;\n\nclass C {\n  A<B> a;\n}\n",
            ),
            (
                "class A {\n  int x;\n  ;\n}\n",
                true,
                "class A {\n  int x;\n}\n",
            ),
            (
                "class A {\n  static public A<A<B>> x;\n}\n",
                true,
                "class A {\n  public static A<A<B>> x;\n}\n",
            ),
            (
                "class A {\n  static public int x;;\n}\n",
                true,
                "class A {\n  public static int x;\n}\n",
            ),
        ];
        for (input, is_parsed, expected) in cases {
            let parsed = Parsed::try_from(input.to_owned()).ok();

            let formatted = parsed.map(|parsed| {
                format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).map(|formatted| {
                    match formatted {
                        Stepped::Parsed(Parse::ImportsOrdered(parsed)) => {
                            (true, parsed.text.clone())
                        }
                        Stepped::Parsed(Parse::ImportsUnread(parsed)) => {
                            (false, parsed.text.clone())
                        }
                        Stepped::Unparsed(text) => (false, text),
                    }
                })
            });

            assert_eq!(
                formatted,
                Some(Ok((is_parsed, expected.to_owned()))),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_reflow_strings_with_a_text_then_returns_its_output_parsed_if_its_last_parse_read_it() {
        let commented = format!("class A {{\n  // {}\n  int x;\n}}\n", "y".repeat(100));
        let staying = format!(
            "class A {{\n  String s =\n      \"{}\";\n}}\n",
            "x".repeat(100)
        );
        let wrapping = format!(
            "class A {{\n  String s =\n      \"{}\";\n}}\n",
            ["word"; 24].join(" ")
        );
        let wrapped = format!(
            "class A {{\n  String s =\n      \"{}\"\n          + \" {}\";\n}}\n",
            ["word"; 18].join(" "),
            ["word"; 6].join(" ")
        );
        let imports_ordered = |text: &str| {
            Parsed::try_from(text.to_owned())
                .ok()
                .map(Rc::new)
                .and_then(|parsed| {
                    order_imports(&parsed, || {
                        let (toks, _, _) = input::toks(&parsed.text, &parsed.tokens);
                        toks
                    })
                    .ok()
                })
        };
        let cases = [
            (
                Some(Stepped::Unparsed("class A {}\n".to_owned())),
                "unparsed",
                "class A {}\n".to_owned(),
            ),
            (
                Parsed::try_from("class A {}\n".to_owned())
                    .ok()
                    .map(|parsed| Stepped::Parsed(Parse::ImportsUnread(Rc::new(parsed)))),
                "imports unread",
                "class A {}\n".to_owned(),
            ),
            (
                imports_ordered("class A {}\n"),
                "imports ordered",
                "class A {}\n".to_owned(),
            ),
            (
                Some(Stepped::Unparsed(commented.clone())),
                "imports unread",
                commented.clone(),
            ),
            (imports_ordered(&commented), "imports ordered", commented),
            (
                Some(Stepped::Unparsed(staying.clone())),
                "imports unread",
                staying.clone(),
            ),
            (imports_ordered(&staying), "imports ordered", staying),
            (Some(Stepped::Unparsed(wrapping)), "unparsed", wrapped),
        ];
        for (ordered, kept, expected) in cases {
            let reflowed = ordered.map(|ordered| {
                reflow_strings(ordered, &Utf16::default()).map(|reflowed| match reflowed {
                    Stepped::Parsed(Parse::ImportsOrdered(parsed)) => {
                        ("imports ordered", parsed.text.clone())
                    }
                    Stepped::Parsed(Parse::ImportsUnread(parsed)) => {
                        ("imports unread", parsed.text.clone())
                    }
                    Stepped::Unparsed(text) => ("unparsed", text),
                })
            });

            assert_eq!(reflowed, Some(Ok((kept, expected))));
        }
    }

    #[test]
    fn when_step_with_each_text_it_returned_then_returns_what_google_java_format_returns() {
        let cases = [
            (
                include_str!("../tests/fixtures/gjf/accept-implicit-class-field/input.java"),
                Ok(include_str!(
                    "../tests/fixtures/gjf/accept-implicit-class-field/expected.java"
                )),
            ),
            (
                include_str!("../tests/fixtures/gjf/comment-trailing-wrap-field/input.java"),
                Ok(include_str!(
                    "../tests/fixtures/gjf/comment-trailing-wrap-field/expected.java"
                )),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-call-after-newline/input.java"
                ),
                Err(include_str!(
                    "../tests/fixtures/gjf/reject-annotated-call-after-newline/expected.error"
                )
                .strip_prefix("L4 google-java-format(google-java-format) error: ")
                .and_then(|message| message.strip_suffix('\n'))),
            ),
            (
                include_str!("../tests/fixtures/gjf/imports-same-package/input.java"),
                Ok(include_str!(
                    "../tests/fixtures/gjf/imports-same-package/expected.java"
                )),
            ),
            (
                include_str!("../tests/fixtures/gjf/imports-unsorted/input.java"),
                Ok(include_str!(
                    "../tests/fixtures/gjf/imports-unsorted/expected.java"
                )),
            ),
            (
                include_str!("../tests/fixtures/gjf/imports-unsorted/expected.java"),
                Ok(include_str!(
                    "../tests/fixtures/gjf/imports-unsorted/expected.java"
                )),
            ),
        ];
        let formatting = step(Options {
            reflow_long_strings: false,
        });
        for (input, expected) in cases {
            let settled = (0..3).try_fold(Text::from(input), |text, _| formatting.apply(&text));

            assert_eq!(
                settled
                    .as_ref()
                    .map(Text::to_string)
                    .map_err(|located| Some(located.message.as_str())),
                expected.map(str::to_owned),
                "{input}"
            );
        }
    }

    #[test]
    fn when_apply_with_fence_infos_decoding_surrogates_then_returns_them_as_units_run_by_run() {
        let units = |marked: &str| {
            Text::from(
                marked
                    .encode_utf16()
                    .map(|unit| match unit {
                        0x2460 => 0xDE00,
                        0x2461 => 0xD83D,
                        other => other,
                    })
                    .collect::<Vec<u16>>(),
            )
        };
        let every_block: String = ('\u{E000}'..'\u{F800}')
            .step_by(0x800)
            .chain(('\u{F0000}'..'\u{FF800}').step_by(0x800))
            .chain(('\u{100000}'..'\u{10F800}').step_by(0x800))
            .collect();
        let fenced = |info: &str| format!("/// ```{info}\n/// x\n/// ```\nclass A {{}}\n");
        let unplaced = Located {
            line_column: None,
            message: "no private-use block is free for the lone surrogates".to_owned(),
        };
        let cases = [
            (fenced("a&amp;b"), Ok(fenced("a&b"))),
            (fenced("a&#xDE00;b"), Ok(fenced("a\u{2460}b"))),
            (fenced("a&#xD83D;&amp;#xDE00;b"), Ok(fenced("a\u{2461}&#xDE00;b"))),
            (fenced("a\u{2461}&#xDE00;b"), Ok(fenced("a\u{1F600}b"))),
            (fenced("a\u{2460}&#xD83D;b"), Ok(fenced("a\u{2460}\u{2461}b"))),
            (fenced("a&#92;&#xDE00;b"), Ok(fenced("a\\\u{2460}b"))),
            (fenced("a\\\u{2460}b"), Ok(fenced("a\\\u{2460}b"))),
            (fenced("a&#xE000;&#xDE00;b"), Ok(fenced("a\u{E000}\u{2460}b"))),
            (fenced("a\u{2460}&#xE000;b"), Ok(fenced("a\u{2460}\u{E000}b"))),
            (
                "/// ```a\u{2460}&#xE000;b\n/// x\n/// ```\n///\n/// ```c&#xE800;d\n/// y\n/// ```\nclass A {}\n".to_owned(),
                Ok("/// ```a\u{2460}\u{E000}b\n/// x\n/// ```\n///\n/// ```c\u{E800}d\n/// y\n/// ```\nclass A {}\n".to_owned()),
            ),
            (
                "/// \u{2460}\nclass A { int x = ; }\n".to_owned(),
                Err(Located {
                    line_column: Some(LineColumn {
                        line: 2,
                        column: 19,
                    }),
                    message: "illegal start of expression".to_owned(),
                }),
            ),
            (
                "class A { \u{2460} }\n".to_owned(),
                Err(Located {
                    line_column: Some(LineColumn {
                        line: 1,
                        column: 11,
                    }),
                    message: r"illegal character: '\ude00'".to_owned(),
                }),
            ),
            (fenced(&every_block), Ok(fenced(&every_block))),
            (fenced(&format!("{every_block}&#xDE00;")), Err(unplaced)),
        ];
        for (input, expected) in cases {
            let formatting = step(Options {
                reflow_long_strings: false,
            });

            let applied = formatting.apply(&units(&input));

            assert_eq!(applied, expected.map(|marked| units(&marked)), "{input:?}");
        }
    }

    #[test]
    fn when_located_in_with_each_unformatted_then_returns_its_offset_as_a_place_in_the_text() {
        let text = "class A {}\n  #\n";
        let cases = [
            (
                cleanups::reorder_modifiers("", &[], text).err(),
                Some(Located {
                    line_column: Some(LineColumn { line: 2, column: 3 }),
                    message: "illegal character: '#'".to_owned(),
                }),
            ),
            (
                Some(Unformatted::RejectedAt(Located {
                    line_column: None,
                    message: "m".to_owned(),
                })),
                Some(Located {
                    line_column: None,
                    message: "m".to_owned(),
                }),
            ),
        ];
        for (unformatted, expected) in cases {
            let located = unformatted.map(|unformatted| located_in(text, unformatted));

            assert_eq!(located, expected);
        }
    }

    #[test]
    fn when_located_in_with_a_rejection_before_any_sync_then_returns_the_crash_with_the_lines_of_the_text()
     {
        let cases = [
            ("package p;\r\nclass D {}\rclass E {}\r\n", 3),
            ("package p;\n\rclass D {}\n\n", 4),
            ("package p;\r", 1),
            ("package p;", 1),
        ];
        for (text, length) in cases {
            let located = located_in(text, Unformatted::Unsynced);

            assert_eq!(
                located,
                Located {
                    line_column: None,
                    message: format!("Index -1 out of bounds for length {length} (...)"),
                },
                "{text:?}"
            );
        }
    }

    #[test]
    fn when_reflow_strings_with_a_long_literal_that_stays_then_returns_the_text() {
        let input = format!(
            "class A {{\n  String s =\n      \"{}\";\n}}\n",
            "x".repeat(100)
        );

        let reflowed =
            reflow_strings(Stepped::Unparsed(input.clone()), &Utf16::default()).map(|reflowed| {
                match reflowed {
                    Stepped::Parsed(Parse::ImportsOrdered(parsed)) => {
                        ("imports ordered", parsed.text.clone())
                    }
                    Stepped::Parsed(Parse::ImportsUnread(parsed)) => {
                        ("imports unread", parsed.text.clone())
                    }
                    Stepped::Unparsed(text) => ("unparsed", text),
                }
            });

        assert_eq!(reflowed, Ok(("imports unread", input)));
    }

    #[test]
    fn when_format_cleaned_with_an_implicit_class_semicolon_then_returns_it_as_a_member() {
        let input = ";\nint x;\n\nvoid main() {}\n";
        let parsed = Parsed::try_from(input.to_owned()).unwrap();

        let formatted = format_cleaned(
            &parsed,
            input::build(&parsed.text, &parsed.tokens),
            &Utf16::default(),
        )
        .map(|formatted| formatted.lines.text);

        assert_eq!(formatted, Ok(input.to_owned()));
    }

    #[test]
    fn when_format_with_a_cleanup_that_is_refused_then_returns_its_rejection() {
        let cases = [
            (
                "class A {\n/// a\n;\n/// b\nint x;\n}\n",
                None,
                "error: cleanups modified comments",
            ),
            (
                "class B {\n;\n}\n@B(f(() -> { x = 1.;e(); })) class A {}\n",
                Some(LineColumn {
                    line: 3,
                    column: 18,
                }),
                "malformed floating-point literal",
            ),
        ];
        for (input, line_column, message) in cases {
            let refused = Parsed::try_from(input.to_owned()).ok().and_then(|parsed| {
                format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).err()
            });

            assert_eq!(
                refused,
                Some(Located {
                    line_column,
                    message: message.to_owned(),
                }),
                "{input}"
            );
        }
    }

    #[test]
    fn when_format_with_tokens_that_the_unit_does_not_hold_then_returns_the_oracle_rejection() {
        let missed = "did not generate token \"@\"";
        let cases = [
            ("@A", (1, 3), missed),
            ("@A\n", (1, 4), missed),
            ("@A\r\n", (1, 5), missed),
            ("@A\r", (1, 4), missed),
            ("@A\n\n", (2, 2), missed),
            ("@A\n\r\n", (2, 3), missed),
            ("@A\t\n", (1, 10), missed),
            ("// c\n@A", (2, 3), missed),
            ("@A(b = 1)", (1, 10), missed),
            ("@A @B", (1, 6), missed),
            ("@A public", (1, 10), missed),
            ("@A public\u{1a}", (1, 11), missed),
            ("@A public\u{ad}", (1, 11), missed),
            ("@A pri\u{1a}vate", (1, 12), missed),
            ("@sealed", (1, 8), missed),
            ("@X(new B() { })", (1, 16), missed),
            ("@X(new B() { void f() { } })", (1, 29), missed),
            ("@X(new B() {})", (1, 15), missed),
            ("@X(new B() { int x; })", (1, 19), "';' expected"),
            (
                "@X(new B() { void f() { int x; } })",
                (1, 30),
                "';' expected",
            ),
            (
                "@X(() -> { return; })",
                (1, 18),
                "illegal start of expression",
            ),
        ];
        for (source, (line, column), message) in cases {
            let refused = Parsed::try_from(source.to_owned()).ok().and_then(|parsed| {
                format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).err()
            });

            assert_eq!(
                refused,
                Some(Located {
                    line_column: Some(LineColumn { line, column }),
                    message: message.to_owned(),
                }),
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_format_with_an_annotation_before_the_start_of_its_tree_then_returns_the_oracle_rejection()
     {
        let cases = [
            ("class A { Object o = @X D::m instanceof D; }", (1, 25)),
            ("class A { Object o = @X D<?>::m instanceof D; }", (1, 25)),
            (
                "class A { Object o = @X D<?>::<D>m instanceof D; }",
                (1, 25),
            ),
            ("class A { Object o = @X a.D<?>::m instanceof D; }", (1, 25)),
            (
                "class A { Object o = @X @Y D<?>::m instanceof D; }",
                (1, 28),
            ),
            ("class A { Object o = @X D<?>::m instanceof D d; }", (1, 25)),
            (
                "class A { Object o = @X D<?>::m instanceof D && b; }",
                (1, 25),
            ),
            ("class A { Object o = @X D<?>::m + 1; }", (1, 25)),
            ("class A { Object o = @X D<?>::m == null; }", (1, 25)),
            ("class A { Object o = @X D::m ? a : b; }", (1, 25)),
            (
                "class A { Object o = b ? @X D<?>::m instanceof D : c; }",
                (1, 29),
            ),
            (
                "class A { void f() { g(@X D<?>::m instanceof D); } }",
                (1, 27),
            ),
            ("class A { Object o = @X D[]::m instanceof D; }", (1, 25)),
            (
                "class A { Object o = @X D<?>.E<?>::m instanceof D; }",
                (1, 25),
            ),
            ("class A { Object o = @X D::m || b; }", (1, 25)),
            ("class A { Object o = @X D::m && b; }", (1, 25)),
            ("class A { Object o = @X D::m | b; }", (1, 25)),
            ("class A { Object o = @X D::m ^ b; }", (1, 25)),
            ("class A { Object o = @X D::m & b; }", (1, 25)),
            ("class A { Object o = @X D::m != b; }", (1, 25)),
            ("class A { Object o = @X D::m < b; }", (1, 25)),
            ("class A { Object o = @X D::m > b; }", (1, 25)),
            ("class A { Object o = @X D::m <= b; }", (1, 25)),
            ("class A { Object o = @X D::m >= b; }", (1, 25)),
            ("class A { Object o = @X D::m << b; }", (1, 25)),
            ("class A { Object o = @X D::m >> b; }", (1, 25)),
            ("class A { Object o = @X D::m >>> b; }", (1, 25)),
            ("class A { Object o = @X D::m - b; }", (1, 25)),
            ("class A { Object o = @X D::m * b; }", (1, 25)),
            ("class A { Object o = @X D::m / b; }", (1, 25)),
            ("class A { Object o = @X D::m % b; }", (1, 25)),
            ("class A { Object o = @X D::m + 1 + 2; }", (1, 25)),
            (
                "class A { Object o = @X D::m * 1 + 2 == 3 ? a : b; }",
                (1, 25),
            ),
            ("class A { Object o = 1 + @X D::m * 2; }", (1, 29)),
            ("class A { Object o = @X D::m instanceof @Y D; }", (1, 25)),
            (
                "class A { Object o = @X D::m instanceof R(int x); }",
                (1, 25),
            ),
            ("class A { Object o = b ? a : @X D::m ? c : d; }", (1, 33)),
            ("class A { Object o = @X D::m = 1; }", (1, 25)),
            ("class A { Object o = @X D::m += 1; }", (1, 25)),
            ("class A { Object o = a = @X D::m + 1; }", (1, 29)),
            ("class A { Object o = a[@X D::m + 1]; }", (1, 27)),
            ("class A { Object o = (@X D::m + 1); }", (1, 26)),
            ("class A { Object o = x -> @X D::m + 1; }", (1, 30)),
            ("class A { Object o = {@X D::m + 1}; }", (1, 26)),
            ("class A { Object o = new D[@X D::m + 1]; }", (1, 31)),
            (
                "class A { Object o = switch (x) { case D d when @X D::m == b -> 1; }; }",
                (1, 52),
            ),
            ("class A { Object o = @X() D::m + 1; }", (1, 25)),
            ("class A { Object o = @X(1) @Y D::m + 1; }", (1, 31)),
            ("class A { Object o = @X /* c */ D::m + 1; }", (1, 33)),
            ("class A { Object o = /* c */ @X D::m + 1; }", (1, 33)),
            ("class A { Object o = \n@X\nD::m + 1; }", (3, 1)),
            ("class A { Object o = @X D::new + 1; }", (1, 25)),
            ("class A { Object o = @X super::m + 1; }", (1, 25)),
            ("class A { Object o = @X f()::m + 1; }", (1, 25)),
            ("class A { Object o = @X <D>this()::m + 1; }", (1, 25)),
            ("class A { Object o = @X new D()::m + 1; }", (1, 25)),
            ("class A { Object o = @X \"s\"::m + 1; }", (1, 25)),
            ("class A { Object o = @X -1::m + 1; }", (1, 25)),
            ("class A { Object o = @X D::n::m + 1; }", (1, 25)),
            ("class A { Object o = @X (D) D::m + 1; }", (1, 29)),
            ("class A { Object o = @X a.D::m; }", (1, 25)),
            ("class A { Object o = @X D.f().e::m; }", (1, 25)),
            ("class A { Object o = @X D.super::m; }", (1, 25)),
            ("class A { Object o = @X super.a::m; }", (1, 25)),
            ("class A { Object o = @X D.class::m; }", (1, 25)),
            ("class A { Object o = @X int.class::m; }", (1, 25)),
            ("class A { Object o = @X D<?>.E::m; }", (1, 25)),
            ("class A { Object o = @X D<?>.E<?>::m + 1; }", (1, 25)),
            ("class A { Object o = @X int[]::m; }", (1, 25)),
            ("class A { Object o = @X D[]::new; }", (1, 25)),
            ("class A { Object o = @X D[] @Y []::m; }", (1, 25)),
            ("class A { Object o = @X D @Y []::m + 1; }", (1, 25)),
            ("class A { Object o = @X D<?>[]::m; }", (1, 25)),
            ("class A { Object o = @X D.this::m; }", (1, 25)),
            ("class A { Object o = @X D.E.this::m; }", (1, 25)),
            ("class A { Object o = @X D.super.a::m; }", (1, 25)),
            ("class A { void f() { g(@X D::m + 1); } }", (1, 27)),
            ("class A { void f() { return @X D::m + 1; } }", (1, 32)),
            ("class A { void f() { if (@X D::m == b) { } } }", (1, 29)),
            ("class A { void f() { assert b : @X D::m + 1; } }", (1, 36)),
            (
                "class A { void f() { for (D d : @X D::m + 1) { } } }",
                (1, 36),
            ),
            ("Object o = @X D::m + 1;", (1, 15)),
            ("enum E { X(@X D::m + 1) }", (1, 15)),
        ];
        for (source, (line, column)) in cases {
            let refused = Parsed::try_from(source.to_owned()).ok().and_then(|parsed| {
                format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).err()
            });

            assert_eq!(
                refused,
                Some(Located {
                    line_column: Some(LineColumn { line, column }),
                    message: "did not generate token \"@\"".to_owned(),
                }),
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_format_with_an_annotation_before_dimensions_that_a_name_follows_then_returns_the_oracle_rejection()
     {
        let cases = [
            ("(@X C[].x) c", 26),
            ("(@X int[].x) c", 26),
            ("(@X int[].x[]) c", 26),
            ("(@X C[].@Y x) c", 26),
            ("(@X a.C[].x) c", 26),
            ("(@X C[] @Y [].x) c", 26),
            ("(@X @Z(1) C[].x) c", 32),
            ("(@X C[].x & B) c", 26),
            ("(B & @X C[].x) c", 30),
            ("(@X C[].x) (c) -> 1", 26),
            ("A.<@X C[].x>f()", 28),
            ("new B<@X C[].x>()", 31),
            ("c instanceof @X C[].x", 38),
        ];
        for (expression, column) in cases {
            let source = format!("class A {{ Object o = {expression}; }}");
            let refused = Parsed::try_from(source).ok().and_then(|parsed| {
                format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).err()
            });

            assert_eq!(
                refused,
                Some(Located {
                    line_column: Some(LineColumn { line: 1, column }),
                    message: "did not generate token \"@\"".to_owned(),
                }),
                "{expression}"
            );
        }
    }

    #[test]
    fn when_format_with_an_annotated_type_that_a_name_follows_then_returns_the_oracle_output() {
        let cases = [
            ("(C[].x) c", "class A {\n  Object o = (C[].x) c;\n}\n"),
            (
                "(a.@X C[].x) c",
                "class A {\n  Object o = (a.@X C[].x) c;\n}\n",
            ),
            (
                "(C @X [].x) c",
                "class A {\n  Object o = (C @X [].x) c;\n}\n",
            ),
            (
                "(@X C @Y [].x) c",
                "class A {\n  Object o = (@X C @Y [].x) c;\n}\n",
            ),
            ("(@X C[]) c", "class A {\n  Object o = (@X C[]) c;\n}\n"),
            ("(@X int.x) c", "class A {\n  Object o = (@X int.x) c;\n}\n"),
            ("(@X C.x) c", "class A {\n  Object o = (@X C.x) c;\n}\n"),
            (
                "(@X C[].x c) -> 1",
                "class A {\n  Object o = (@X C[].x c) -> 1;\n}\n",
            ),
            (
                "(@X(new B() { int d; }) C @Y [].x) c",
                "class A {\n  Object o =\n      (@X(\n                  new B() {\n                    int d;\n                  })\n              C @Y []\n              .x)\n          c;\n}\n",
            ),
            (
                "(@X(new B() { int d; }) int.x) c",
                "class A {\n  Object o =\n      (@X(\n                  new B() {\n                    int d;\n                  })\n              int\n              .x)\n          c;\n}\n",
            ),
        ];
        for (expression, expected) in cases {
            let source = format!("class A {{ Object o = {expression}; }}");
            let parsed = Parsed::try_from(source).ok();

            let formatted = parsed.map(|parsed| {
                format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).map(|formatted| {
                    match formatted {
                        Stepped::Parsed(parse) => parse.text.clone(),
                        Stepped::Unparsed(text) => text,
                    }
                })
            });

            assert_eq!(formatted, Some(Ok(expected.to_owned())), "{expression}");
        }
    }

    #[test]
    fn when_gjf_pipeline_with_an_annotation_inside_its_tree_then_returns_the_oracle_output() {
        let cases = [
            (
                "class A { Object o = @X D<?>::m; }",
                "class A {\n  Object o = @X D<?>::m;\n}\n",
            ),
            (
                "class A { Object o = (@X D<?>::m) instanceof D; }",
                "class A {\n  Object o = (@X D<?>::m) instanceof D;\n}\n",
            ),
            (
                "class A { Object o = 1 + @X D::m; }",
                "class A {\n  Object o = 1 + @X D::m;\n}\n",
            ),
            (
                "class A { Object o = a = @X D::m; }",
                "class A {\n  Object o = a = @X D::m;\n}\n",
            ),
            (
                "class A { Object o = !@X D::m; }",
                "class A {\n  Object o = !@X D::m;\n}\n",
            ),
            (
                "class A { Object o = 1 + @X D::m + 2; }",
                "class A {\n  Object o = 1 + @X D::m + 2;\n}\n",
            ),
            (
                "class A { Object o = b ? @X D::m : c; }",
                "class A {\n  Object o = b ? @X D::m : c;\n}\n",
            ),
            (
                "class A { Object o = a[@X D::m]; }",
                "class A {\n  Object o = a[@X D::m];\n}\n",
            ),
            (
                "class A { Object o = x -> @X D::m; }",
                "class A {\n  Object o = x -> @X D::m;\n}\n",
            ),
            (
                "class A { Object o = @X(1) D::m; }",
                "class A {\n  Object o = @X(1) D::m;\n}\n",
            ),
            (
                "class A { Object o = @X // c\nD::m; }",
                "class A {\n  Object o =\n      @X // c\n          D\n          ::m;\n}\n",
            ),
            (
                "class A { Object o = @X D::new; }",
                "class A {\n  Object o = @X D::new;\n}\n",
            ),
            (
                "class A { Object o = @X D<?>.E<?>::m; }",
                "class A {\n  Object o = @X D<?>.E<?>::m;\n}\n",
            ),
            (
                "class A { Object o = @X int::m; }",
                "class A {\n  Object o = @X int::m;\n}\n",
            ),
            (
                "class A { Object o = @X int @Y []::m; }",
                "class A {\n  Object o = @X int @Y []::m;\n}\n",
            ),
            (
                "class A { Object o = @X D @Y []::new; }",
                "class A {\n  Object o = @X D @Y []::new;\n}\n",
            ),
            (
                "class A { Object o = @X D @Y [][]::m; }",
                "class A {\n  Object o = @X D @Y [][]::m;\n}\n",
            ),
            (
                "class A { Object o = @X D<?>.E @Y []::m; }",
                "class A {\n  Object o = @X D<?>.E @Y []::m;\n}\n",
            ),
            (
                "class A { Object o = @X super.a()::m; }",
                "class A {\n  Object o = @X super.a()::m;\n}\n",
            ),
            (
                "class A { Object o = @X D.super.a()::m; }",
                "class A {\n  Object o = @X D.super.a()::m;\n}\n",
            ),
            (
                "class A { Object o = @X D.f().g()::m; }",
                "class A {\n  Object o = @X D.f().g()::m;\n}\n",
            ),
            (
                "class A { Object o = @X a[0]::m; }",
                "class A {\n  Object o = @X a[0]::m;\n}\n",
            ),
            (
                "class A { Object o = @X D.f()::m; }",
                "class A {\n  Object o = @X D.f()::m;\n}\n",
            ),
            (
                "class A { void f() { g(a, @X D::m, b); } }",
                "class A {\n  void f() {\n    g(a, @X D::m, b);\n  }\n}\n",
            ),
            (
                "class A { void f() { g(a, @X super::m,\nb, 1,\nc, 2); } }",
                "class A {\n  void f() {\n    g(a, @X super::m, b, 1, c, 2);\n  }\n}\n",
            ),
            (
                "class A { void f() { g(\na, @X\nsuper::m,\nb, 1,\nc, 2); } }",
                "class A {\n  void f() {\n    g(a, @X super::m, b, 1, c, 2);\n  }\n}\n",
            ),
            (
                "class A { void f() { g(@Xxxxxxxxxxxx D::m, bbbbbbbbb, ccccccccc, ddddddddd, eeeeeeeee, fffffffff, ggggggggg, hhhhhhhhh, iiiiii); } }",
                "class A {\n  void f() {\n    g(\n        @Xxxxxxxxxxxx D::m, bbbbbbbbb, ccccccccc, ddddddddd, eeeeeeeee, fffffffff, ggggggggg,\n        hhhhhhhhh, iiiiii);\n  }\n}\n",
            ),
        ];
        for (source, expected) in cases {
            let formatted = crate::pipeline::Profile::Gjf.pipeline()(source)
                .map_err(|rejection| rejection.message);

            assert_eq!(formatted.as_deref(), Ok(expected), "{source:?}");
        }
    }

    #[test]
    fn when_format_with_a_var_led_parameter_type_then_returns_its_token_check_rejection() {
        let cases = [
            (
                "class A {\n  void m(var<T> a) {}\n}\n",
                "expected token: '<'; generated a instead",
            ),
            (
                "class A {\n  void m(var<T>.x a) {}\n}\n",
                "expected token: '<'; generated a instead",
            ),
            (
                "class A {\n  void m(@B var.x a) {}\n}\n",
                "expected token: '.'; generated a instead",
            ),
            (
                "class A {\n  void m(final var.x a) {}\n}\n",
                "expected token: '.'; generated a instead",
            ),
            (
                "class A {\n  void m(var.x... a) {}\n}\n",
                "expected token: '.'; generated a instead",
            ),
            (
                "class A {\n  void m(int a, var.var b) {}\n}\n",
                "expected token: '.'; generated b instead",
            ),
            (
                "record R(var<T> a) {}\n",
                "expected token: '<'; generated a instead",
            ),
        ];
        for (input, expected) in cases {
            let parsed = Parsed::try_from(input.to_owned()).ok();

            let message = match parsed
                .map(|parsed| format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()))
            {
                Some(Err(Located { message, .. })) => message,
                Some(Ok(_)) | None => String::new(),
            };

            assert_eq!(message, expected, "{input}");
        }
    }

    #[test]
    fn when_gjf_pipeline_with_a_var_led_receiver_type_then_returns_its_sync_rejection() {
        let cases = [
            (
                "class A {\n  void m(var<T> this) {}\n}\n",
                (2, "did not generate token \"<\""),
            ),
            (
                "class A {\n  void m(@B var.x this) {}\n}\n",
                (2, "did not generate token \".\""),
            ),
            (
                "class A {\n  void m(final var.x this, int a) {}\n}\n",
                (2, "did not generate token \".\""),
            ),
            (
                "class A {\n  void m(var.var this) {}\n}\n",
                (2, "did not generate token \".\""),
            ),
            (
                "class A {\n  void m(var.x\n      this) {}\n}\n",
                (3, "did not generate token \".\""),
            ),
        ];
        for (input, (line, message)) in cases {
            let rejection = crate::pipeline::Profile::Gjf.pipeline()(input)
                .map_err(|rejection| (rejection.line_column.map(|at| at.line), rejection.message));

            assert_eq!(
                rejection.err(),
                Some((Some(line), message.to_owned())),
                "{input}"
            );
        }
    }

    #[test]
    fn when_pipelines_with_a_qualified_name_of_a_later_parameter_then_returns_the_rejection_of_gjf_alone()
     {
        let cases = [
            (
                "class A { void f(int a, A b.c) { } }",
                25,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { void f(int a, A b.c, int d) { } }",
                25,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { void f(int a, A b /* c */ . c) { } }",
                25,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { A(int a, A b.c) { } }",
                20,
                "expected token: 'b'; generated c instead",
            ),
            (
                "import x.b; class A { void f(int a, A b.c) { } }",
                37,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { void f(int a, A a.b.c) { } }",
                25,
                "expected token: 'a'; generated c instead",
            ),
            (
                "class A { void f(int a, A b.b) { } }",
                25,
                "expected token: '.'; generated ) instead",
            ),
            (
                "class A { void f(int a, A b // c\n.c) { } }",
                25,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { void f(int a, A b. /* c */ c) { } }",
                25,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { void f(int a, A \\u0062.c) { } }",
                25,
                "expected token: '\\'; generated c instead",
            ),
            (
                "class A { void f(int a, A b\\u002ec) { } }",
                25,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { void f(int a, A b.\\u0062) { } }",
                25,
                "expected token: '.'; generated ) instead",
            ),
            (
                "class A { void f(int a, A[] b.c) { } }",
                25,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { void f(int a, A @X [] b.c) { } }",
                28,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { void f(int a, final A b.c) { } }",
                31,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { void f(int a, @X A b.c) { } }",
                28,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { void f(int a, int b.c) { } }",
                25,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { void f(int a, void b.c) { } }",
                25,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { void f(int a, a.D<E> b.c) { } }",
                29,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { void f(int a, int b, A b.c) { } }",
                32,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { void f(int a, A b.c, A d.e) { } }",
                25,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { void f(int a, A b.c, A... d) { } }",
                25,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { int f(int a, A b.c) { } }",
                24,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { <T> void f(int a, A b.c) { } }",
                29,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { A f(int a, A b.c)[] { } }",
                22,
                "expected token: 'b'; generated c instead",
            ),
            (
                "interface A { void f(int a, A b.c); }",
                29,
                "expected token: 'b'; generated c instead",
            ),
            (
                "@interface A { int f(int a, A b.c); }",
                29,
                "expected token: 'b'; generated c instead",
            ),
            (
                "enum A { B { void f(int a, A b.c) { } } }",
                28,
                "expected token: 'b'; generated c instead",
            ),
            (
                "record A(int z) { void f(int a, A b.c) { } }",
                33,
                "expected token: 'b'; generated c instead",
            ),
            (
                "record A(int z) { A(int a, A b.c) { } }",
                28,
                "expected token: 'b'; generated c instead",
            ),
            (
                "void f(int a, A b.c) { }",
                15,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { void f(A this, A b.c) { } }",
                26,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { class C { C(A A.this, A b.c) { } } }",
                33,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { void f(@X((int a) -> 1) A b.c, A d.e) { } }",
                42,
                "expected token: 'd'; generated e instead",
            ),
            (
                "class A { void f(int a, @X((int a) -> 1) A b.c) { } }",
                42,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { void f(@X(new C() { void g(int a, A b.c) { } }) int d) { } }",
                45,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { void f(int a, @X(new C() { void g(int c, A b.c) { } }) A d.e) { } }",
                52,
                "expected token: 'b'; generated c instead",
            ),
            (
                "class A { void f(int a, @X(new C() { void g() { } }) A b.c) { } }",
                54,
                "expected token: 'b'; generated c instead",
            ),
        ];
        for (source, column, message) in cases {
            let [formatted, cleaned] = [
                crate::pipeline::Profile::Gjf,
                crate::pipeline::Profile::UnusedImports,
            ]
            .map(|profile| {
                profile.pipeline()(source).map_err(|rejection| {
                    (
                        rejection.line_column.map(|at| (at.line, at.column)),
                        rejection.message,
                    )
                })
            });

            assert_eq!(
                formatted.err(),
                Some((Some((1, column)), message.to_owned())),
                "{source}"
            );
            assert_eq!(cleaned.ok().as_deref(), Some(source), "{source}");
        }
    }

    #[test]
    fn when_format_with_a_var_led_parameter_type_named_var_then_returns_it_unchanged() {
        let cases = [
            "class A {\n  void m(var.x var) {}\n}\n",
            "record R(var.x var) {}\n",
        ];
        for input in cases {
            let parsed = Parsed::try_from(input.to_owned()).ok();

            let formatted = parsed.map(|parsed| {
                format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).map(|formatted| {
                    match formatted {
                        Stepped::Parsed(Parse::ImportsOrdered(parsed)) => {
                            (true, parsed.text.clone())
                        }
                        Stepped::Parsed(Parse::ImportsUnread(parsed)) => {
                            (false, parsed.text.clone())
                        }
                        Stepped::Unparsed(text) => (false, text),
                    }
                })
            });

            assert_eq!(formatted, Some(Ok((true, input.to_owned()))), "{input}");
        }
    }

    #[test]
    fn when_gjf_pipeline_with_gjf_fixture_inputs_formatted_as_given_then_returns_them() {
        let inputs = [
            include_str!("../tests/fixtures/gjf/accept-yield-statement-outside-switch/input.java"),
            include_str!(
                "../tests/fixtures/gjf/annotated-array-access-method-reference-after-comment/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/annotated-array-creation-method-reference-after-comment/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/annotated-boolean-method-reference-after-comment/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/annotated-call-method-reference-after-comment/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/annotated-char-method-reference-after-comment/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/annotated-generic-name-method-reference-after-comment/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/annotated-generic-void-method-after-comment/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/annotated-integer-method-reference-after-comment/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/annotated-literal-method-reference-after-comment/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/annotated-name-method-reference-after-comment/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/annotated-new-method-reference-after-comment/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/annotated-null-method-reference-after-comment/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/annotated-select-call-method-reference-after-comment/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/annotated-super-method-reference-after-comment/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/annotated-this-method-reference-after-comment/input.java"
            ),
            include_str!("../tests/fixtures/gjf/case-assignment-constant/input.java"),
            include_str!("../tests/fixtures/gjf/case-conditional-constant/input.java"),
            include_str!("../tests/fixtures/gjf/case-guard-name/input.java"),
            include_str!("../tests/fixtures/gjf/case-guard-parenthesized/input.java"),
            include_str!("../tests/fixtures/gjf/case-label-call-of-type-name/input.java"),
            include_str!("../tests/fixtures/gjf/case-label-primitive-selects/input.java"),
            include_str!("../tests/fixtures/gjf/case-label-void-pattern/input.java"),
            include_str!("../tests/fixtures/gjf/case-label-void-record-pattern/input.java"),
            include_str!("../tests/fixtures/gjf/cast-primitive-selects/input.java"),
            include_str!("../tests/fixtures/gjf/catch-parameter-var-select-named-var/input.java"),
            include_str!("../tests/fixtures/gjf/cleanup-enum-constant-arguments-only/input.java"),
            include_str!("../tests/fixtures/gjf/decl-annotated-varargs-after-comment/input.java"),
            include_str!(
                "../tests/fixtures/gjf/decl-field-annotated-dimensions-around-name/input.java"
            ),
            include_str!("../tests/fixtures/gjf/decl-field-annotated-name-dimension/input.java"),
            include_str!("../tests/fixtures/gjf/decl-field-annotated-type-dimension/input.java"),
            include_str!("../tests/fixtures/gjf/decl-fields-annotated-dimensions/input.java"),
            include_str!("../tests/fixtures/gjf/decl-type-parameter-annotations/input.java"),
            include_str!("../tests/fixtures/gjf/decl-varargs-annotations/input.java"),
            include_str!("../tests/fixtures/gjf/expr-lambda-params/input.java"),
            include_str!("../tests/fixtures/gjf/expr-parenthesized-primaries/input.java"),
            include_str!("../tests/fixtures/gjf/expr-primaries-in-declarators/input.java"),
            include_str!(
                "../tests/fixtures/gjf/expr-tabular-rows-without-trailing-comma/input.java"
            ),
            include_str!("../tests/fixtures/gjf/for-init-annotated-head-assignment/input.java"),
            include_str!("../tests/fixtures/gjf/for-init-annotated-head-call/input.java"),
            include_str!("../tests/fixtures/gjf/ident-cjk/input.java"),
            include_str!("../tests/fixtures/gjf/ident-combining-mark/input.java"),
            include_str!("../tests/fixtures/gjf/ident-currency/input.java"),
            include_str!("../tests/fixtures/gjf/ident-greek/input.java"),
            include_str!(
                "../tests/fixtures/gjf/instanceof-annotated-generic-array-method-reference/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/instanceof-annotation-array-method-reference-binding/input.java"
            ),
            include_str!("../tests/fixtures/gjf/instanceof-array-select/input.java"),
            include_str!(
                "../tests/fixtures/gjf/instanceof-array-select-annotated-member/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/instanceof-array-select-annotated-name-binding/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/instanceof-array-select-array-method-reference/input.java"
            ),
            include_str!("../tests/fixtures/gjf/instanceof-array-select-binding/input.java"),
            include_str!(
                "../tests/fixtures/gjf/instanceof-array-select-generic-member-binding/input.java"
            ),
            include_str!("../tests/fixtures/gjf/instanceof-array-select-type-arguments/input.java"),
            include_str!("../tests/fixtures/gjf/instanceof-array-type-arguments/input.java"),
            include_str!("../tests/fixtures/gjf/instanceof-array-type-arguments-forms/input.java"),
            include_str!(
                "../tests/fixtures/gjf/instanceof-array-type-arguments-patterns/input.java"
            ),
            include_str!("../tests/fixtures/gjf/instanceof-array-type-arguments-select/input.java"),
            include_str!(
                "../tests/fixtures/gjf/instanceof-generic-array-method-reference/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/instanceof-generic-array-method-reference-operators/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/instanceof-generic-array-method-reference-patterns/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/instanceof-generic-array-method-reference-selectors/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/instanceof-generic-member-array-method-reference/input.java"
            ),
            include_str!("../tests/fixtures/gjf/javadoc-markdown-indented-code/input.java"),
            include_str!("../tests/fixtures/gjf/javadoc-markdown-link-definition/input.java"),
            include_str!("../tests/fixtures/gjf/javadoc-markdown-link-definition-angle/input.java"),
            include_str!("../tests/fixtures/gjf/javadoc-markdown-setext-heading/input.java"),
            include_str!("../tests/fixtures/gjf/javadoc-markdown-short/input.java"),
            include_str!("../tests/fixtures/gjf/javadoc-markdown-table/input.java"),
            include_str!("../tests/fixtures/gjf/javadoc-markdown-thematic-break/input.java"),
            include_str!("../tests/fixtures/gjf/lambda-after-comparison-argument/input.java"),
            include_str!("../tests/fixtures/gjf/lambda-after-greater-than/input.java"),
            include_str!("../tests/fixtures/gjf/lambda-block-selectors/input.java"),
            include_str!("../tests/fixtures/gjf/lambda-parameter-primitive-selects/input.java"),
            include_str!("../tests/fixtures/gjf/lambda-parameter-var-generic-named-var/input.java"),
            include_str!("../tests/fixtures/gjf/lambda-parameter-var-select-named-var/input.java"),
            include_str!(
                "../tests/fixtures/gjf/lambda-var-annotated-trailing-dimension-parameter-after-comment/input.java"
            ),
            include_str!("../tests/fixtures/gjf/lambda-varargs-parameters/input.java"),
            include_str!("../tests/fixtures/gjf/local-annotated-multiple-declarators/input.java"),
            include_str!(
                "../tests/fixtures/gjf/local-final-annotated-multiple-declarators/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/local-imported-type-annotation-declarators/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/local-type-annotated-multiple-declarators/input.java"
            ),
            include_str!("../tests/fixtures/gjf/module-empty/input.java"),
            include_str!("../tests/fixtures/gjf/negative-integer-literal-minimum/input.java"),
            include_str!(
                "../tests/fixtures/gjf/parameter-primitive-select-annotated-varargs/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/parameter-primitive-select-bracketed-annotated-varargs/input.java"
            ),
            include_str!("../tests/fixtures/gjf/parameter-primitive-selects/input.java"),
            include_str!("../tests/fixtures/gjf/pattern-var-type-named-var/input.java"),
            include_str!(
                "../tests/fixtures/gjf/record-compact-constructor-type-parameters/input.java"
            ),
            include_str!(
                "../tests/fixtures/gjf/record-compact-constructor-type-parameters-other-name/input.java"
            ),
            include_str!("../tests/fixtures/gjf/record-component-annotated-dims/input.java"),
            include_str!("../tests/fixtures/gjf/record-component-annotated-varargs/input.java"),
            include_str!("../tests/fixtures/gjf/switch-yield-prefix-increment/input.java"),
            include_str!("../tests/fixtures/gjf/type-argument-primitive-select/input.java"),
            include_str!("../tests/fixtures/gjf/type-test-var-array-select/input.java"),
            include_str!("../tests/fixtures/gjf/types-annotated-arguments/input.java"),
            include_str!("../tests/fixtures/gjf/types-annotated-wildcard/input.java"),
            include_str!("../tests/fixtures/gjf/types-argument-member-select/input.java"),
            include_str!("../tests/fixtures/gjf/variable-var-select-named-var/input.java"),
            include_str!("../tests/fixtures/gjf/void-annotated-parameter-after-comment/input.java"),
            include_str!("../tests/fixtures/gjf/void-cast-name-after-comment/input.java"),
            include_str!("../tests/fixtures/gjf/void-catch-union-after-comment/input.java"),
            include_str!("../tests/fixtures/gjf/void-extends-after-comment/input.java"),
            include_str!("../tests/fixtures/gjf/void-implements-after-comment/input.java"),
            include_str!("../tests/fixtures/gjf/void-instanceof-pattern-after-comment/input.java"),
            include_str!("../tests/fixtures/gjf/void-interface-extends-after-comment/input.java"),
        ];
        for input in inputs {
            let formatted = crate::pipeline::Profile::Gjf.pipeline()(input)
                .map_err(|rejection| rejection.message);

            assert_eq!(formatted.as_deref(), Ok(input), "{input}");
        }
    }

    #[test]
    fn when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line() {
        let cases = [
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-annotated-segment-call/input.java"),
                include_str!("../tests/fixtures/gjf/reject-annotated-segment-call/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-call-arguments-without-comma/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-call-arguments-without-comma/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-chained-call/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-chained-call/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-qualified-call/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-qualified-call/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotations/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotations/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-value/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-value/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-pairs/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-pairs/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-array/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-array/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-nested/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-nested/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-integers/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-integers/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-texts/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-texts/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-text-block/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-text-block/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-calls/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-calls/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-doubles/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-doubles/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-floats/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-floats/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-hexadecimal-floats/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-hexadecimal-floats/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-empty/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-empty/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-unary/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-unary/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-binary/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-binary/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-conditional/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-conditional/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-parenthesized/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-parenthesized/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-casts/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-casts/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-generic-this-invocation/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-generic-this-invocation/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-generic-super-invocation/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-generic-super-invocation/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-typed-segment-call/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-typed-segment-call/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-typed-segment-class-literal/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-typed-segment-class-literal/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-nameless-lambda-parameter/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-nameless-lambda-parameter/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand-names/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand-names/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand-basics/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand-basics/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand-typed-names/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand-typed-names/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand-selectors/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand-selectors/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-operand-lambda/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-class-literals/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-class-literals/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-selectors/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-selectors/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-intersection-casts/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-intersection-casts/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-void-casts/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-void-casts/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-casts/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-casts/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-member-casts/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-member-casts/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-array-casts/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-array-casts/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-type-tests/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-type-tests/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-void-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-void-type-tests/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-this/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-this/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-array-accesses/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-array-accesses/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-assignment-arguments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-assignment-arguments/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-explicit-type-argument-calls/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-explicit-type-argument-calls/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-literal-calls/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-literal-calls/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-inner-creations/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-inner-creations/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-inner-empty-bodies/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-inner-empty-bodies/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-inner-class-members/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-inner-class-members/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-super-references/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-super-references/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-qualified-super-references/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-qualified-super-references/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-super-selects/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-super-selects/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-qualified-super-selects/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-qualified-super-selects/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-super-calls/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-super-calls/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-selected-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-selected-type-tests/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-reference-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-reference-type-tests/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-selected-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-selected-type-tests/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-argued-array-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-argued-array-type-tests/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-argued-array-selected-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-argued-array-selected-type-tests/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-reference-type-test-selectors/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-reference-type-test-selectors/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-binding-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-binding-type-tests/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-binding-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-binding-type-tests/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-record-type-tests/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-record-type-tests/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-method-references/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-method-references/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-method-references/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-method-references/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-generic-method-references/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-generic-method-references/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-argued-method-references/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-argued-method-references/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-this-calls/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-this-calls/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-selector-super-calls/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-selector-super-calls/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-parameterized-casts/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-parameterized-casts/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-type-argument-casts/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-type-argument-casts/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-selected-type-argument-casts/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-selected-type-argument-casts/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-selected-type-annotations/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-selected-type-annotations/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-primitive-array-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-primitive-array-method-reference/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-named-array-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-named-array-method-reference/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-array-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-array-method-reference/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-member-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-member-method-reference/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-name-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-name-method-reference/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-this-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-this-method-reference/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-super-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-super-method-reference/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-super-select-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-super-select-method-reference/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-super-select-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-super-select-method-reference/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-field-select-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-field-select-method-reference/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-class-literal-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-class-literal-method-reference/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-typed-segment-class-literal-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-typed-segment-class-literal-method-reference/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-primitive-class-literal-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-primitive-class-literal-method-reference/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-inner-creation/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-inner-creation/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-typed-segment-this/input.java"),
                include_str!("../tests/fixtures/gjf/reject-typed-segment-this/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-typed-segment-super-select/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-super-select/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-typed-segment-super-call/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-super-call/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-super-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-super-reference/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-typed-segment-generic-call/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-generic-call/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-switch-expression-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-switch-expression-after-newline/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-negative-literal-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-negative-literal-after-comment/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-type-type-parameters/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-type-type-parameters/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-annotation-type-extends/input.java"),
                include_str!("../tests/fixtures/gjf/reject-annotation-type-extends/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-annotated-dimension-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-annotated-dimension-parameter-after-comment/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-annotated-dimension-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-annotated-dimension-parameter-after-newline/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-annotated-second-dimension-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-annotated-second-dimension-parameter-after-comment/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-annotated-second-dimension-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-annotated-second-dimension-parameter-after-newline/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-identifier-expected-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-identifier-expected-after-newline/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-identifier-expected-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-identifier-expected-after-comment/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-identifier-expected-after-block-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-identifier-expected-after-block-comment/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-identifier-expected-in-parameters/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-identifier-expected-in-parameters/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-reparse-fence-info-newline/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-reparse-fence-info-newline/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-reparse-fence-info-line-feed/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-reparse-fence-info-line-feed/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-reparse-fence-info-carriage-return/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-reparse-fence-info-carriage-return/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-missing-semicolon/input.java"),
                include_str!("../tests/fixtures/gjf/reject-missing-semicolon/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-unbalanced-brace/input.java"),
                include_str!("../tests/fixtures/gjf/reject-unbalanced-brace/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/ident-illegal-arrow/input.java"),
                include_str!("../tests/fixtures/gjf/ident-illegal-arrow/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/ident-illegal-bullet/input.java"),
                include_str!("../tests/fixtures/gjf/ident-illegal-bullet/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/ident-illegal-ideographic-space/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/ident-illegal-ideographic-space/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/ident-supplementary/input.java"),
                include_str!("../tests/fixtures/gjf/ident-supplementary/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-bad-annotation/input.java"),
                include_str!("../tests/fixtures/gjf/reject-bad-annotation/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-broken-lambda/input.java"),
                include_str!("../tests/fixtures/gjf/reject-broken-lambda/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-case-without-switch/input.java"),
                include_str!("../tests/fixtures/gjf/reject-case-without-switch/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-supplementary-separator/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-supplementary-separator/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-else-without-if/input.java"),
                include_str!("../tests/fixtures/gjf/reject-else-without-if/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-escaped-char-literal/input.java"),
                include_str!("../tests/fixtures/gjf/reject-escaped-char-literal/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-escaped-comment/input.java"),
                include_str!("../tests/fixtures/gjf/reject-escaped-comment/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-escaped-identifier-part/input.java"),
                include_str!("../tests/fixtures/gjf/reject-escaped-identifier-part/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-escaped-identifier-start/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-escaped-identifier-start/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-escaped-keyword/input.java"),
                include_str!("../tests/fixtures/gjf/reject-escaped-keyword/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-escaped-operator/input.java"),
                include_str!("../tests/fixtures/gjf/reject-escaped-operator/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-escaped-whitespace/input.java"),
                include_str!("../tests/fixtures/gjf/reject-escaped-whitespace/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-extra-brace/input.java"),
                include_str!("../tests/fixtures/gjf/reject-extra-brace/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-illegal-escape/input.java"),
                include_str!("../tests/fixtures/gjf/reject-illegal-escape/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-malformed-generic/input.java"),
                include_str!("../tests/fixtures/gjf/reject-malformed-generic/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-missing-paren/input.java"),
                include_str!("../tests/fixtures/gjf/reject-missing-paren/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-position-after-cleanup/input.java"),
                include_str!("../tests/fixtures/gjf/reject-position-after-cleanup/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-position-later-line/input.java"),
                include_str!("../tests/fixtures/gjf/reject-position-later-line/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-unclosed-comment/input.java"),
                include_str!("../tests/fixtures/gjf/reject-unclosed-comment/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-unterminated-text-block/input.java"),
                include_str!("../tests/fixtures/gjf/reject-unterminated-text-block/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-before-semicolon/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-before-semicolon/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-type-arguments-before-call/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-before-call/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::GjfReflow,
                include_str!(
                    "../tests/fixtures/gjf-reflow/reject-reflow-fence-info-escape/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf-reflow/reject-reflow-fence-info-escape/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::GjfReflow,
                include_str!(
                    "../tests/fixtures/gjf-reflow/reject-reflow-method-reference-receiver/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf-reflow/reject-reflow-method-reference-receiver/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::GjfReflow,
                include_str!(
                    "../tests/fixtures/gjf-reflow/reject-reflow-index-receiver/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf-reflow/reject-reflow-index-receiver/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::GjfReflow,
                include_str!(
                    "../tests/fixtures/gjf-reflow/reject-reflow-type-test-sum-in-comparison/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf-reflow/reject-reflow-type-test-sum-in-comparison/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::GjfReflow,
                include_str!(
                    "../tests/fixtures/gjf-reflow/reject-reflow-type-test-comparison-of-sum/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf-reflow/reject-reflow-type-test-comparison-of-sum/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::GjfReflow,
                include_str!(
                    "../tests/fixtures/gjf-reflow/reject-reflow-comparison-operand/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf-reflow/reject-reflow-comparison-operand/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::GjfReflow,
                include_str!(
                    "../tests/fixtures/gjf-reflow/reject-reflow-text-block-operand/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf-reflow/reject-reflow-text-block-operand/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-annotation-before-index/input.java"),
                include_str!("../tests/fixtures/gjf/reject-annotation-before-index/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-method-reference/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-name-annotation-before-index/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-name-annotation-before-index/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-operand-annotation-before-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-operand-annotation-before-method-reference/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-arguments-before-inner-creation/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-arguments-before-inner-creation/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-arguments-before-select-after-index/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-arguments-before-select-after-index/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-arguments-before-select-call/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-arguments-before-select-call/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-arguments-before-select-field/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-arguments-before-select-field/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-call-index/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-call-index/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-class-literal/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-class-literal/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-creation/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-creation/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-index/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-index/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-newline/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-select-call/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-select-call/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-select-index/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-select-index/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-this/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-index-after-this/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-method-reference-after-literal/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-method-reference-after-literal/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-method-reference-after-parenthesized/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-method-reference-after-parenthesized/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-type-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-type-annotation-block-lambda/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-class-extends-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-class-extends-annotation-block-lambda/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-class-implements-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-class-implements-annotation-block-lambda/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-class-type-parameter-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-class-type-parameter-annotation-block-lambda/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-annotation-block-lambda/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-interface-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-interface-annotation-block-lambda/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-interface-extends-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-interface-extends-annotation-block-lambda/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-local-class-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-class-annotation-block-lambda/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-nested-class-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-nested-class-annotation-block-lambda/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-record-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-annotation-block-lambda/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-record-component-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-component-annotation-block-lambda/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-record-implements-annotation-block-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-implements-annotation-block-lambda/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-annotation-block-lambda-return/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-annotation-block-lambda-return/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-annotation-block-lambda-statement/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-annotation-block-lambda-statement/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-annotation-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-annotation-after-newline/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-annotation-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-annotation-after-comment/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-annotation-int/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-annotation-int/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-annotation-class-type/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-annotation-class-type/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-annotations/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-then-annotations/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-annotation-type-parameters-then-annotation/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-annotation-type-parameters-then-annotation/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-constructor-type-parameters-then-annotation-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-constructor-type-parameters-then-annotation-after-newline/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-constructor-type-parameters-then-annotation-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-constructor-type-parameters-then-annotation-after-comment/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-member-constructor-type-parameters-then-annotation-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-member-constructor-type-parameters-then-annotation-after-newline/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-member-constructor-type-parameters-then-annotation-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-member-constructor-type-parameters-then-annotation-after-comment/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-compact-constructor-other-name/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-compact-constructor-other-name/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-array-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-array-select/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-array-select-annotation-arguments-before-dot/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-array-select-annotation-arguments-before-dot/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-cast-selected-type-argument-empty-annotation-arguments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cast-selected-type-argument-empty-annotation-arguments/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-local-selected-type-argument-empty-annotation-arguments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-selected-type-argument-empty-annotation-arguments/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-array-select-annotation-before-dot/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-array-select-annotation-before-dot/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-cast-selected-type-argument-annotation-arguments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cast-selected-type-argument-annotation-arguments/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-local-selected-type-argument-annotation-arguments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-selected-type-argument-annotation-arguments/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-parameter-var-select/input.java"),
                include_str!("../tests/fixtures/gjf/reject-parameter-var-select/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-record-component-var-select/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-component-var-select/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-parameter-var-array-select/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-parameter-var-array-select/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-receiver-var-select/input.java"),
                include_str!("../tests/fixtures/gjf/reject-receiver-var-select/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-receiver-var-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-receiver-var-select/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-lambda-parameter-var-select/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-var-select/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-var-array-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-var-array-select/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-var-type-arguments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-var-type-arguments/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-catch-parameter-var-select/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-catch-parameter-var-select/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-catch-parameter-union-var-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-catch-parameter-union-var-select/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-field-var-select/input.java"),
                include_str!("../tests/fixtures/gjf/reject-field-var-select/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-local-var-select/input.java"),
                include_str!("../tests/fixtures/gjf/reject-local-var-select/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-for-variable-var-select/input.java"),
                include_str!("../tests/fixtures/gjf/reject-for-variable-var-select/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-pattern-var-select/input.java"),
                include_str!("../tests/fixtures/gjf/reject-pattern-var-select/expected.error"),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-select/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-array-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-array-select/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-pattern-var-select-named-var/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-pattern-var-select-named-var/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-select-named-var/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-select-named-var/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-array-select-named-var/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-array-select-named-var/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-annotated-array-select-named-var/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-annotated-array-select-named-var/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-array-annotated-array-select-named-var/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-component-pattern-var-array-annotated-array-select-named-var/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-type-test-component-pattern-var-select-named-var/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-test-component-pattern-var-select-named-var/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-record-pattern-var-select/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-pattern-var-select/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-pattern-var-array-select/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-pattern-var-array-select/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-record-pattern-var-array-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-pattern-var-array-select/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-array-type-arguments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-array-type-arguments/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-array-type-arguments-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-array-type-arguments-select/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-case-final-underscore-component/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-final-underscore-component/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-generic-annotated-array-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-generic-annotated-array-method-reference/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-member-annotated-array-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-member-annotated-array-method-reference/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-annotation-creator-pushback/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-annotation-creator-pushback/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-type-argument-annotated-creator/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-type-argument-annotated-creator/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-qualified-annotated-creator/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-qualified-annotated-creator/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-qualified-bracketed-annotated-creator/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-qualified-bracketed-annotated-creator/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-direct-annotation-annotated-creator/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-direct-annotation-annotated-creator/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-record-varargs-type-argument-annotated-creator/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-varargs-type-argument-annotated-creator/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-record-varargs-annotation-creator-pushback/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-varargs-annotation-creator-pushback/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-varargs-type-argument-annotated-creator/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-varargs-type-argument-annotated-creator/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-varargs-annotation-creator-pushback/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-varargs-annotation-creator-pushback/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference-generic-invocation/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference-generic-invocation/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference-typed-segment-call/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference-typed-segment-call/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference-nameless-lambda-parameter/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference-nameless-lambda-parameter/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference-annotated-names/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference-annotated-names/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference-annotated-arrays/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference-annotated-arrays/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference-annotated-generics/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference-annotated-generics/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference-annotated-supers/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference-annotated-supers/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference-annotated-heads/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference-annotated-heads/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference-annotated-parenthesized/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference-annotated-parenthesized/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference-annotated-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-generic-array-method-reference-annotated-lambda/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-array-select-array-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-array-select-array-method-reference/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-final-generic-array-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-final-generic-array-method-reference/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-final-method-reference-operators/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-final-method-reference-operators/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-generic-array-method-references/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-segment-call-annotation-annotated-generic-array-method-references/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-markdown-list-marker-past-tab/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-markdown-list-marker-past-tab/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-markdown-list-marker-past-partial-tab/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-markdown-list-marker-past-partial-tab/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-markdown-list-marker-past-unspaced/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-markdown-list-marker-past-unspaced/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-whitespace-form-feed-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-whitespace-form-feed-newline/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-whitespace-newline-form-feed/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-whitespace-newline-form-feed/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!("../tests/fixtures/gjf/reject-form-feed-line-after-class/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-form-feed-line-after-class/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-form-feed-line-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-form-feed-line-after-comment/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cleanup-joined-markdown-comments/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotations-without-declaration/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotations-without-declaration/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-annotations-without-declaration-after-dropped-semicolon/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotations-without-declaration-after-dropped-semicolon/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-without-name/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-without-name/expected.error"
                ),
            ),
            (
                crate::pipeline::Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-without-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-without-name-after-comment/expected.error"
                ),
            ),
        ];
        for (profile, input, error) in cases {
            let line = profile.pipeline()(input)
                .map_err(|rejection| rejection.line_column.map(|at| at.line));
            let expected = error
                .strip_prefix('L')
                .and_then(|rest| rest.split(' ').next())
                .and_then(|line| line.parse::<usize>().ok());

            assert_eq!(line.err(), Some(expected), "{input}");
        }
    }

    #[test]
    fn when_gjf_pipeline_with_an_escaped_parameter_then_returns_the_oracle_line() {
        let cases = [
            (
                "class A {\n  void m() {\n    try {\n    } catch (\n        \\u002f\\u002a c \\u002a\\u002f final Exception e) {}\n  }\n}\n",
                "L5 google-java-format(google-java-format) error: did not generate token \"\\\"",
            ),
            (
                "class A {\n  void m() {\n    try {\n    } catch (\n        \\u002f\\u002a c \\u002a\\u002f final A | B e) {}\n  }\n}\n",
                "L5 google-java-format(google-java-format) error: did not generate token \"\\\"",
            ),
            (
                "class A {\n  Object o =\n      (var a,\n          var \\u0062) -> a;\n}\n",
                "L3 google-java-format(google-java-format) error: expected token: '\\'; generated b instead",
            ),
        ];
        for (input, error) in cases {
            let line = crate::pipeline::Profile::Gjf.pipeline()(input)
                .map_err(|rejection| rejection.line_column.map(|at| at.line));
            let expected = error
                .strip_prefix('L')
                .and_then(|rest| rest.split(' ').next())
                .and_then(|line| line.parse::<usize>().ok());

            assert_eq!(line.err(), Some(expected), "{input}");
        }
    }

    #[test]
    fn when_pipelines_with_a_bullet_followed_by_a_tab_then_returns_the_oracle_output() {
        let cases = [
            ("/// -\tab\nclass A {}", "/// -\tab\nclass A {}\n"),
            (
                "///   -\ta\n///   b\nclass A {}",
                "/// -\ta b\nclass A {}\n",
            ),
            ("/// -\t\nclass A {}", "/// -\nclass A {}\n"),
            ("/// > -\ta\nclass A {}", "/// >\n/// > -\ta\nclass A {}\n"),
            (
                "/// ```\n/// -\ta\n/// ```\nclass A {}",
                "/// ```\n/// -\ta\n/// ```\nclass A {}\n",
            ),
            (
                "/// p\n///\n///     -\ta\nclass A {}",
                "/// p\n///\n///     -\ta\nclass A {}\n",
            ),
            (
                "/// {@code\n/// -\ta}\nclass A {}",
                "/// {@code\n/// -\ta}\nclass A {}\n",
            ),
            (
                "/// -\ta|b\n/// -|-\nclass A {}",
                "/// -\ta|b -|-\nclass A {}\n",
            ),
            ("/// -\t[a]: b\nclass A {}", "/// -\t[a]: b\nclass A {}\n"),
            ("/// -\tabcdef\nclass A {}", "/// -\tabcdef\nclass A {}\n"),
            (
                "/// - x\n/// -\tabc\nclass A {}",
                "/// - x\n/// -\tabc\nclass A {}\n",
            ),
            ("/// -\ta\n/// b\nclass A {}", "/// -\ta b\nclass A {}\n"),
            (
                "/// -\tab\n///   cd\nclass A {}",
                "/// -\tab cd\nclass A {}\n",
            ),
            (
                "/// -\tab\n/// \tcd\nclass A {}",
                "/// -\tab cd\nclass A {}\n",
            ),
            (
                "/// -\tab\n///\n///     cd\nclass A {}",
                "/// -\tab\n///\n/// cd\nclass A {}\n",
            ),
            (
                "class A { /// -\tabcd\n int x; }",
                "class A {\n  /// -\tabcd\n  int x;\n}\n",
            ),
            (
                "class A { void f( /// -\ta\n int x) {} }",
                "class A {\n  void f(\n      /// -\ta\n      int x) {}\n}\n",
            ),
            (
                "class A { void f() { /// -\ta\n int x; } }",
                "class A {\n  void f() {\n    /// -\ta\n    int x;\n  }\n}\n",
            ),
            ("class A {}\n/// -\ta", "class A {}\n/// -\ta\n"),
            ("class A {} /// -\ta", "class A {}\n/// -\ta\n"),
            (
                "/// -\ta\n/** b */\nclass A {}",
                "/// -\ta\n/** b */\nclass A {}\n",
            ),
            ("/// -\ta  b\nclass A {}", "/// -\ta b\nclass A {}\n"),
            (
                "/// -\t\tabcd  e\nclass A {}",
                "/// -\t\tabcd  e\nclass A {}\n",
            ),
            (
                "/// -\t\t\tabcde  f\nclass A {}",
                "/// -\t\t\tabcde  f\nclass A {}\n",
            ),
            (
                "/// -\ta b\n///\n/// -\tc d\nclass A {}",
                "/// -\ta b\n///\n/// -\tc d\nclass A {}\n",
            ),
            (
                "/// > -\ta  b\nclass A {}",
                "/// >\n/// > -\ta b\nclass A {}\n",
            ),
            (
                "/// p  q\n/// -\tab  c\nclass A {}",
                "/// p q\n/// -\tab c\nclass A {}\n",
            ),
            (
                "/// ~~~\n/// -\ta  b\n/// ~~~\nclass A {}",
                "/// ~~~\n/// -\ta  b\n/// ~~~\nclass A {}\n",
            ),
            (
                "/// {@code\n/// -\tabc  d}\nclass A {}",
                "/// {@code\n/// -\tabc d}\nclass A {}\n",
            ),
            (
                "/// @param x y\n/// -\tab  c\nclass A {}",
                "/// @param x y\n///   -\tab c\nclass A {}\n",
            ),
            (
                "/// -\tab  c\n///   - d\nclass A {}",
                "/// -\tab c\n/// - d\nclass A {}\n",
            ),
            (
                "/// -\t-\tabc\nclass A {}",
                "/// -\n\n/// -\tabc\nclass A {}\n",
            ),
            (
                "/// *\tab  c\n/// +\tde  f\nclass A {}",
                "/// *\tab c\n/// +\tde f\nclass A {}\n",
            ),
            (
                "/// -\tab|cd\n/// -|-\nclass A {}",
                "/// -\tab|cd -|-\nclass A {}\n",
            ),
        ];
        for (input, expected) in cases {
            let output = crate::pipeline::Profile::Gjf.pipeline()(input)
                .map_err(|rejection| rejection.message);

            assert_eq!(output, Ok(expected.to_owned()), "{input:?}");
        }
    }

    #[test]
    fn when_pipelines_with_a_bullet_whose_output_javac_throws_on_then_returns_its_rejection_at_no_line()
     {
        let cases = [
            (
                "/// -\ta\nclass A {}",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                ";\n/// -\ta\n@X int x;",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                "/** c */ ;\n/// -\ta\nint x;",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                ";\n/// -\ta\nclass A {}",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                "/// *\ta\nclass A {}",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                "/// +\ta\nclass A {}",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                "/// -\t\ta\nclass A {}",
                "Range [8, 4) out of bounds for length 4 (...)",
            ),
            (
                "/// -\t\t\ta\nclass A {}",
                "Range [12, 5) out of bounds for length 5 (...)",
            ),
            (
                "/// -\t  a\nclass A {}",
                "Range [6, 5) out of bounds for length 5 (...)",
            ),
            (
                "/// -\t\n///   a\nclass A {}",
                "Range [5, 4) out of bounds for length 4 (...)",
            ),
            (
                "/// -\ta\n/// -\tb\nclass A {}",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                "/// -\ta\n///   -\tb\nclass A {}",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                "/// -\ta\n/// \t-\tb\nclass A {}",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                "/// -\t-\ta\nclass A {}",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                "/// p\n/// -\ta\nclass A {}",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                "/// @param x\n/// -\ta\nclass A {}",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                "///-\ta\nclass A {}",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                "/// \t-\ta\nclass A {}",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                "class A { /// -\ta\n int x; }",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                "class A { void f() { /// -\ta\n class B {} } }",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                "/// a\n/** b */\n/// -\ta\nclass A {}",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                "/// -\ta\n\n/// -\tb\nclass A {}",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                "/// -\ta\nimport a.B;\nclass A {}",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                "/// -\ta\npackage a;",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                "/// -\ta\nmodule m {}",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                "/// -\ta\r\nclass A {}\r\n",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                "/// -\tab\n///\n/// @serialField x B\nclass A {}",
                r#"Cannot invoke "java.util.List.stream()" because "trees" is null (...)"#,
            ),
            (
                "class A { /// -\tab\n\n /// -\tc\n int x; }",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
        ];
        for (input, message) in cases {
            let rejection = crate::pipeline::Profile::Gjf.pipeline()(input)
                .map_err(|rejection| (rejection.line_column.map(|at| at.line), rejection.message));

            assert_eq!(
                rejection.err(),
                Some((None, message.to_owned())),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_pipelines_with_a_line_separator_in_a_markdown_comment_then_returns_the_oracle_output() {
        let cases = [
            (
                "/// a  b\u{2028}\nclass A {}",
                "/// a b\u{2028}\nclass A {}\n",
            ),
            (
                "/// a  \u{2029}\nclass A {}",
                "/// a \u{2029}\nclass A {}\n",
            ),
            ("/// \u{85}a  b\nclass A {}", "/// \u{85}a b\nclass A {}\n"),
            ("/// \u{2028}\nclass A {}", "/// \u{2028}\nclass A {}\n"),
            (
                "/// a  \u{2028}  b\nclass A {}",
                "/// a \u{2028} b\nclass A {}\n",
            ),
            (
                "/// a  b\u{2028}c  d\nclass A {}",
                "/// a b\u{2028}c d\nclass A {}\n",
            ),
            (
                "/// `a  b\u{2028}`\nclass A {}",
                "/// `a b\u{2028}`\nclass A {}\n",
            ),
            (
                "/// `a  b\u{85}c`\nclass A {}",
                "/// `a b\u{85}c`\nclass A {}\n",
            ),
            (
                "/// `a\u{2029}  b`\nclass A {}",
                "/// `a\u{2029} b`\nclass A {}\n",
            ),
            (
                "/// a `b`\u{2028}`c  d`\nclass A {}",
                "/// a `b`\u{2028}`c d`\nclass A {}\n",
            ),
            (
                "/// ```\u{2028}\n/// a  \u{2028}\n/// ```\nclass A {}",
                "/// ```\u{2028}\n/// a  \u{2028}\n/// ```\nclass A {}\n",
            ),
            (
                "/// ``` j\u{85}\n/// a\n/// ```\nclass A {}",
                "/// ```j\u{85}\n/// a\n/// ```\nclass A {}\n",
            ),
            (
                "/// ```j\u{2029}\n/// \u{2029}a  b\n/// ```\nclass A {}",
                "/// ```j\u{2029}\n/// \u{2029}a  b\n/// ```\nclass A {}\n",
            ),
            (
                "/// ```\n/// a\n/// ```\u{2028}\n/// b  c\nclass A {}",
                "/// ```\n/// a\n/// ```\u{2028}\n/// b  c\n/// ```\nclass A {}\n",
            ),
            (
                "/// a  b\n///\n///     \u{2028}\nclass A {}",
                "/// a  b\n///\n///     \u{2028}\nclass A {}\n",
            ),
            (
                "/// a\n///\n///     b\u{2028}\nclass A {}",
                "/// a\n///\n///     b\u{2028}\nclass A {}\n",
            ),
            (
                "/// # a  b\u{2028}\n/// c\nclass A {}",
                "/// # a b\u{2028}\n///\n/// c\nclass A {}\n",
            ),
            (
                "/// #\u{2028} a  b\nclass A {}",
                "/// #\u{2028} a b\nclass A {}\n",
            ),
            (
                "/// - a  b\u{2028}\n/// - \u{2029}c\nclass A {}",
                "/// - a b\u{2028}\n/// - \u{2029}c\nclass A {}\n",
            ),
            (
                "/// -\u{2028} a  b\n/// - c\nclass A {}",
                "/// -\u{2028} a b\n/// - c\nclass A {}\n",
            ),
            (
                "/// 1. \u{85}  a\nclass A {}",
                "/// 1. \u{85} a\nclass A {}\n",
            ),
            (
                "/// > a  b\u{2028}\n/// > \u{2029}c\nclass A {}",
                "/// > a b\u{2028} \u{2029}c\nclass A {}\n",
            ),
            (
                "/// >\u{2028}  a\nclass A {}",
                "/// > \u{2028} a\nclass A {}\n",
            ),
            (
                "/// <pre\u{85}\n/// - a  b\nclass A {}",
                "/// <pre\u{85} - a b\nclass A {}\n",
            ),
            (
                "/// <pre\u{2028}\n/// - a  b\nclass A {}",
                "/// <pre\u{2028} - a b\nclass A {}\n",
            ),
            (
                "/// <pre\u{2029}\n/// - a  b\nclass A {}",
                "/// <pre\u{2029} - a b\nclass A {}\n",
            ),
            (
                "/// <pre\u{2028}c\n/// - a  b\nclass A {}",
                "/// <pre\u{2028}c\n/// - a b\nclass A {}\n",
            ),
            (
                "/// <div\u{85}\n/// - a  b\nclass A {}",
                "/// <div\u{85} - a b\nclass A {}\n",
            ),
            (
                "/// <div\u{2028}\n/// - a  b\nclass A {}",
                "/// <div\u{2028} - a b\nclass A {}\n",
            ),
            (
                "/// <div\u{2029}\n/// - a  b\nclass A {}",
                "/// <div\u{2029} - a b\nclass A {}\n",
            ),
            (
                "/// <div\u{2028}\u{2028}\n/// - a  b\nclass A {}",
                "/// <div\u{2028}\u{2028}\n/// - a b\nclass A {}\n",
            ),
            (
                "/// <a>\u{85}\n/// - b  c\nclass A {}",
                "/// <a>\u{85} - b c\nclass A {}\n",
            ),
            (
                "/// <a> \u{2028}\n/// - b  c\nclass A {}",
                "/// <a> \u{2028} - b c\nclass A {}\n",
            ),
            (
                "/// <a>\u{2029}\n/// - b  c\nclass A {}",
                "/// <a>\u{2029} - b c\nclass A {}\n",
            ),
            (
                "/// <a>\u{2028} \n/// - b  c\nclass A {}",
                "/// <a>\u{2028} - b c\nclass A {}\n",
            ),
            (
                "/// 10.  a\n///      \t- -\u{85}\nclass A {}",
                "/// 10.  a - -\u{85}\nclass A {}\n",
            ),
            (
                "/// 10.  a\n///      \t- -\u{2028}\nclass A {}",
                "/// 10.  a - -\u{2028}\nclass A {}\n",
            ),
            (
                "/// 10.  a\n///      \t- -\u{2029}\nclass A {}",
                "/// 10.  a - -\u{2029}\nclass A {}\n",
            ),
            (
                "/// <pre>\n/// \u{2028}  a  b\n/// </pre>\nclass A {}",
                "/// <pre>\n/// \u{2028}  a  b\n/// </pre>\nclass A {}\n",
            ),
            (
                "/// <!--\u{2028}a  b\u{2028}-->\n/// c\nclass A {}",
                "/// <!--\u{2028}a  b\u{2028}-->\n///\n/// c\nclass A {}\n",
            ),
            (
                "/// a <br\u{2028}> b\nclass A {}",
                "/// a <br\u{2028}>\n/// b\nclass A {}\n",
            ),
            (
                "/// {@code\u{2028}a  b}\nclass A {}",
                "/// {@code\u{2028}a b}\nclass A {}\n",
            ),
            (
                "/// {@link\u{2028}a  b}\nclass A {}",
                "/// {@link\u{2028}a b}\nclass A {}\n",
            ),
            (
                "/// @param\u{2028}x  a\nclass A {}",
                "/// @param\u{2028}x a\nclass A {}\n",
            ),
            (
                "/// a  b\n/// @return\u{2029}  c\nclass A {}",
                "/// a b\n///\n/// @return\u{2029} c\nclass A {}\n",
            ),
            (
                "/// @param <\u{2028}T>  a\nclass A {}",
                "/// @param <\u{2028}T> a\nclass A {}\n",
            ),
            (
                "/// [a\u{2028}  b](c\u{2028})\nclass A {}",
                "/// [a\u{2028} b](c\u{2028})\nclass A {}\n",
            ),
            (
                "/// [a]: b\u{2028}\n/// c  d\nclass A {}",
                "/// [a]: b\u{2028}\n/// c  d\nclass A {}\n",
            ),
            (
                "/// [a]: \u{2028} \"b\"\nclass A {}",
                "/// [a]: \u{2028} \"b\"\nclass A {}\n",
            ),
            (
                "/// a|b\u{2028}\n/// -|-\n/// c|\u{2029}d\nclass A {}",
                "/// a|b\u{2028}\n/// -|-\n/// c|\u{2029}d\nclass A {}\n",
            ),
            (
                "/// a|b\n/// -|-\u{2028}\n/// c|d\nclass A {}",
                "/// a|b -|-\u{2028} c|d\nclass A {}\n",
            ),
            (
                "/// \\\u{2028}a  b\nclass A {}",
                "/// \\\u{2028}a b\nclass A {}\n",
            ),
            (
                "/// a  b\\\u{2028}\n/// c\nclass A {}",
                "/// a b\\\u{2028} c\nclass A {}\n",
            ),
            (
                "/// a\\u2028  b\nclass A {}",
                "/// a\\u2028 b\nclass A {}\n",
            ),
            (
                "/// a&#x2028;  b\nclass A {}",
                "/// a&#x2028; b\nclass A {}\n",
            ),
            (
                "/// `&#x2028;a  b`\nclass A {}",
                "/// `&#x2028;a b`\nclass A {}\n",
            ),
            (
                "/// `\\u2028a  b`\nclass A {}",
                "/// `\\u2028a b`\nclass A {}\n",
            ),
            (
                "/// ```a&#x2028;b\n/// c\n/// ```\nclass A {}",
                "/// ```a\u{2028}b\n/// c\n/// ```\nclass A {}\n",
            ),
            (
                "/// x-\u{2028}\n/// y  z\nclass A {}",
                "/// x-\u{2028} y z\nclass A {}\n",
            ),
            (
                "/// {@code `\u{2028}  a\nclass A {}",
                "/// {@code `\u{2028}  a\nclass A {}\n",
            ),
            (
                "/// <pre>\n/// @param a `\u{2028}`\nclass A {}",
                "/// <pre>\n/// @param a `\u{2028}`\nclass A {}\n",
            ),
            (
                "class A {\n/// a  b\u{2028}\nint x;\n}",
                "class A {\n  /// a b\u{2028}\n  int x;\n}\n",
            ),
            (
                "class A { void f() {\n/// a  b\u{2028}\nint x; } }",
                "class A {\n  void f() {\n    /// a  b\n    int x;\n  }\n}\n",
            ),
            (
                "class A { void f() {\n/// `\u{2028}  a`\nint x; } }",
                "class A {\n  void f() {\n    /// `\u{2028}  a`\n    int x;\n  }\n}\n",
            ),
            (
                "class A { void f() {\n/// `\u{2028}  a`\ng(); } }",
                "class A {\n  void f() {\n    /// `\u{2028}  a`\n    g();\n  }\n}\n",
            ),
            ("/// a  b\u{2028}", "// / a  b\n"),
            (
                "class A {}\n/// `a  \u{2028}`",
                "class A {}\n/// `a  \u{2028}`\n",
            ),
            (
                "/// a  b\u{2028}\r\nclass A {}\r\n",
                "/// a b\u{2028}\nclass A {}\n",
            ),
            (
                "/// ``a `\u{2028}b``\nclass A {}",
                "/// ``a `\u{2028}b``\nclass A {}\n",
            ),
            (
                "/// <pre>`\u{2028}a`</pre>\nclass A {}",
                "/// <pre>`\u{2028}a`</pre>\nclass A {}\n",
            ),
            ("/// `\u{2028}a`", "// / `\u{2028}a`\n"),
            (
                "class A {}\n/// `\u{2028}a`",
                "class A {}\n/// `\u{2028}a`\n",
            ),
        ];
        for (input, expected) in cases {
            let output = crate::pipeline::Profile::Gjf.pipeline()(input)
                .map_err(|rejection| rejection.message);

            assert_eq!(output, Ok(expected.to_owned()), "{input:?}");
        }
    }

    #[test]
    fn when_pipelines_with_a_line_separator_at_a_word_of_a_code_span_then_returns_its_rejection_at_no_line()
     {
        let cases = [
            "/// `\u{2028}`\nimport a.B;\nclass A {}",
            "/// `\u{85}a`\nclass A {}",
            "/// `\u{2028}a`\nclass A {}",
            "/// `\u{2029}a`\nclass A {}",
            "/// `a \u{85}b`\nclass A {}",
            "/// `a \u{2028}b`\nclass A {}",
            "/// `a \u{2029}b`\nclass A {}",
            "/// `a \u{2028}`\nclass A {}",
            "/// `a\n/// \u{2028}b`\nclass A {}",
            "/// - `\u{2028}a`\nclass A {}",
            "/// # `\u{2028}a`\nclass A {}",
            "/// > `\u{2028}a`\nclass A {}",
            "/// [`\u{2028}a`](b)\nclass A {}",
            "/// {@code `\u{2028}a`}\nclass A {}",
            "/// `a \u{2028}`\n/// <pre>\nclass A {}",
            "/// ```a &#96;a &#x2028;b&#96;\n/// c\n/// ```\nclass A {}",
            "class A {\n/// `\u{2028}a`\nint x;\n}",
            "/// `\u{2028}a`\r\nclass A {}\r\n",
            "/// `\u{2028}a`\npackage a;",
            "/// `\u{2028}a`\n\n/// 10.  a\n///      \t- 1.x\nclass A {}",
        ];
        for input in cases {
            let rejection = crate::pipeline::Profile::Gjf.pipeline()(input)
                .map_err(|rejection| (rejection.line_column.map(|at| at.line), rejection.message));

            let message = "com.google.common.base.VerifyException (...)";
            assert_eq!(
                rejection.err(),
                Some((None, message.to_owned())),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_format_with_markdown_javadoc_then_returns_the_oracle_output() {
        let cases = [
            (
                "class A {\n  /// Values:\n  /// <ul>\n  /// <li>the first value, described at a length that goes past the column limit of the line\n  /// <li>the second\n  /// </ul>\n  /// After the list.\n  void f() {}\n}\n",
                "class A {\n  /// Values: <ul>\n  ///   <li>the first value, described at a length that goes past the column limit of the line\n  ///   <li>the second </ul> After the list.\n  void f() {}\n}\n",
            ),
            (
                "class A {\n  /// a|b\n  /// :-:\n  /// rest   text with enough words after it that the formatter has to wrap this line onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// a|b :-: rest text with enough words after it that the formatter has to wrap this line onto the\n  /// next one\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// | a | b |\n  /// |---||---|\n  /// rest   text with enough words after it that the formatter has to wrap this line onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// | a | b | |---||---| rest text with enough words after it that the formatter has to wrap this\n  /// line onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// | a | b |\n  /// |--- ---|\n  /// rest   text with enough words after it that the formatter has to wrap this line onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// | a | b | |--- ---| rest text with enough words after it that the formatter has to wrap this\n  /// line onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// | a |\n  /// |:|\n  /// rest   text with enough words after it that the formatter has to wrap this line onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// | a | |:| rest text with enough words after it that the formatter has to wrap this line onto\n  /// the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// a | b\n  /// -- --\n  /// rest   text with enough words after it that the formatter has to wrap this line onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// a | b\n  /// -- --\n  /// rest   text with enough words after it that the formatter has to wrap this line onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// Text.\n  ///\n  /// > | a | b |\n  /// > |---|---|\n  void f() {}\n}\n",
                "class A {\n  /// Text.\n  ///\n  /// > | a | b |\n  /// > |---|---|\n  void f() {}\n}\n",
            ),
            (
                "class A {\n  /// Intro   text\n  /// more   text\n  /// | a | b |\n  /// |---|---|\n  /// | 1 | 2 |\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// Intro text more text\n  ///\n  /// | a | b |\n  /// |---|---|\n  /// | 1 | 2 |\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// | a | b | c |\n  /// |:---|---:|:-:|\n  /// | 1 | 2 | 3 |\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// | a | b | c |\n  /// |:---|---:|:-:|\n  /// | 1 | 2 | 3 |\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// | a | b |\n  /// |---|---|\n  /// | 1 | 2 |\n  /// after\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// | a | b |\n  /// |---|---|\n  /// | 1 | 2 |\n  /// after\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// a \\| b | c\n  /// ---|---\n  /// x | y\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// a \\| b | c\n  /// ---|---\n  /// x | y\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// - item\n  ///\n  ///   | a | b |\n  ///   |---|---|\n  ///   | 1 | 2 |\n  /// - next\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// - item\n  ///\n  ///   | a | b |\n  ///   |---|---|\n  ///   | 1 | 2 |\n  ///\n  /// - next\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// > | a | b |\n  /// > |---|---|\n  /// > | 1 | 2 |\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// >\n  /// >\n  /// > | a | b |\n  /// > |---|---|\n  /// > | 1 | 2 |\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// | a |\n  ///     |---|\n  /// | 1 |\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// | a |\n  ///     |---|\n  /// | 1 |\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// | a |\n  /// | -x- |\n  /// rest   text with enough words after it that the formatter has to wrap this line onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// | a | | -x- | rest text with enough words after it that the formatter has to wrap this line\n  /// onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// | a | b |\n  /// |---|---|\n  /// lazy   row\n  /// more\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// | a | b |\n  /// |---|---|\n  /// lazy   row\n  /// more\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// | a | b |\n  /// |---|---|\n  /// | xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx | y |\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// | a | b |\n  /// |---|---|\n  /// | xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx | y |\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// a\n  /// |---|\n  /// rest   text with enough words after it that the formatter has to wrap this line onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// a |---| rest text with enough words after it that the formatter has to wrap this line onto the\n  /// next one\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// a | b\n  /// --- | ---\n  /// 1 | 2\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// a | b\n  /// --- | ---\n  /// 1 | 2\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// | a |\n  /// |---|\n  /// |\n  /// after   text with enough words after it that the formatter has to wrap this line onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// | a |\n  /// |---|\n  ///\n  /// | after text with enough words after it that the formatter has to wrap this line onto the next\n  /// one\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// | a |\n  /// |---|\n  /// | 1 |\n  ///\n  /// paragraph   after with enough words after it that the formatter has to wrap this line onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// | a |\n  /// |---|\n  /// | 1 |\n  ///\n  /// paragraph after with enough words after it that the formatter has to wrap this line onto the\n  /// next one\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// | a | b | c |\n  /// |---|---|\n  /// rest   text with enough words after it that the formatter has to wrap this line onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// | a | b | c | |---|---| rest text with enough words after it that the formatter has to wrap\n  /// this line onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// a | b | \n  /// ---|---|---\n  /// 1 | 2 | 3\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// a | b |\n  /// ---|---|---\n  /// 1 | 2 | 3\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// ```\n  /// x\n  ///\n  void f() {}\n}\n",
                "class A {\n  /// ```\n  /// x\n  /// ```\n  void f() {}\n}\n",
            ),
            (
                "class A {\n  /// - a\n  ///\n  ///   ```\n  ///   x\n  ///\n  ///\n  void f() {}\n}\n",
                "class A {\n  /// - a\n  ///\n  ///   ```\n  ///   x\n  ///\n  ///   ```\n  void f() {}\n}\n",
            ),
            (
                "class A {\n  /// Text.\n  ///\n  /// > ```\n  /// > quoted\n  /// > ```\n  void f() {}\n}\n",
                "class A {\n  /// Text.\n  ///\n  /// > ```\n  /// > quoted\n  /// > ```\n  void f() {}\n}\n",
            ),
            (
                "class A {\n  /// > ```\n  /// > quoted\n  /// > ```\n  void f() {}\n}\n",
                "class A {\n  /// >\n  /// >\n  /// > ```\n  /// > quoted\n  /// > ```\n  void f() {}\n}\n",
            ),
            (
                "class A {\n  /// Text with enough words after it that the formatter has to wrap this line onto the next one\n  /// ```\n  /// code\n  /// ```\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// Text with enough words after it that the formatter has to wrap this line onto the next one\n  ///\n  /// ```\n  /// code\n  /// ```\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// ```\n  /// a\n  ///\n  /// b\n  /// ```\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// ```\n  /// a\n  ///\n  /// b\n  /// ```\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// - item\n  ///\n  ///   ```\n  ///   code\n  ///   ```\n  /// - next\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// - item\n  ///\n  ///   ```\n  ///   code\n  ///   ```\n  ///\n  /// - next\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// > ```\n  /// > quoted   code\n  /// > ```\n  /// > after with enough words after it that the formatter has to wrap this line onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// >\n  /// >\n  /// > ```\n  /// > quoted   code\n  /// > ```\n  /// >\n  /// > after with enough words after it that the formatter has to wrap this line onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  ///   ```\n  ///   a\n  ///     b\n  ///  c\n  ///   ```\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// ```\n  /// a\n  ///   b\n  /// c\n  /// ```\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// ```  info\\_with\\*escapes  \n  /// x\n  /// ```\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// ```info_with*escapes\n  /// x\n  /// ```\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// ```\n  /// x\n  /// `````\n  /// after with enough words after it that the formatter has to wrap this line onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// ```\n  /// x\n  /// `````\n  ///\n  /// after with enough words after it that the formatter has to wrap this line onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// ~~~\n  /// ```\n  /// ~~~\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// ~~~\n  /// ```\n  /// ~~~\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// ```\n  /// x\n  /// ``\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// ```\n  /// x\n  /// ``\n  /// ```\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// ``` a`b\n  /// not a fence with enough words after it that the formatter has to wrap this line onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// ``` a`b not a fence with enough words after it that the formatter has to wrap this line onto\n  /// the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// ~~~~ java  \n  /// int x;\n  /// ~~~~\n  /// after with enough words after it that the formatter has to wrap this line onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// ~~~~java\n  /// int x;\n  /// ~~~~\n  ///\n  /// after with enough words after it that the formatter has to wrap this line onto the next one\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// Before with enough words after it that the formatter has to wrap this line onto the next one\n  /// ```\n  /// code   kept\n  ///   indented\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// Before with enough words after it that the formatter has to wrap this line onto the next one\n  ///\n  /// ```\n  /// code   kept\n  ///   indented\n  /// ```\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// ```\n  /// xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\n  /// ```\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// ```\n  /// xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\n  /// ```\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// > quoted\n  ///\n  /// paragraph after with enough words after it that the formatter has to wrap this quote onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// > quoted\n  ///\n  /// paragraph after with enough words after it that the formatter has to wrap this quote onto the\n  /// next line\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// > first paragraph with enough words after it that the formatter has to wrap this quote onto the next line\n  /// >\n  /// > second paragraph\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// > first paragraph with enough words after it that the formatter has to wrap this quote onto\n  /// > the next line\n  /// >\n  /// > second paragraph\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// > a `code\n  /// > span` across with enough words after it that the formatter has to wrap this quote onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// > a `code span` across with enough words after it that the formatter has to wrap this quote\n  /// > onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// > > > deep with enough words after it that the formatter has to wrap this quote onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// >\n  /// > > > deep with enough words after it that the formatter has to wrap this quote onto the next\n  /// > > > line\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// > quoted\n  ///\n  /// @param x the value with enough words after it that the formatter has to wrap this quote onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// > quoted\n  ///\n  /// @param x the value with enough words after it that the formatter has to wrap this quote onto\n  ///   the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// > # heading\n  /// > text with enough words after it that the formatter has to wrap this quote onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// >\n  /// >\n  /// > # heading\n  /// >\n  /// > text with enough words after it that the formatter has to wrap this quote onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  ///   > indented quote with enough words after it that the formatter has to wrap this quote onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// > indented quote with enough words after it that the formatter has to wrap this quote onto the\n  /// > next line\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// >     code in quote\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// >     code in quote\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// > quoted text with enough words after it that the formatter has to wrap this quote onto the next line\n  /// lazy continuation\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// > quoted text with enough words after it that the formatter has to wrap this quote onto the\n  /// > next line lazy continuation\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// > [a](b\n  /// > ) `c` d\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// > [a](b ) `c` d\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// - item\n  ///\n  ///   > quoted with enough words after it that the formatter has to wrap this quote onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// - item\n  ///\n  ///   > quoted with enough words after it that the formatter has to wrap this quote onto the next\n  ///   > line\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// > outer with enough words after it that the formatter has to wrap this quote onto the next line\n  /// > > inner with enough words after it that the formatter has to wrap this quote onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// > outer with enough words after it that the formatter has to wrap this quote onto the next\n  /// > line\n  /// > > inner with enough words after it that the formatter has to wrap this quote onto the next\n  /// > > line\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// >tight quote with enough words after it that the formatter has to wrap this quote onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// > tight quote with enough words after it that the formatter has to wrap this quote onto the\n  /// > next line\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// > a\n  /// >\n  /// >\n  /// > b\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// > a\n  /// >\n  /// > b\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// > - one with enough words after it that the formatter has to wrap this quote onto the next line\n  /// > - two\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// >\n  /// > - one with enough words after it that the formatter has to wrap this quote onto the next\n  /// >   line\n  /// > - two\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// >\tquote after tab with enough words after it that the formatter has to wrap this quote onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// >  quote after tab with enough words after it that the formatter has to wrap this quote onto\n  /// > the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// - a   item\n  ///  \tcontinued   text\n  void f() {}\n}\n",
                "class A {\n  /// - a item continued text\n  void f() {}\n}\n",
            ),
            (
                "class A {\n  /// - a   item\n  ///     continued   text\n  void f() {}\n}\n",
                "class A {\n  /// - a item continued text\n  void f() {}\n}\n",
            ),
            (
                "class A {\n  /// - a   item\n  ///\tcontinued   text\n  void f() {}\n}\n",
                "class A {\n  /// - a item continued text\n  void f() {}\n}\n",
            ),
            (
                "class A {\n  /// Intro.\n  ///\n  /// - one with enough words after it that the formatter has to wrap this item onto the next line\n  ///\n  /// - two\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// Intro.\n  ///\n  /// - one with enough words after it that the formatter has to wrap this item onto the next line\n  ///\n  /// - two\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// - outer with enough words after it that the formatter has to wrap this item onto the next line\n  ///   - inner with enough words after it that the formatter has to wrap this item onto the next line\n  ///   - second inner\n  /// - outer two\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// - outer with enough words after it that the formatter has to wrap this item onto the next line\n  ///   - inner with enough words after it that the formatter has to wrap this item onto the next\n  ///     line\n  ///   - second inner\n  /// - outer two\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// Text before\n  /// 3. not a list\n  /// 4. still text\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// Text before 3. not a list 4. still text\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// Text before\n  /// 1. a list with enough words after it that the formatter has to wrap this item onto the next line\n  /// 2. second\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// Text before\n  /// 1. a list with enough words after it that the formatter has to wrap this item onto the next\n  ///    line\n  /// 2. second\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// - first paragraph with enough words after it that the formatter has to wrap this item onto the next line\n  ///\n  ///   second paragraph in the item with enough words after it that the formatter has to wrap this item onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// - first paragraph with enough words after it that the formatter has to wrap this item onto the\n  ///   next line\n  ///\n  ///   second paragraph in the item with enough words after it that the formatter has to wrap this\n  ///   item onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// - item text with enough words after it that the formatter has to wrap this item onto the next line\n  /// lazy continuation line\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// - item text with enough words after it that the formatter has to wrap this item onto the next\n  ///   line lazy continuation line\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// - a\n  /// + b\n  /// * c\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// - a\n  /// + b\n  /// * c\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// 1. a\n  /// 1) b\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// 1. a\n  /// 1) b\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// -     indented code in an item\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// -     indented code in an item\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// - item with `code span` inside with enough words after it that the formatter has to wrap this item onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// - item with `code span` inside with enough words after it that the formatter has to wrap this\n  ///   item onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// - item\n  ///\n  /// paragraph after the list with enough words after it that the formatter has to wrap this item onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// - item\n  ///\n  /// paragraph after the list with enough words after it that the formatter has to wrap this item\n  /// onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// - a\n  ///\n  ///  b\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// - a\n  ///\n  /// b\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// - a list item\n  ///\n  /// @param x the parameter with enough words after it that the formatter has to wrap this item onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// - a list item\n  ///\n  /// @param x the parameter with enough words after it that the formatter has to wrap this item\n  ///   onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// 10. ten with enough words after it that the formatter has to wrap this item onto the next line\n  /// 11. eleven\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// 10. ten with enough words after it that the formatter has to wrap this item onto the next line\n  /// 11. eleven\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// - ***\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// - ***\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// * * *\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// * * *\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// -   spaced marker with enough words after it that the formatter has to wrap this item onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// -  spaced marker with enough words after it that the formatter has to wrap this item onto the\n  ///   next line\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// * star item with enough words after it that the formatter has to wrap this item onto the next line\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// * star item with enough words after it that the formatter has to wrap this item onto the next\n  ///   line\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// See [a](b`c) d`e\n  /// @param x` text\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// See [a](b`c) d`e @param x` text\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// See [![a](b)](c`d) e`f\n  /// @param x` g\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// See [![a](b)](c`d) e`f @param x` g\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// See ![[a](b)](c`d) e`f\n  /// @param x` g\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// See ![[a](b)](c`d) e`f @param x` g\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// See [a](b(((((((((((((((((((((((((((((((())))))))))))))))))))))))))))))))`c) d`e\n  /// @param x` f\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// See [a](b(((((((((((((((((((((((((((((((())))))))))))))))))))))))))))))))`c) d`e @param x` f\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// See [a](b((((((((((((((((((((((((((((((((()))))))))))))))))))))))))))))))))`c) d`e\n  /// @param x` f\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// See [a](b((((((((((((((((((((((((((((((((()))))))))))))))))))))))))))))))))`c) d`e\n  ///\n  /// @param x` f\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// See [[a](b) c](d`e) f`g\n  /// @param x` h\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// See [[a](b) c](d`e) f`g\n  ///\n  /// @param x` h\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// See [a](b (t`u(v) w`x)\n  /// @param x` z\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// See [a](b (t`u(v) w`x)\n  ///\n  /// @param x` z\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// See [a](b \"t`u\") v`w\n  /// @param x` y\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// See [a](b \"t`u\") v`w @param x` y\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// See [a](b`c d`e\n  /// @param x` f\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// See [a](b`c d`e\n  ///\n  /// @param x` f\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  /// See [a](b \"t`c\n  /// @param x`\") text\n  int f(int x) {\n    return x;\n  }\n}\n",
                "class A {\n  /// See [a](b \"t`c\n  ///\n  /// @param x`\") text\n  int f(int x) {\n    return x;\n  }\n}\n",
            ),
            (
                "class A {\n  ///   Ends   with `code`\n  void f() {}\n}\n",
                "class A {\n  /// Ends with `code`\n  void f() {}\n}\n",
            ),
            (
                "class A {\n  /// Use `a` and ``b`c`` here, and `unclosed text that runs on filler words to push the text well past the column limit of one hundred characters here\n  void f() {}\n}\n",
                "class A {\n  /// Use `a` and ``b`c`` here, and `unclosed text that runs on filler words to push the text well\n  /// past the column limit of one hundred characters here\n  void f() {}\n}\n",
            ),
            (
                "class A {\n  /// Escaped \\`not code\\` and `real code span here` with more filler words to push the text well past the column limit of one hundred characters here\n  void f() {}\n}\n",
                "class A {\n  /// Escaped \\`not code\\` and `real code span here` with more filler words to push the text well\n  /// past the column limit of one hundred characters here\n  void f() {}\n}\n",
            ),
            (
                "class A {\n  /// Doubled `` `x` `` ticks filler words to push the text well past the column limit of one hundred characters here\n  void f() {}\n}\n",
                "class A {\n  /// Doubled `` `x` `` ticks filler words to push the text well past the column limit of one\n  /// hundred characters here\n  void f() {}\n}\n",
            ),
            (
                "class A {\n  /// Starts a span `across\n  /// lines with` more words filler words to push the text well past the column limit of one hundred characters here\n  void f() {}\n}\n",
                "class A {\n  /// Starts a span `across lines with` more words filler words to push the text well past the\n  /// column limit of one hundred characters here\n  void f() {}\n}\n",
            ),
            (
                "class A {\n  /// A tag `{@code x}` in a span and {@code y} outside filler words to push the text well past the column limit of one hundred characters here\n  void f() {}\n}\n",
                "class A {\n  /// A tag `{@code x}` in a span and {@code y} outside filler words to push the text well past the\n  /// column limit of one hundred characters here\n  void f() {}\n}\n",
            ),
            (
                "class A {\n  /// Text `a\n  /// @param b` still code filler words to push the text well past the column limit of one hundred characters here\n  void f() {}\n}\n",
                "class A {\n  /// Text `a @param b` still code filler words to push the text well past the column limit of one\n  /// hundred characters here\n  void f() {}\n}\n",
            ),
            (
                "class A {\n  /// [`List`](https://example.com/list) is a link filler words to push the text well past the column limit of one hundred characters here\n  void f() {}\n}\n",
                "class A {\n  /// [`List`](https://example.com/list) is a link filler words to push the text well past the\n  /// column limit of one hundred characters here\n  void f() {}\n}\n",
            ),
            (
                "class A {\n  /// foo`bar`baz glued together and then the rest of the sentence goes on filler words to push the text well past the column limit of one hundred characters here\n  void f() {}\n}\n",
                "class A {\n  /// foo`bar`baz glued together and then the rest of the sentence goes on filler words to push the\n  /// text well past the column limit of one hundred characters here\n  void f() {}\n}\n",
            ),
            (
                "class A {\n  /// First line\\\n  /// second line with \\* an escaped star and a long tail that makes this line wrap past the column limit.\n  void f() {}\n}\n",
                "class A {\n  /// First line\\\n  /// second line with \\* an escaped star and a long tail that makes this line wrap past the column\n  /// limit.\n  void f() {}\n}\n",
            ),
            (
                "class A {\n  /// Does it.\n  ///\n  /// @param a the first value, described at a length that goes past the column limit of the line here\n  ///\n  ///   still the first value\n  /// @return nothing\n  int f(int a) {\n    return 0;\n  }\n}\n",
                "class A {\n  /// Does it.\n  ///\n  /// @param a the first value, described at a length that goes past the column limit of the line\n  ///   here\n  ///\n  ///   still the first value\n  /// @return nothing\n  int f(int a) {\n    return 0;\n  }\n}\n",
            ),
            (
                "class A {\n  ///  Text {@code open\n  ///    more\n  void f() {}\n}\n",
                "class A {\n  ///  Text {@code open\n  ///    more\n  void f() {}\n}\n",
            ),
            (
                "class A {\n  /// Ends with a backslash \\\n  void f() {}\n\n  /// Short.\n  void g() {}\n}\n",
                "class A {\n  /// Ends with a backslash \\\n  void f() {}\n\n  /// Short.\n  void g() {}\n}\n",
            ),
        ];
        for (input, expected) in cases {
            let parsed = Parsed::try_from(input.to_owned()).ok();

            let formatted = parsed.map(|parsed| {
                format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).map(|formatted| {
                    match formatted {
                        Stepped::Parsed(parse) => parse.text.clone(),
                        Stepped::Unparsed(text) => text,
                    }
                })
            });

            assert_eq!(formatted, Some(Ok(expected.to_owned())), "{input}");
        }
    }

    #[test]
    fn when_format_with_a_comment_before_the_semicolon_of_each_rule_body_then_returns_it_at_its_level()
     {
        let cases = [
            (
                "class A { void f() { switch (a) { default -> g()\n// c\n; } } }",
                "class A {\n  void f() {\n    switch (a) {\n      default ->\n          g()\n          // c\n          ;\n    }\n  }\n}\n",
            ),
            (
                "class A { void f() { switch (a) { default -> throw g()\n// c\n; } } }",
                "class A {\n  void f() {\n    switch (a) {\n      default ->\n          throw g()\n          // c\n          ;\n    }\n  }\n}\n",
            ),
            (
                "class A { int x = switch (a) { default -> g()\n// c\n; }; }",
                "class A {\n  int x =\n      switch (a) {\n        default -> g()\n        // c\n        ;\n      };\n}\n",
            ),
        ];
        for (input, expected) in cases {
            let parsed = Parsed::try_from(input.to_owned()).ok();

            let formatted = parsed.map(|parsed| {
                format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).map(|formatted| {
                    match formatted {
                        Stepped::Parsed(parse) => parse.text.clone(),
                        Stepped::Unparsed(text) => text,
                    }
                })
            });

            assert_eq!(formatted, Some(Ok(expected.to_owned())), "{input}");
        }
    }

    #[test]
    fn when_format_with_the_type_of_a_resource_or_a_variable_then_returns_it_at_its_level() {
        let cases = [
            (
                "class A { void f() { try (B // e\nc = dddddddddddddddddddddddddddddddddddddddd(ggggggggggggggggggggggggggggggggggggggggggggg)) { } } }",
                "class A {\n  void f() {\n    try (B // e\n        c =\n        dddddddddddddddddddddddddddddddddddddddd(ggggggggggggggggggggggggggggggggggggggggggggg)) {}\n  }\n}\n",
            ),
            (
                "class A { void f() { try (B[] // e\nc = dddddddddddddddddddddddddddddddddddddddd(ggggggggggggggggggggggggggggggggggggggggggggg)) { } } }",
                "class A {\n  void f() {\n    try (B[] // e\n        c =\n        dddddddddddddddddddddddddddddddddddddddd(ggggggggggggggggggggggggggggggggggggggggggggg)) {}\n  }\n}\n",
            ),
            (
                "class A { void f() { try (B // e\nc[] = dddddddddddddddddddddddddddddddddddddddd(ggggggggggggggggggggggggggggggggggggggggggggg)) { } } }",
                "class A {\n  void f() {\n    try (B // e\n        c[] =\n        dddddddddddddddddddddddddddddddddddddddd(ggggggggggggggggggggggggggggggggggggggggggggg)) {}\n  }\n}\n",
            ),
            (
                "class A { void f() { B // e\nc = dddddddddddddddddddddddddddddddddddddddd(ggggggggggggggggggggggggggggggggggggggggggggg); } }",
                "class A {\n  void f() {\n    B // e\n        c = dddddddddddddddddddddddddddddddddddddddd(ggggggggggggggggggggggggggggggggggggggggggggg);\n  }\n}\n",
            ),
            (
                "class A { void f() { for (B // e\nc : dddddddddddddddddddddddddddddddddddddddd(ggggggggggggggggggggggggggggggggggggggggggggg)) { } } }",
                "class A {\n  void f() {\n    for (B // e\n        c :\n            dddddddddddddddddddddddddddddddddddddddd(\n                ggggggggggggggggggggggggggggggggggggggggggggg)) {}\n  }\n}\n",
            ),
            (
                "class A { void f() { try (BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>[] c = d) { } } }",
                "class A {\n  void f() {\n    try (BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<\n                CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>\n            []\n        c = d) {}\n  }\n}\n",
            ),
            (
                "class A { void f() { try (BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC> c[] = d) { } } }",
                "class A {\n  void f() {\n    try (BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<\n                CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>\n        c[] = d) {}\n  }\n}\n",
            ),
            (
                "class A { void f() { BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>[] c = d; } }",
                "class A {\n  void f() {\n    BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>[]\n        c = d;\n  }\n}\n",
            ),
        ];
        for (input, expected) in cases {
            let parsed = Parsed::try_from(input.to_owned()).ok();

            let formatted = parsed.map(|parsed| {
                format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).map(|formatted| {
                    match formatted {
                        Stepped::Parsed(parse) => parse.text.clone(),
                        Stepped::Unparsed(text) => text,
                    }
                })
            });

            assert_eq!(formatted, Some(Ok(expected.to_owned())), "{input}");
        }
    }

    #[test]
    fn when_format_with_the_type_of_a_pattern_or_an_alternative_then_returns_it_as_a_whole() {
        let cases = [
            (
                "class A { boolean b = a instanceof BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>[] c; }",
                "class A {\n  boolean b =\n      a\n          instanceof\n          BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<\n                      CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>\n                  []\n              c;\n}\n",
            ),
            (
                "class A { boolean b = a instanceof B // d\n[] c; }",
                "class A {\n  boolean b =\n      a\n          instanceof\n          B // d\n                  []\n              c;\n}\n",
            ),
            (
                "class A { boolean b = a instanceof BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC> c; }",
                "class A {\n  boolean b =\n      a\n          instanceof\n          BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<\n                  CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>\n              c;\n}\n",
            ),
            (
                "class A { boolean b = a instanceof B[]<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>[] c; }",
                "class A {\n  boolean b =\n      a\n          instanceof\n          B[]<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>[] c;\n}\n",
            ),
            (
                "class A { boolean b = a instanceof B[].BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC> // d\n[] c; }",
                "class A {\n  boolean b =\n      a\n          instanceof\n          B[].BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<\n                      CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC> // d\n                  []\n              c;\n}\n",
            ),
            (
                "class A { void f() { switch (a) { case final BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>[][] c -> b(); } } }",
                "class A {\n  void f() {\n    switch (a) {\n      case final BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<\n                      CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>\n                  [][]\n              c ->\n          b();\n    }\n  }\n}\n",
            ),
            (
                "class A { void f() { switch (a) { case @X BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC> @Y [] _ -> b(); } } }",
                "class A {\n  void f() {\n    switch (a) {\n      case @X\n              BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<\n                          CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>\n                      @Y []\n                  _ ->\n          b();\n    }\n  }\n}\n",
            ),
            (
                "class A { void f() { switch (a) { case R(final BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>[] c) -> b(); } } }",
                "class A {\n  void f() {\n    switch (a) {\n      case R(\n              final BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<\n                          CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>\n                      []\n                  c) ->\n          b();\n    }\n  }\n}\n",
            ),
            (
                "class A { void f() { try { } catch (Q | B // d\n[] c) { } } }",
                "class A {\n  void f() {\n    try {\n    } catch (Q\n        | B // d\n                []\n            c) {\n    }\n  }\n}\n",
            ),
            (
                "class A { void f() { try { } catch (Q | BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC> c) { } } }",
                "class A {\n  void f() {\n    try {\n    } catch (Q\n        | BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<\n                CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>\n            c) {\n    }\n  }\n}\n",
            ),
            (
                "class A { void f() { try { } catch (Q | void c) { } } }",
                "class A {\n  void f() {\n    try {\n    } catch (Q | void c) {\n    }\n  }\n}\n",
            ),
            (
                "class A { void f() { try { } catch (Q | @X var.B c) { } } }",
                "class A {\n  void f() {\n    try {\n    } catch (Q | @X var.B c) {\n    }\n  }\n}\n",
            ),
        ];
        for (input, expected) in cases {
            let parsed = Parsed::try_from(input.to_owned()).ok();

            let formatted = parsed.map(|parsed| {
                format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).map(|formatted| {
                    match formatted {
                        Stepped::Parsed(parse) => parse.text.clone(),
                        Stepped::Unparsed(text) => text,
                    }
                })
            });

            assert_eq!(formatted, Some(Ok(expected.to_owned())), "{input}");
        }
    }

    #[test]
    fn when_format_with_the_type_of_a_parameter_then_returns_a_level_around_its_dimensions() {
        let cases = [
            (
                "class A { void f() { try { } catch (B // d\n[] c) { } } }",
                "class A {\n  void f() {\n    try {\n    } catch (\n        B // d\n            []\n            c) {\n    }\n  }\n}\n",
            ),
            (
                "class A { Object b = (B // d\n[] c) -> d; }",
                "class A {\n  Object b =\n      (B // d\n              []\n              c) -> d;\n}\n",
            ),
            (
                "class A { Object b = (B[].C // d\n[] c) -> d; }",
                "class A {\n  Object b =\n      (B[].C // d\n              []\n              c) -> d;\n}\n",
            ),
            (
                "class A { Object b = (B // d\n... c) -> d; }",
                "class A {\n  Object b =\n      (B // d\n              ...\n              c) -> d;\n}\n",
            ),
        ];
        for (input, expected) in cases {
            let parsed = Parsed::try_from(input.to_owned()).ok();

            let formatted = parsed.map(|parsed| {
                format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).map(|formatted| {
                    match formatted {
                        Stepped::Parsed(parse) => parse.text.clone(),
                        Stepped::Unparsed(text) => text,
                    }
                })
            });

            assert_eq!(formatted, Some(Ok(expected.to_owned())), "{input}");
        }
    }

    #[test]
    fn when_format_with_the_type_of_several_declarators_then_returns_it_at_its_level() {
        let cases = [
            (
                "class A { BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>[] // e\nc, d; }",
                "class A {\n  BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>\n      [] // e\n      c,\n      d;\n}\n",
            ),
            (
                "class A { void f() { BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>[] // e\nc, d = e; } }",
                "class A {\n  void f() {\n    BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>\n        [] // e\n        c,\n        d = e;\n  }\n}\n",
            ),
            (
                "class A { void f() { for (BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>[] c = d, e; ; ) { } } }",
                "class A {\n  void f() {\n    for (BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<\n                CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>\n            []\n            c = d,\n            e;\n        ; ) {}\n  }\n}\n",
            ),
            (
                "class A { BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC> @X [] c, d; }",
                "class A {\n  BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC> @X\n      []\n      c,\n      d;\n}\n",
            ),
            (
                "class A { void f() { BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>[][] c, d; } }",
                "class A {\n  void f() {\n    BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>\n        [][]\n        c,\n        d;\n  }\n}\n",
            ),
            (
                "class A { BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>[] c; }",
                "class A {\n  BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC>[] c;\n}\n",
            ),
            (
                "class A { BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC> c, d; }",
                "class A {\n  BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB<CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC> c, d;\n}\n",
            ),
            (
                "class A { int @X [] c @X [], d @Y []; }",
                "class A {\n  int @X [] c @X [], d @Y [];\n}\n",
            ),
            (
                "class A { void f() { int @X [] c @X [], d @Y []; } }",
                "class A {\n  void f() {\n    int @X [] c @X [], d @Y [];\n  }\n}\n",
            ),
            (
                "class A { int[] c @X [], d; }",
                "class A {\n  int[] c @X [], d;\n}\n",
            ),
            (
                "class A { void f() { int[] c @X [], d; } }",
                "class A {\n  void f() {\n    int[] c @X [], d;\n  }\n}\n",
            ),
            (
                "class A { void f() { final void c, d; } }",
                "class A {\n  void f() {\n    final void c, d;\n  }\n}\n",
            ),
        ];
        for (input, expected) in cases {
            let parsed = Parsed::try_from(input.to_owned()).ok();

            let formatted = parsed.map(|parsed| {
                format(Parse::ImportsUnread(Rc::new(parsed)), &Utf16::default()).map(|formatted| {
                    match formatted {
                        Stepped::Parsed(parse) => parse.text.clone(),
                        Stepped::Unparsed(text) => text,
                    }
                })
            });

            assert_eq!(formatted, Some(Ok(expected.to_owned())), "{input}");
        }
    }

    #[test]
    fn when_gjf_pipeline_with_a_lambda_parameter_without_a_name_then_returns_the_oracle_rejection()
    {
        let unnamed = "expected token: ','; generated <error> instead";
        let cases = [
            ("class A { Object o = (, b) -> 1; }", (1, 22), unnamed),
            ("class A { Object o = ( , b, c) -> 1; }", (1, 22), unnamed),
            ("class A { Object o = (, _) -> 1; }", (1, 22), unnamed),
            ("class A { Object o = (a, , b) -> 1; }", (1, 22), unnamed),
            ("class A { Object o = (a, , , b) -> 1; }", (1, 22), unnamed),
            (
                "class A { Object o = (a, /* c */, b) -> 1; }",
                (1, 22),
                unnamed,
            ),
            ("class A { Object o = f((, b) -> { }); }", (1, 24), unnamed),
            (
                "class A { Object o = b ? (, a) -> 1 : c; }",
                (1, 26),
                unnamed,
            ),
            ("class A { Object o = (B) (, a) -> 1; }", (1, 26), unnamed),
            (
                "class A { void f() { return (, a) -> 1; } }",
                (1, 29),
                unnamed,
            ),
            ("enum E { X((, a) -> 1) }", (1, 12), unnamed),
            (
                "class A { Object o = (a, ) -> 1; }",
                (1, 24),
                "')' expected",
            ),
            (
                "class A { Object o = (a, , ) -> 1; }",
                (1, 24),
                "')' expected",
            ),
            (
                "class A { Object o = (,) -> 1; }",
                (1, 23),
                "illegal start of type",
            ),
            (
                "class A { Object o = (a, b) -> (c, , d) -> 1; }",
                (1, 32),
                unnamed,
            ),
            (
                "class A { int @X [] c @Z [], d; Object o = (, b) -> 1; }",
                (1, 16),
                "expected token: 'Z'; generated X instead",
            ),
            (
                "class A { Object o = (, b) -> 1; int @X [] c @Z [], d; }",
                (1, 22),
                unnamed,
            ),
            (
                "class A { Object o = (, b) -> 1; int y }",
                (1, 39),
                "';' expected",
            ),
            (
                "import a.B; class A { ; ; Object o = (, b) -> 1; }",
                (1, 33),
                unnamed,
            ),
            (
                "class A { void f(int c, @X((, b) -> 1) int d) { } }",
                (1, 28),
                unnamed,
            ),
            (
                "class A { void f(@X(new B() { void g(int d) { } int e = (, b) -> 1; }) int c) { } }",
                (1, 57),
                unnamed,
            ),
            (
                "class A { void f(@X((int c) -> (, b) -> 1) int d) { } }",
                (1, 32),
                unnamed,
            ),
            ("record A(@X((, b) -> 1) int c) { }", (1, 13), unnamed),
            (
                "class A { Object o = (@X((, b) -> 1) int c) -> 1; }",
                (1, 26),
                unnamed,
            ),
            (
                "class A { void f(@X((, b) -> 1) int c) { } }",
                (1, 22),
                "<identifier> expected",
            ),
            (
                "class A { void f(@X((a, this) -> 1) int c) { } }",
                (1, 25),
                "<identifier> expected",
            ),
        ];
        for (input, (line, column), message) in cases {
            let formatted = crate::pipeline::Profile::Gjf.pipeline()(input);

            assert_eq!(
                formatted,
                Err(Located {
                    line_column: Some(LineColumn { line, column }),
                    message: message.to_owned(),
                }),
                "{input}"
            );
        }
    }

    #[test]
    fn when_gjf_pipeline_with_a_name_the_input_does_not_have_then_returns_its_rejection_at_the_name()
     {
        let cases = [
            (
                "class A { int @X [] c @Z [], d; }",
                (1, 16, "expected token: 'Z'; generated X instead"),
            ),
            (
                "class A { void f() { int @X [] c @Z [], d; } }",
                (1, 27, "expected token: 'Z'; generated X instead"),
            ),
            (
                "class A { void f() { for (int @X [] @\nY [] c @Z [], d; ; ) { } } }",
                (2, 1, "expected token: 'Z'; generated X instead"),
            ),
            (
                "class A {\n  @\\u0042 int x;\n}\n",
                (2, 4, "expected token: '\\'; generated B instead"),
            ),
            (
                "class A {\n  @\\u0042(/* b */) int x;\n}\n",
                (2, 4, "expected token: '\\'; generated B instead"),
            ),
            (
                "class A {\n  @\\u0042(1) int x;\n}\n",
                (2, 4, "expected token: '\\'; generated B instead"),
            ),
            (
                "class A {\n  @\\u0042(a = 1) int x;\n}\n",
                (2, 4, "expected token: '\\'; generated B instead"),
            ),
            (
                "module \\u0061 {}\n",
                (1, 8, "expected token: '\\'; generated a instead"),
            ),
            (
                "module a {\n  exports\n      \\u0062.c;\n}\n",
                (3, 7, "expected token: '\\'; generated b instead"),
            ),
            (
                "module a {\n  provides b with\n      \\u0063;\n}\n",
                (3, 7, "expected token: '\\'; generated c instead"),
            ),
            (
                "module a {\n  opens b to\n      c,\n      \\u0064.e;\n}\n",
                (4, 7, "expected token: '\\'; generated d instead"),
            ),
        ];
        for (input, (line, column, message)) in cases {
            let rejection = crate::pipeline::Profile::Gjf.pipeline()(input).err();

            assert_eq!(
                rejection.map(|rejection| (
                    rejection.line_column.map(|at| (at.line, at.column)),
                    rejection.message
                )),
                Some((Some((line, column)), message.to_owned())),
                "{input}"
            );
        }
    }

    #[test]
    fn when_gjf_pipeline_with_text_between_tokens_or_behind_the_last_then_returns_what_the_oracle_does()
     {
        let cases = [
            ("class A { }\n\\u001a", Ok("class A {}\n\\u001a\n")),
            (
                "class A { }\n\\u001a class B { }",
                Ok("class A {}\n\\u001a class B { }\n"),
            ),
            (
                "class A { }\n\u{1a}\n/** <p>c */",
                Ok("class A {}\n\u{1a}\n/** c */\n"),
            ),
            (
                "class A { }\n \u{1a}\n/** @deprecated */",
                Ok("class A {}\n \u{1a}\n/**\n   * @deprecated\n   */\n"),
            ),
            (
                "class A { }\n \u{1a}\n// c\n/** @deprecated */",
                Ok("class A {}\n \u{1a}\n// c\n/**\n * @deprecated\n */\n"),
            ),
            (
                "class A { }\n\u{1a}\n/** c */ class B { }",
                Err((None, "Missing */: /** c */ class B { } (...)")),
            ),
            (
                "class A { }\n\u{1a}\n/** c\n */",
                Err((None, "Missing */: /** c (...)")),
            ),
            (
                "class A { }\u{1a};",
                Err((Some((1, 13)), "did not generate token \"\u{1a}\"")),
            ),
            (
                ";\u{1a} a;",
                Err((Some((1, 4)), "did not generate token \"\u{1a}\"")),
            ),
            ("class A { } \\u001a", Ok("class A {}\n")),
            (
                "class A { }\u{1a}",
                Err((Some((1, 13)), "did not generate token \"\u{1a}\"")),
            ),
            (
                "class A { }\n\u{1a}\n/**/x",
                Err((None, "Missing */: /**/x (...)")),
            ),
            (
                "class A { }\n\u{1a}\n/**\u{e9}",
                Ok("class A {}\n\u{1a}\n/**\u{e9}\n"),
            ),
            (
                "class A { }\n\u{1a}\n/** c */ ",
                Err((None, "Missing */: /** c */  (...)")),
            ),
            (
                "class A { }\n\u{1a}\n/** c */\n/** d",
                Err((None, "Missing */: /** d (...)")),
            ),
            (
                "class A { }\n\u{1a}\n/***/",
                Ok("class A {}\n\u{1a}\n/***/\n"),
            ),
            (
                "class A { }\n\u{1a}\n/*** <p>c",
                Ok("class A {}\n\u{1a}\n/*** <p>c\n"),
            ),
            (
                "class A { }\n\u{1a}\n /** <p>c",
                Ok("class A {}\n\u{1a}\n /** <p>c\n"),
            ),
            (
                "class A { }\n\u{1a} /** <p>c",
                Ok("class A {}\n\u{1a} /** <p>c\n"),
            ),
            ("class A { }\n\u{1a}\n//c", Ok("class A {}\n\u{1a}\n// c\n")),
            (
                "class A { }\n\u{1a}\n///  <p>c",
                Ok("class A {}\n\u{1a}\n///  <p>c\n"),
            ),
            (
                "class A { }\n\u{1a}\n/*c=*/",
                Ok("class A {}\n\u{1a}\n/* c= */\n"),
            ),
            (
                "class A { }\n\u{1a}\n/* c",
                Ok("class A {}\n\u{1a}\n/* c\n"),
            ),
            (
                "class A { }\n\u{1a}\n\"\"\"",
                Ok("class A {}\n\u{1a}\n\"\"\"\n"),
            ),
            (
                "class A { }\n\u{1a}\n/** a */\n\n\n// b\n\nc\n\n/* d\n\ne",
                Ok("class A {}\n\u{1a}\n/** a */\n// b\nc\n/* d\ne\n"),
            ),
            (
                "class A { }\r\n\u{1a}\r\n/** <p>c */\r\n",
                Ok("class A {}\n\u{1a}\n/** c */\n"),
            ),
            (
                "class A { }\n\u{1a}\n\\u001a\n\\u002f** c",
                Ok("class A {}\n\u{1a}\n\\u001a\n\\u002f** c\n"),
            ),
            (
                "class A { }\n\u{1a}\n// long text long text long text long text long text long text long text long text long text long text",
                Ok(
                    "class A {}\n\u{1a}\n// long text long text long text long text long text long text long text long text long text long\n // text\n",
                ),
            ),
            (
                "class A { }\n\u{1a}\n/** long text long text long text long text long text long text long text long text long text long text */",
                Ok(
                    "class A {}\n\u{1a}\n/**\n  * long text long text long text long text long text long text long text long text long text long\n  * text\n  */\n",
                ),
            ),
            ("class A { int\n\\u0020x; }", Ok("class A {\n  int x;\n}\n")),
            ("class A { int \\u000ax; }", Ok("class A {\n  int x;\n}\n")),
            (
                "class A { int\\u0020x; }",
                Err((Some((1, 11)), "expected token: '\\'; generated x instead")),
            ),
            (
                "class A { }\\u001a;",
                Err((Some((1, 18)), "did not generate token \"\\\"")),
            ),
            (
                "class A { }\u{1a}\n ; a;\n;",
                Err((Some((2, 3)), "did not generate token \"\u{1a}\"")),
            ),
            (
                "class A { };\\u000a\u{1a};",
                Err((Some((1, 19)), "did not generate token \"\\\"")),
            ),
            (
                "class A { }\n;\u{1a}\n// c",
                Err((None, "error: cleanups modified comments")),
            ),
            (
                "import a.B;\n\u{1a}\n/** c",
                Err((None, "Missing */: /** c (...)")),
            ),
            (
                "package p;\u{1a};",
                Err((Some((1, 12)), "did not generate token \"\u{1a}\"")),
            ),
            (
                "class A { }\n/** c *\\u002f",
                Err((None, "Missing */: /** c *\\u002f (...)")),
            ),
            (
                "/** c\n *\\u002f\nclass A { }",
                Err((None, "Missing */: /** c (...)")),
            ),
            (
                "class A { }\n/\\u002f c",
                Err((Some((2, 10)), "did not generate token \"/\"")),
            ),
            (
                "class A {\n/// a\n/\\u002f/ b\nint x; }",
                Err((None, "Line does not contain ///: /\\u002f/ b (...)")),
            ),
            (
                "class A { int x;\n/// a\n/\\u002f/ b\n}",
                Ok("class A {\n  int x;\n  /// a\n  /\\u002f/ b\n}\n"),
            ),
            (
                "class A {\n/// a\n/\\u002f/ b\nint x; /\\u002a*/ }",
                Err((Some((4, 1)), "expected token: '/'; generated } instead")),
            ),
            (
                "class A {\n/** c *\\u002f\n/// a\n/\\u002f/ b\nint x; }",
                Err((None, "Missing */: /** c *\\u002f (...)")),
            ),
            (
                "class A {\n/// a\n/\\u002f/ b\nint x; /** c *\\u002f\n}",
                Err((None, "Line does not contain ///: /\\u002f/ b (...)")),
            ),
        ];
        for (input, expected) in cases {
            let formatted = crate::pipeline::Profile::Gjf.pipeline()(input);

            assert_eq!(
                formatted,
                expected
                    .map(str::to_owned)
                    .map_err(|(place, message)| Located {
                        line_column: place.map(|(line, column)| LineColumn { line, column }),
                        message: message.to_owned(),
                    }),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_gjf_pipeline_with_an_escape_of_white_space_then_returns_what_the_oracle_does() {
        let escapes = ["\\u000a", "\\u0020", "\\u000c", "\\u0009", "\\u000d"];
        let cases = [
            ("ESC", Err((Some((1, 7)), "did not generate token \"\\\""))),
            (
                "ESCESC",
                Err((Some((1, 13)), "did not generate token \"\\\"")),
            ),
            (
                "ESC ESC",
                Err((Some((1, 14)), "did not generate token \"\\\"")),
            ),
            (
                "ESC\nESC",
                Err((Some((2, 7)), "did not generate token \"\\\"")),
            ),
            (
                "ESC\n\nESC",
                Err((Some((3, 7)), "did not generate token \"\\\"")),
            ),
            (" ESC", Ok(" ESC ESC\n")),
            ("\nESC", Ok("\nESC\n")),
            ("  ESC\n", Ok("  ESC\n")),
            ("ESC ", Err((Some((1, 8)), "did not generate token \"\\\""))),
            (
                "ESC\n",
                Err((Some((1, 8)), "did not generate token \"\\\"")),
            ),
            (" ESC ", Ok(" ESC ESC\n")),
            ("\nESC\n", Ok("\nESC\n")),
            ("// c\nESC", Ok("// c\nESC\n")),
            (
                "ESC// c",
                Err((Some((1, 11)), "did not generate token \"\\\"")),
            ),
            (
                "ESC // c",
                Err((Some((1, 12)), "did not generate token \"\\\"")),
            ),
            (
                "ESC\n// c",
                Err((Some((2, 5)), "did not generate token \"\\\"")),
            ),
            ("// c\nESC\n// c", Ok("// c\nESC\n\n// c\n")),
            (
                "/* c */ESC",
                Err((Some((1, 14)), "did not generate token \"\\\"")),
            ),
            ("/* c */ ESC", Ok("/* c */ ESC\n")),
            ("/* c */\nESC", Ok("/* c */\nESC\n")),
            (
                "ESC/* c */",
                Err((Some((1, 14)), "did not generate token \"\\\"")),
            ),
            (
                "ESC /* c */",
                Err((Some((1, 15)), "did not generate token \"\\\"")),
            ),
            (
                "ESC\n/* c */",
                Err((Some((2, 8)), "did not generate token \"\\\"")),
            ),
            ("/* c */\nESC\n/* c */", Ok("/* c */\nESC\n\n/* c */\n")),
            (
                "/** c */ESC",
                Err((Some((1, 15)), "did not generate token \"\\\"")),
            ),
            ("/** c */ ESC", Ok("/** c */ ESC\n")),
            ("/** c */\nESC", Ok("/** c */\nESC\n")),
            (
                "ESC/** c */",
                Err((Some((1, 15)), "did not generate token \"\\\"")),
            ),
            (
                "ESC /** c */",
                Err((Some((1, 16)), "did not generate token \"\\\"")),
            ),
            (
                "ESC\n/** c */",
                Err((Some((2, 9)), "did not generate token \"\\\"")),
            ),
            ("/** c */\nESC\n/** c */", Ok("/** c */\nESC\n\n/** c */\n")),
            ("/// c\nESC", Ok("/// c\nESC\n")),
            (
                "ESC/// c",
                Err((Some((1, 12)), "did not generate token \"\\\"")),
            ),
            (
                "ESC /// c",
                Err((Some((1, 13)), "did not generate token \"\\\"")),
            ),
            (
                "ESC\n/// c",
                Err((Some((2, 6)), "did not generate token \"\\\"")),
            ),
            ("/// c\nESC\n/// c", Ok("/// c\nESC\n\n/// c\n")),
            (
                "class A { }ESC",
                Err((Some((1, 18)), "did not generate token \"\\\"")),
            ),
            ("class A { } ESC", Ok("class A {}\n")),
            ("class A { }\nESC", Ok("class A {}\nESC\n")),
            (
                "ESCclass A { }",
                Err((Some((1, 7)), "did not generate token \"\\\"")),
            ),
            (
                "ESC class A { }",
                Err((Some((1, 8)), "did not generate token \"\\\"")),
            ),
            (
                "ESC\nclass A { }",
                Err((Some((2, 1)), "did not generate token \"\\\"")),
            ),
            (
                "class A { }\nESC\nclass A { }",
                Ok("class A {}\n\nclass A {}\n"),
            ),
            (
                "package p;ESC",
                Err((Some((1, 17)), "did not generate token \"\\\"")),
            ),
            ("package p; ESC", Ok("package p;\n")),
            ("package p;\nESC", Ok("package p;\nESC\n")),
            (
                "ESCpackage p;",
                Err((None, "Index -1 out of bounds for length 1 (...)")),
            ),
            (
                "ESC package p;",
                Err((None, "Index -1 out of bounds for length 1 (...)")),
            ),
            (
                "ESC\npackage p;",
                Err((None, "Index -1 out of bounds for length 2 (...)")),
            ),
            (
                "package p;\nESC\npackage p;",
                Err((Some((3, 1)), "class, interface, enum, or record expected")),
            ),
            (
                "import a.A;ESC",
                Err((Some((1, 18)), "did not generate token \"\\\"")),
            ),
            ("import a.A; ESC", Ok("\n")),
            (
                "import a.A;\nESC",
                Err((Some((1, 8)), "did not generate token \"\\\"")),
            ),
            (
                "ESCimport a.A;",
                Err((Some((1, 7)), "did not generate token \"\\\"")),
            ),
            (
                "ESC import a.A;",
                Err((Some((1, 8)), "did not generate token \"\\\"")),
            ),
            (
                "ESC\nimport a.A;",
                Err((Some((2, 1)), "did not generate token \"\\\"")),
            ),
            ("import a.A;\nESC\nimport a.A;", Ok("\n")),
            (";ESC", Err((Some((1, 7)), "did not generate token \"\\\""))),
            (
                "; ESC",
                Err((Some((1, 7)), "did not generate token \"\\\"")),
            ),
            (
                ";\nESC",
                Err((Some((1, 7)), "did not generate token \"\\\"")),
            ),
            ("ESC;", Err((Some((1, 7)), "did not generate token \"\\\""))),
            (
                "ESC ;",
                Err((Some((1, 7)), "did not generate token \"\\\"")),
            ),
            (
                "ESC\n;",
                Err((Some((1, 8)), "did not generate token \"\\\"")),
            ),
            (
                ";\nESC\n;",
                Err((Some((1, 8)), "did not generate token \"\\\"")),
            ),
            (
                "class A {ESC}",
                Err((Some((1, 1)), "expected token: '\\'; generated } instead")),
            ),
            ("class A { ESC }", Ok("class A {}\n")),
            (
                "classESCA { }",
                Err((Some((1, 1)), "expected token: '\\'; generated A instead")),
            ),
            (
                "\u{1a}ESC",
                Err((Some((1, 8)), "did not generate token \"\u{1a}\"")),
            ),
            (
                "ESC\u{1a}",
                Err((Some((1, 8)), "did not generate token \"\\\"")),
            ),
            (
                "ESC\n\u{1a}",
                Err((Some((2, 2)), "did not generate token \"\\\"")),
            ),
            ("\nESC\u{1a}", Ok("\nESC\u{1a}\n")),
            (
                "ESC\\u001a",
                Err((Some((1, 13)), "did not generate token \"\\\"")),
            ),
            (
                "\\u001aESC",
                Err((Some((1, 13)), "did not generate token \"\\\"")),
            ),
            (
                "class A { }ESC\u{1a}",
                Err((Some((1, 19)), "did not generate token \"\\\"")),
            ),
            (
                "class A { }\u{1a}ESC",
                Err((Some((1, 19)), "did not generate token \"\u{1a}\"")),
            ),
            ("class A { }\nESC\u{1a}", Ok("class A {}\nESC\u{1a}\n")),
        ];
        for ((input, expected), escape) in cases
            .into_iter()
            .flat_map(|case| escapes.map(|escape| (case, escape)))
        {
            let input = input.replace("ESC", escape);

            let formatted = crate::pipeline::Profile::Gjf.pipeline()(&input);

            assert_eq!(
                formatted,
                expected
                    .map(|output| output.replace("ESC", escape))
                    .map_err(|(place, message)| Located {
                        line_column: place.map(|(line, column)| LineColumn { line, column }),
                        message: message.to_owned(),
                    }),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_gjf_pipeline_with_blank_text_or_an_end_character_then_returns_what_the_oracle_does() {
        let cases = [
            (
                "// c\\u000a",
                Err((Some((1, 11)), "did not generate token \"\\\"")),
            ),
            ("// c\\u0020", Ok("// c\\u0020\n")),
            ("// c\\u000c", Ok("// c\\u000c\n")),
            ("// c\\u0009", Ok("// c\\u0009\n")),
            (
                "// c\\u000d",
                Err((Some((1, 11)), "did not generate token \"\\\"")),
            ),
            (
                "// c \\u000a",
                Err((Some((1, 12)), "did not generate token \"\\\"")),
            ),
            ("// c \\u0020", Ok("// c \\u0020\n")),
            ("// c \\u000c", Ok("// c \\u000c\n")),
            ("// c \\u0009", Ok("// c \\u0009\n")),
            (
                "// c \\u000d",
                Err((Some((1, 12)), "did not generate token \"\\\"")),
            ),
            (
                "/// c\\u000a",
                Err((Some((1, 12)), "did not generate token \"\\\"")),
            ),
            ("/// c\\u0020", Ok("// / c\\u0020\n")),
            ("/// c\\u000c", Ok("// / c\\u000c\n")),
            ("/// c\\u0009", Ok("// / c\\u0009\n")),
            (
                "/// c\\u000d",
                Err((Some((1, 12)), "did not generate token \"\\\"")),
            ),
            (
                "/// c \\u000a",
                Err((Some((1, 13)), "did not generate token \"\\\"")),
            ),
            ("/// c \\u0020", Ok("// / c \\u0020\n")),
            ("/// c \\u000c", Ok("// / c \\u000c\n")),
            ("/// c \\u0009", Ok("// / c \\u0009\n")),
            (
                "/// c \\u000d",
                Err((Some((1, 13)), "did not generate token \"\\\"")),
            ),
            (
                "\\uu0020",
                Err((Some((1, 8)), "did not generate token \"\\\"")),
            ),
            (
                "\\uu0020 ",
                Err((Some((1, 9)), "did not generate token \"\\\"")),
            ),
            (" \\uu0020", Ok(" \\uu0020 \\uu0020\n")),
            (
                "\\u0020\\u000a",
                Err((Some((1, 13)), "did not generate token \"\\\"")),
            ),
            (
                "\\u000d\\u000a",
                Err((Some((1, 13)), "did not generate token \"\\\"")),
            ),
            (
                "\\u000a\n\\u000c",
                Err((Some((2, 7)), "did not generate token \"\\\"")),
            ),
            ("", Ok("\n")),
            (" ", Ok("\n")),
            ("\n", Ok("\n")),
            ("\n\n", Ok("\n")),
            (" \n", Ok("\n")),
            ("\r\n", Ok("\n")),
            ("\t", Ok("\n")),
            ("\u{c}", Ok("\n")),
            (
                "\u{1a}",
                Err((Some((1, 2)), "did not generate token \"\u{1a}\"")),
            ),
            (
                "\u{1a}\u{1a}",
                Err((Some((1, 3)), "did not generate token \"\u{1a}\"")),
            ),
            (
                "\u{1a} ",
                Err((Some((1, 3)), "did not generate token \"\u{1a}\"")),
            ),
            (
                "\u{1a}\n",
                Err((Some((1, 3)), "did not generate token \"\u{1a}\"")),
            ),
            (
                "\\u001a",
                Err((Some((1, 7)), "did not generate token \"\\\"")),
            ),
            (" \\u001a", Ok(" \\u001a \\u001a\n")),
            ("\n\\u001a", Ok("\n\\u001a\n")),
            (
                "class A { }\\u001a",
                Err((Some((1, 18)), "did not generate token \"\\\"")),
            ),
            ("// c\u{1a}", Ok("// c\n")),
            ("// c\n\u{1a}", Ok("// c\n\u{1a}\n")),
        ];
        for (input, expected) in cases {
            let formatted = crate::pipeline::Profile::Gjf.pipeline()(input);

            assert_eq!(
                formatted,
                expected
                    .map(str::to_owned)
                    .map_err(|(place, message)| Located {
                        line_column: place.map(|(line, column)| LineColumn { line, column }),
                        message: message.to_owned(),
                    }),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_gjf_pipeline_with_comments_that_javadoc_formatter_refuses_then_returns_the_rejection_of_the_first()
     {
        let cases = [
            (
                "class A {\n/// b\n\\u002f// c\nint x;\n/// - b\n///  \t- c\nint y;\n}",
                (None, "Line does not contain ///: \\u002f// c (...)"),
            ),
            (
                "class A {\n/// - b\n///  \t- c\nint x;\n/// b\n\\u002f// c\nint y;\n}",
                (None, "com.google.common.base.VerifyException (...)"),
            ),
            (
                "class A {\n/** a *\\u002f\nint x;\n/// - b\n///  \t- c\nint y;\n}",
                (None, "Missing */: /** a *\\u002f (...)"),
            ),
            (
                "class A {\n/// - b\n///  \t- c\nint x;\n/** a *\\u002f\nint y;\n}",
                (None, "com.google.common.base.VerifyException (...)"),
            ),
            (
                "class A {\n/** a *\\u002f\nint x;\n/// b\n\\u002f// c\nint y;\n}",
                (None, "Missing */: /** a *\\u002f (...)"),
            ),
            (
                "class A {\n/// - b\n///  \t- c\nint x; /\\u002a*/ }",
                (Some((4, 1)), "expected token: '/'; generated } instead"),
            ),
        ];
        for (input, (place, message)) in cases {
            let answer = crate::pipeline::Profile::Gjf.pipeline()(input);

            assert_eq!(
                answer,
                Err(Located {
                    line_column: place.map(|(line, column)| LineColumn { line, column }),
                    message: message.to_owned(),
                }),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_gjf_pipeline_with_an_unsupported_block_behind_an_unverified_marker_then_returns_the_oracle_answer()
     {
        let cases = [
            ("/// >\t- ***\nclass A {}\n/// ***\nclass B {}", None),
            ("/// ***\nclass A {}\n/// >\t- b\nclass B {}", None),
            ("/// ***\nclass A {}\n/// >\t- ***\nclass B {}", None),
            ("class A {\n/// >\t- ***\nint x; }", None),
            (
                "class A { void f(\n/// >\t- ***\nint x) {} }",
                Some("class A {\n  void f(\n      /// >\t- ***\n      int x) {}\n}\n"),
            ),
            (
                "class A { void f() {\n/// >\t- ***\ng(); } }",
                Some("class A {\n  void f() {\n    /// >\t- ***\n    g();\n  }\n}\n"),
            ),
            ("/// >\t- ***", Some("// / >\t- ***\n")),
            ("/// >\t- ***\npackage a;", None),
            ("/// >\t- ***\nimport a.B;\nclass A { B b; }", None),
            (
                "class A { int x = 1 + \n/// >\t- ***\n2; }",
                Some(
                    "class A {\n  int x =\n      1\n          +\n          /// >\t- ***\n          2;\n}\n",
                ),
            ),
            (
                "class A {}\n/// >\t- ***",
                Some("class A {}\n/// >\t- ***\n"),
            ),
            (
                "class A { Object o = f(a,\n/// >\t- ***\n b); }",
                Some(
                    "class A {\n  Object o =\n      f(\n          a,\n          /// >\t- ***\n          b);\n}\n",
                ),
            ),
            ("enum E {\n/// >\t- ***\nX }", None),
            (
                "/// >\t- ***\n\n/** b */\nclass A {}",
                Some("/// >\t- ***\n\n/** b */\nclass A {}\n"),
            ),
            ("/// >\t- ***\n;", None),
        ];
        for (input, expected) in cases {
            let answer = crate::pipeline::Profile::Gjf.pipeline()(input);

            assert_eq!(
                answer,
                expected.map(str::to_owned).ok_or(Located {
                    line_column: None,
                    message: "com.google.common.base.VerifyException (...)".to_owned(),
                }),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_gjf_pipeline_with_a_markdown_token_that_is_not_at_its_place_then_returns_the_oracle_answer()
     {
        let cases = [
            (
                "/// 10.  a\n///      \t- - \nclass A {}",
                Err("Did not consume markdown token: ListItemOpenTag[value=- ] (...)"),
            ),
            (
                "/// 10.  a\n///      \t- -  b\nclass A {}",
                Err("Did not consume markdown token: ListItemOpenTag[value=- ] (...)"),
            ),
            (
                "/// 10.  a\n///      \t- 1. \nclass A {}",
                Err("Did not consume markdown token: ListItemOpenTag[value=1. ] (...)"),
            ),
            (
                "/// 10.  a\n///      \t- -\nclass A {}",
                Err("Did not consume markdown token: ListItemOpenTag[value=-] (...)"),
            ),
            (
                "/// 10.  a\n///      \t- -\n///   >\nclass A {}",
                Err("Did not consume markdown token: ListItemOpenTag[value=- (...)"),
            ),
            (
                "/// 10.  a\n///      \t- - b\nclass A {}",
                Err("Did not consume markdown token: ListItemOpenTag[value=- ] (...)"),
            ),
            (
                "/// 10.  a\n///      \t- - b\n///      \tc|d\nclass A {}",
                Err("Did not consume markdown token: ListItemOpenTag[value=- ] (...)"),
            ),
            (
                "/// 10.  a\n///      \t+ + \nclass A {}",
                Err("Did not consume markdown token: ListItemOpenTag[value=+ ] (...)"),
            ),
            (
                "/// 10.  a\n///      \t* * \nclass A {}",
                Err("Did not consume markdown token: ListItemOpenTag[value=* ] (...)"),
            ),
            (
                "/// 10.  a\n///      \t- 1) b\nclass A {}",
                Err("Did not consume markdown token: ListItemOpenTag[value=1) ] (...)"),
            ),
            (
                "/// 10.  a\n///      \t- 123456789. \nclass A {}",
                Err("Did not consume markdown token: ListItemOpenTag[value=123456789. ] (...)"),
            ),
            (
                "/// 10.  a\n///      \t- -\tb\nclass A {}",
                Err("Did not consume markdown token: ListItemOpenTag[value=-\t] (...)"),
            ),
            (
                "/// 10.  a\n///      \t- - - \nclass A {}",
                Ok("/// 10.  a\n///      \t- - -\nclass A {}\n"),
            ),
            (
                "/// 10.  a\n///      \t- - é\nclass A {}",
                Err("Did not consume markdown token: ListItemOpenTag[value=- ] (...)"),
            ),
            (
                "///    >\t-\n/// 123. `a`\nclass A {}",
                Err("Did not consume markdown token: ListItemOpenTag[value=123. ] (...)"),
            ),
            (
                "import p.N1;\nclass A {\n///    >\t-\n/// 123. `a`\nvoid f() {}\n}",
                Err("Did not consume markdown token: ListItemOpenTag[value=123. ] (...)"),
            ),
            (
                "/// 10.  a\n///\n///      \t-\n/// 1234567890. a|b\n/// -|-\nclass A {}",
                Err("Did not consume markdown token: MarkdownTable[value=1234567890. a|b (...)"),
            ),
            (
                "/// 10.  a\n///\n///      \t-\n/// 1234567890) é\u{2028}|b|\n/// -|-|\n/// 1|2\nclass A {}",
                Err(
                    "Did not consume markdown token: MarkdownTable[value=1234567890) é\u{2028}|b| (...)",
                ),
            ),
            (
                "/// 10.  a\n///\n///      \t-\n/// 1234567890. a|b\nclass A {}",
                Ok(
                    "/// 10.  a\n///\n///     -\n/// 1234567890.\n///\n///             a|b\nclass A {}\n",
                ),
            ),
            (
                "/// 10.  a\n///      \t- 1.x\nclass A {}",
                Err("com.google.common.base.VerifyException (...)"),
            ),
            (
                "/// 10.  a\n///      \t- é\nclass A {}",
                Err("com.google.common.base.VerifyException (...)"),
            ),
            (
                "/// - - a\n///      -\nclass A {}",
                Err("Range [7, 5) out of bounds for length 5 (...)"),
            ),
        ];
        for (input, expected) in cases {
            let answer = crate::pipeline::Profile::Gjf.pipeline()(input);

            assert_eq!(
                answer,
                expected.map(str::to_owned).map_err(|message| Located {
                    line_column: None,
                    message: message.to_owned(),
                }),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_gjf_pipeline_with_a_list_marker_looked_for_at_the_end_of_a_markdown_comment_then_returns_the_oracle_answer()
     {
        let cases = [
            (
                "/// - - a\n///  \t- -\n///   1. \n///      \t-\nclass A {}",
                Err("start (...)"),
            ),
            (
                "/// 10.  a\n///\n///      \t-\nclass A {}",
                Err("start (...)"),
            ),
            (
                "/// 10.  a\n///\n///      \t-\n///\nclass A {}",
                Err("com.google.common.base.VerifyException (...)"),
            ),
            (
                "/// 10.  a\n///\n///      \t- \nclass A {}",
                Err("com.google.common.base.VerifyException (...)"),
            ),
            (
                "/// 10.  a\n///\n///      \t-\n/// a\nclass A {}",
                Err("com.google.common.base.VerifyException (...)"),
            ),
            (
                "///\n/// 10.  a\n///\n///      \t-\n/// ***\nclass A {}",
                Err("com.google.common.base.VerifyException (...)"),
            ),
        ];
        for (input, expected) in cases {
            let answer = crate::pipeline::Profile::Gjf.pipeline()(input);

            assert_eq!(
                answer,
                expected.map(str::to_owned).map_err(|message| Located {
                    line_column: None,
                    message: message.to_owned(),
                }),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_gjf_pipeline_with_a_markdown_token_not_consumed_beside_another_throw_then_returns_the_oracle_answer()
     {
        let cases = [
            (
                "/// {@code a\n///\n/// 10.  a\n///      \t- - \nclass A {}",
                Err("Did not consume markdown token: ListItemOpenTag[value=- ] (...)"),
            ),
            (
                "/// 10.  a\n///      \t- - \n///\n/// {@code a\nclass A {}",
                Err("Did not consume markdown token: ListItemOpenTag[value=- ] (...)"),
            ),
            (
                "/// `a \u{2028}b`\n///\n/// 10.  a\n///      \t- - \nclass A {}",
                Err("com.google.common.base.VerifyException (...)"),
            ),
            (
                "/// 10.  a\n///      \t- - \n///\n/// `a \u{2028}b`\nclass A {}",
                Err("Did not consume markdown token: ListItemOpenTag[value=- ] (...)"),
            ),
            (
                "/// 10.  a\n///      \t- - \n///\n/// ***\nclass A {}",
                Ok("/// 10.  a\n///      \t- -\n///\n/// ***\nclass A {}\n"),
            ),
            (
                "/// ***\n///\n/// 10.  a\n///      \t- - \nclass A {}",
                Ok("/// ***\n///\n/// 10.  a\n///      \t- -\nclass A {}\n"),
            ),
            (
                "/// 10.  a\n///      \t- - \nclass A {}\n/// 10.  a\n///\n///      \t-\nclass B {}",
                Err("Did not consume markdown token: ListItemOpenTag[value=- ] (...)"),
            ),
            (
                "/// 10.  a\n///\n///      \t-\nclass A {}\n/// 10.  a\n///      \t- - \nclass B {}",
                Err("start (...)"),
            ),
            (
                "/// 10.  a\n///      \t- - \nclass A {}\n/// - b\n///  \t- c\nclass B {}",
                Err("Did not consume markdown token: ListItemOpenTag[value=- ] (...)"),
            ),
            (
                "/// b\nclass A {}\n/// 10.  a\n///      \t- - \nclass B {}",
                Err("Did not consume markdown token: ListItemOpenTag[value=- ] (...)"),
            ),
            (
                "class A {\n/// 10.  a\n///      \t- - \nint x;\n}",
                Err("Did not consume markdown token: ListItemOpenTag[value=- ] (...)"),
            ),
            (
                "enum A {\n/// 10.  a\n///      \t- - \nX }",
                Err("Did not consume markdown token: ListItemOpenTag[value=- ] (...)"),
            ),
            (
                "/// 10.  a\n///      \t- - \npackage a;",
                Err("Did not consume markdown token: ListItemOpenTag[value=- ] (...)"),
            ),
            (
                "/// 10.  a\n///      \t- - \n",
                Err("Did not consume markdown token: ListItemOpenTag[value=- ] (...)"),
            ),
            (
                "/// 10.  a\n///      \t- - \n;",
                Err("Did not consume markdown token: ListItemOpenTag[value=- ] (...)"),
            ),
            (
                "/** b */\n/// 10.  a\n///      \t- - \nclass A {}",
                Err("Did not consume markdown token: ListItemOpenTag[value=- ] (...)"),
            ),
            (
                "/// 10.  a\n///      \t- - \n\n/// b\nclass A {}",
                Ok("/// 10.  a\n///      \t- -\n\n/// b\nclass A {}\n"),
            ),
            (
                "class A {}\n/// 10.  a\n///      \t- - \n",
                Ok("class A {}\n/// 10.  a\n///      \t- -\n"),
            ),
            (
                "class A { void f() {\n/// 10.  a\n///      \t- - \ng(); } }",
                Ok(
                    "class A {\n  void f() {\n    /// 10.  a\n    ///      \t- -\n    g();\n  }\n}\n",
                ),
            ),
            (
                "class A { void f() {\n/// 10.  a\n///\n///      \t-\ng(); } }",
                Ok(
                    "class A {\n  void f() {\n    /// 10.  a\n    ///\n    ///      \t-\n    g();\n  }\n}\n",
                ),
            ),
        ];
        for (input, expected) in cases {
            let answer = crate::pipeline::Profile::Gjf.pipeline()(input);

            assert_eq!(
                answer,
                expected.map(str::to_owned).map_err(|message| Located {
                    line_column: None,
                    message: message.to_owned(),
                }),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_gjf_pipeline_with_a_markdown_comment_without_a_declaration_then_returns_the_oracle_answer()
     {
        let cases = [
            ("/// a  b\n", Ok("/// a b\n")),
            ("///a  b\n", Ok("/// a b\n")),
            ("/// x\n/// y\n", Ok("/// x y\n")),
            ("///x\n///y\n", Ok("/// x y\n")),
            ("/// a  b\nclass A {}", Ok("/// a b\nclass A {}\n")),
            ("class A {}\n/// a  b\n", Ok("class A {}\n/// a  b\n")),
            ("\u{c}/// x\n\u{c}/// y\n", Ok("\u{c}/// x y\n")),
            ("/// a  b\n\n/// c  d\n", Ok("/// a  b\n\n/// c d\n")),
            ("// c\n/// a  b", Ok("// c\n/// a b\n")),
            ("/* c */\n/// a  b", Ok("/* c */\n/// a b\n")),
            ("/** c  d */\n/// a  b", Ok("/** c d */\n/// a b\n")),
            ("/// a  b\n// c", Ok("/// a b\n// c\n")),
            ("/// a  b\n/* c */", Ok("/// a b\n/* c */\n")),
            (
                "// c\n///  a\n/** b  c */",
                Ok("// c\n///  a\n/** b c */\n"),
            ),
            ("// c\n////a  b", Ok("// c\n////a  b\n")),
            ("//// a  b\n/// c  d\n", Ok("//// a  b\n/// c  d\n")),
            ("/// c  d\n//// a  b\n", Ok("/// c d / a b\n")),
            ("// c\n\u{1a}\n///a  b", Ok("// c\n\u{1a}\n/// a b\n")),
            ("// c\n\u{1a}\n////a  b", Ok("// c\n\u{1a}\n////a  b\n")),
            ("\n\u{1a}\n/// a  b\n", Ok("\n\u{1a}\n/// a  b\n")),
            (
                "// c\n\u{1a}\n/// a  b\n/** c  d */",
                Ok("// c\n\u{1a}\n/// a  b\n/** c d */\n"),
            ),
            ("/// a  b\n\u{1a}\n", Ok("/// a b\n\u{1a}\n")),
            ("package p;\n/// a  b", Ok("package p;\n/// a  b\n")),
            ("/// a  b\npackage p;", Ok("/// a b\npackage p;\n")),
            ("import a.B;\n/// a  b\n", Ok("/// a b\n")),
            ("/// a  b\nimport a.B;\n", Ok("/// a b\n")),
            (";\n/// a  b\n", Ok("/// a b\n")),
            ("module m {}\n/// a  b\n", Ok("module m {}\n/// a  b\n")),
            ("/// a  b\nmodule m {}\n", Ok("/// a b\nmodule m {}\n")),
            ("/// -\ta\n///   b  c\n", Ok("/// -\ta b c\n")),
            ("/// # h  i\n/// a\n", Ok("/// # h i\n///\n/// a\n")),
            (
                "/// a\n/// @param x  y\n",
                Ok("/// a\n///\n/// @param x y\n"),
            ),
            ("///\n///\n", Ok("///\n")),
            ("/// a\r\n/// b\r\n", Ok("/// a b\n")),
            (
                "\n/// a\n\\u002f// b\n",
                Err((None, "Line does not contain ///: \\u002f// b (...)")),
            ),
            (
                "// c\n/// - a\n///  \t- b",
                Err((None, "com.google.common.base.VerifyException (...)")),
            ),
            (
                "\n/// a\n/\\u002f/ b\n",
                Err((None, "Line does not contain ///: /\\u002f/ b (...)")),
            ),
            (
                "/// a\n\\u002f// b",
                Err((Some((2, 12)), "did not generate token \"\\\"")),
            ),
            ("/// - a\n///  \t- b", Ok("// / - a\n/// - b\n")),
            (
                "/* c */ /// - a\n///  \t- b",
                Ok("/* c */ // / - a\n/// - b\n"),
            ),
            (
                "/// - a\n///  \t- b\n",
                Err((None, "com.google.common.base.VerifyException (...)")),
            ),
            ("/// a  b", Ok("// / a  b\n")),
            ("/// x\n/// y", Ok("// / x\n/// y\n")),
            ("\n\u{1a}\n/// >\t- b\n", Ok("\n\u{1a}\n/// >\t- b\n")),
            (
                "// c\n\u{1a}\n/// >\t- b\n",
                Err((None, "com.google.common.base.VerifyException (...)")),
            ),
        ];
        for (input, expected) in cases {
            let answer = crate::pipeline::Profile::Gjf.pipeline()(input);

            assert_eq!(
                answer,
                expected.map(str::to_owned).map_err(
                    |(place, message): (Option<(usize, usize)>, &str)| Located {
                        line_column: place.map(|(line, column)| LineColumn { line, column }),
                        message: message.to_owned(),
                    }
                ),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_gjf_pipeline_with_a_word_not_spelled_as_its_name_then_returns_the_oracle_rejection() {
        let cases = [
            (
                "class A\u{1a}B { }",
                (
                    Some((1, 1)),
                    "expected token: 'A\u{1a}B'; generated AB instead",
                ),
            ),
            (
                "class A { int\u{ad} x; }",
                (
                    Some((1, 11)),
                    "expected token: 'int\u{ad}'; generated int instead",
                ),
            ),
            (
                "class A { int x\u{ad}y; }",
                (
                    Some((1, 11)),
                    "expected token: 'x\u{ad}y'; generated xy instead",
                ),
            ),
            (
                "class A { int x\u{feff}; }",
                (
                    Some((1, 11)),
                    "expected token: 'x\u{feff}'; generated x instead",
                ),
            ),
            (
                "class A { int x = y\u{ad}; }",
                (
                    Some((1, 19)),
                    "expected token: 'y\u{ad}'; generated y instead",
                ),
            ),
            (
                "class A { void f() { x\u{ad}(); } }",
                (
                    Some((1, 22)),
                    "expected token: 'x\u{ad}'; generated x instead",
                ),
            ),
            (
                "import a.B\u{ad}; class A { B b; }",
                (
                    Some((1, 1)),
                    "expected token: 'B\u{ad}'; generated B instead",
                ),
            ),
            (
                "class A { pri\u{ad}vate int x; }",
                (Some((1, 20)), "did not generate token \"pri\u{ad}vate\""),
            ),
            (
                "record R(int x, String y) { R { } stati\u{1a}c int z; }",
                (Some((1, 43)), "did not generate token \"stati\u{1a}c\""),
            ),
            (
                "cla\u{ad}ss A { }",
                (
                    Some((1, 1)),
                    "expected token: 'cla\u{ad}ss'; generated class instead",
                ),
            ),
            (
                "class A { void f() { ret\u{ad}urn; } }",
                (
                    Some((1, 22)),
                    "expected token: 'ret\u{ad}urn'; generated return instead",
                ),
            ),
            (
                "class A { void f() { if\u{ad} (true) g(); } }",
                (
                    Some((1, 22)),
                    "expected token: 'if\u{ad}'; generated if instead",
                ),
            ),
            (
                "import java.util.List; pub\u{ad}lic class A { }",
                (
                    Some((1, 24)),
                    "expected token: 'pub\u{ad}lic'; generated class instead",
                ),
            ),
            (
                "imp\u{ad}ort b.B; import a.A; class C { A a; B b; }",
                (
                    Some((1, 1)),
                    "expected token: 'imp\u{ad}ort'; generated import instead",
                ),
            ),
            (
                "import sta\u{ad}tic a.B.c;",
                (
                    Some((1, 1)),
                    "expected token: 'sta\u{ad}tic'; generated static instead",
                ),
            ),
            (
                "import sta\u{ad}tic a.B.c; class A { int x = c; }",
                (
                    Some((1, 1)),
                    "expected token: 'sta\u{ad}tic'; generated static instead",
                ),
            ),
            (
                "import a.B; import sta\u{ad}tic a.B.c; class A { int x = c; B b; }",
                (
                    Some((1, 13)),
                    "expected token: 'sta\u{ad}tic'; generated static instead",
                ),
            ),
            (
                "pack\u{ad}age p; import b.B; class D { }",
                (None, "Index -1 out of bounds for length 1 (...)"),
            ),
            (
                "rec\u{ad}ord R() { }",
                (
                    Some((1, 1)),
                    "expected token: 'rec\u{ad}ord'; generated record instead",
                ),
            ),
            (
                "cl\\u00adass A { }",
                (
                    Some((1, 1)),
                    "expected token: 'cl\\u00adass'; generated class instead",
                ),
            ),
            (
                "class A { void f() { var va\u{ad}r = 1; } }",
                (
                    Some((1, 11)),
                    "expected token: 'va\u{ad}r'; generated = instead",
                ),
            ),
            (
                "class A { pri\\u0076ate int x; }",
                (Some((1, 24)), "did not generate token \"pri\\u0076ate\""),
            ),
            (
                "class A { pri\\u0076ate static int x; }",
                (Some((1, 31)), "did not generate token \"pri\\u0076ate\""),
            ),
            (
                "class A { pri\u{ad}vate static int x; }",
                (Some((1, 27)), "did not generate token \"pri\u{ad}vate\""),
            ),
            (
                "class A { @B pri\u{ad}vate int x; }",
                (Some((1, 23)), "did not generate token \"pri\u{ad}vate\""),
            ),
            (
                "class A { pri\u{ad}vate @B int x; }",
                (Some((1, 20)), "did not generate token \"pri\u{ad}vate\""),
            ),
            (
                "class A { private @B stat\u{ad}ic @C int x; }",
                (Some((1, 30)), "did not generate token \"stat\u{ad}ic\""),
            ),
            (
                "class A { private stat\u{ad}ic @C final int x; }",
                (Some((1, 27)), "did not generate token \"stat\u{ad}ic\""),
            ),
            (
                "module m { requires sta\u{ad}tic a; }",
                (Some((1, 29)), "did not generate token \"sta\u{ad}tic\""),
            ),
            (
                "module m { requires sta\\u0074ic a; }",
                (Some((1, 33)), "did not generate token \"sta\\u0074ic\""),
            ),
            (
                "module m\u{ad} { }",
                (
                    Some((1, 8)),
                    "expected token: 'm\u{ad}'; generated m instead",
                ),
            ),
            (
                "@A module m\u{ad} { }",
                (
                    Some((1, 11)),
                    "expected token: 'm\u{ad}'; generated m instead",
                ),
            ),
            (
                "/* c */ @A pack\u{ad}age p; ",
                (
                    Some((1, 10)),
                    "expected token: 'pack\u{ad}age'; generated package instead",
                ),
            ),
            (
                "pack\\u0061ge p;",
                (None, "Index -1 out of bounds for length 1 (...)"),
            ),
            (
                "package p\u{ad}; class A { }",
                (None, "Index -1 out of bounds for length 1 (...)"),
            ),
            (
                "package p.q\u{ad};",
                (None, "Index -1 out of bounds for length 1 (...)"),
            ),
            (
                "class A { sta\u{ad}tic { } }",
                (
                    Some((1, 11)),
                    "expected token: 'sta\u{ad}tic'; generated static instead",
                ),
            ),
            (
                "class A { void f() { la\u{ad}bel: g(); } }",
                (
                    Some((1, 22)),
                    "expected token: 'la\u{ad}bel'; generated label instead",
                ),
            ),
            (
                "class A { void f() { break la\u{ad}bel; } }",
                (
                    Some((1, 22)),
                    "expected token: 'la\u{ad}bel'; generated label instead",
                ),
            ),
            (
                "class A { int f() { return switch (1) { def\u{ad}ault -> 1; }; } }",
                (
                    Some((1, 41)),
                    "expected token: 'def\u{ad}ault'; generated default instead",
                ),
            ),
            (
                "class A { int f() { return switch (1) { ca\u{ad}se 1 -> 1; case null, def\u{ad}ault -> 2; }; } }",
                (
                    Some((1, 41)),
                    "expected token: 'ca\u{ad}se'; generated case instead",
                ),
            ),
            (
                "@A inter\u{ad}face B { }",
                (
                    Some((1, 2)),
                    "expected token: 'inter\u{ad}face'; generated interface instead",
                ),
            ),
            (
                "@inter\u{ad}face B { }",
                (
                    Some((1, 1)),
                    "expected token: 'inter\u{ad}face'; generated interface instead",
                ),
            ),
            (
                "class A { Object o = th\u{ad}is; }",
                (
                    Some((1, 22)),
                    "expected token: 'th\u{ad}is'; generated this instead",
                ),
            ),
            (
                "class A { Object o = sup\u{ad}er.x(); }",
                (
                    Some((1, 22)),
                    "expected token: 'sup\u{ad}er'; generated super instead",
                ),
            ),
            (
                "class A { Object o = A.th\u{ad}is; }",
                (
                    Some((1, 22)),
                    "expected token: 'th\u{ad}is'; generated this instead",
                ),
            ),
            (
                "class A { Object o = int.cla\u{ad}ss; }",
                (
                    Some((1, 22)),
                    "expected token: 'cla\u{ad}ss'; generated class instead",
                ),
            ),
            (
                "class A { Object o = A::ne\u{ad}w; }",
                (
                    Some((1, 22)),
                    "expected token: 'ne\u{ad}w'; generated new instead",
                ),
            ),
            (
                "class A { Object o = ne\u{ad}w B(); }",
                (
                    Some((1, 22)),
                    "expected token: 'ne\u{ad}w'; generated new instead",
                ),
            ),
            (
                "class A { \\u0040interf\u{ad}ace B { } }",
                (Some((1, 11)), "expected token: '\\'; generated @ instead"),
            ),
            (
                "class A { void f(A th\u{ad}is) { } }",
                (
                    Some((1, 20)),
                    "expected token: 'th\u{ad}is'; generated this instead",
                ),
            ),
            (
                "class A { void f(A... x\u{ad}) { } }",
                (
                    Some((1, 18)),
                    "expected token: 'x\u{ad}'; generated x instead",
                ),
            ),
            (
                "class A { ;;; pri\u{ad}vate int x; }",
                (Some((1, 19)), "did not generate token \"pri\u{ad}vate\""),
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { void f() { @Nullable var x = 1; } }",
                (Some((1, 65)), "expected token: 'var'; generated x instead"),
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { void f() { for (@Nullable var x : y) { } } }",
                (Some((1, 70)), "expected token: 'var'; generated x instead"),
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { Object o = (@Nullable var x) -> 1; }",
                (Some((1, 66)), "expected token: 'var'; generated x instead"),
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { boolean b = o instanceof B(@Nullable var x); }",
                (Some((1, 81)), "expected token: 'var'; generated x instead"),
            ),
            (
                "class A { void f() { fin\u{ad}al var x = 1; } }",
                (
                    Some((1, 11)),
                    "expected token: 'fin\u{ad}al'; generated x instead",
                ),
            ),
            (
                "class A { boolean b = o instanceof B(fin\u{ad}al var x); }",
                (
                    Some((1, 38)),
                    "expected token: 'fin\u{ad}al'; generated x instead",
                ),
            ),
            (
                "class A { boolean b = o instanceof B(var va\u{ad}r); }",
                (
                    Some((1, 38)),
                    "expected token: 'va\u{ad}r'; generated ) instead",
                ),
            ),
            (
                "class A { boolean b = o instanceof B(fin\u{ad}al var _); }",
                (
                    Some((1, 38)),
                    "expected token: 'fin\u{ad}al'; generated _ instead",
                ),
            ),
            (
                "class A { Object o = (v\\u0061r @B ... x) -> 1; }",
                (
                    Some((1, 23)),
                    "expected token: 'v\\u0061r'; generated var instead",
                ),
            ),
            (
                "class A { Object o = (va\u{ad}r @B ... x) -> 1; }",
                (
                    Some((1, 23)),
                    "expected token: 'va\u{ad}r'; generated var instead",
                ),
            ),
            (
                "class A { Object o = (v\\u0061r @B ... var) -> 1; }",
                (
                    Some((1, 23)),
                    "expected token: 'v\\u0061r'; generated var instead",
                ),
            ),
            (
                "class A { Object o = (var @B ... v\\u0061r) -> 1; }",
                (
                    Some((1, 28)),
                    "expected token: 'v\\u0061r'; generated var instead",
                ),
            ),
            (
                "class A { Object o = (var @B ... va\u{ad}r) -> 1; }",
                (
                    Some((1, 28)),
                    "expected token: 'va\u{ad}r'; generated var instead",
                ),
            ),
            (
                "class A { Object o = (var @B ... x) -> 1; }",
                (Some((1, 22)), "expected token: '@'; generated x instead"),
            ),
            (
                "class A { Object o = (var @B ... _) -> 1; }",
                (Some((1, 22)), "expected token: '@'; generated _ instead"),
            ),
            (
                "class A { Object o = (v\\u0061r x) -> 1; }",
                (
                    Some((1, 22)),
                    "expected token: 'v\\u0061r'; generated x instead",
                ),
            ),
            (
                "class A { Object o = (var va\u{ad}r) -> 1; }",
                (
                    Some((1, 22)),
                    "expected token: 'va\u{ad}r'; generated ) instead",
                ),
            ),
            (
                "class A { Object o = (var x, var va\u{ad}r) -> 1; }",
                (
                    Some((1, 22)),
                    "expected token: 'va\u{ad}r'; generated ) instead",
                ),
            ),
            (
                "class A { Object o = (fin\u{ad}al var x) -> 1; }",
                (
                    Some((1, 22)),
                    "expected token: 'fin\u{ad}al'; generated x instead",
                ),
            ),
            (
                "class A { void f() { for (var va\u{ad}r : y) { } } }",
                (
                    Some((1, 27)),
                    "expected token: 'va\u{ad}r'; generated : instead",
                ),
            ),
            (
                "class A { void f() { for (var va\u{ad}r = 1; ;) { } } }",
                (
                    Some((1, 22)),
                    "expected token: 'va\u{ad}r'; generated = instead",
                ),
            ),
            (
                "class A { void f() { try (var va\u{ad}r = y) { } } }",
                (
                    Some((1, 22)),
                    "expected token: 'va\u{ad}r'; generated = instead",
                ),
            ),
            (
                "class A { void f() { try (fin\u{ad}al var x = y) { } } }",
                (
                    Some((1, 22)),
                    "expected token: 'fin\u{ad}al'; generated x instead",
                ),
            ),
            (
                "class A { void f() { var.B va\u{ad}r = 1; } }",
                (
                    Some((1, 22)),
                    "expected token: 'va\u{ad}r'; generated var instead",
                ),
            ),
            (
                "class A { void f() { fin\u{ad}al var.B x = 1; } }",
                (Some((1, 29)), "did not generate token \"fin\u{ad}al\""),
            ),
            (
                "class A { void f() { fin\u{ad}al int x = 1; } }",
                (Some((1, 29)), "did not generate token \"fin\u{ad}al\""),
            ),
            (
                "class A { void f() { fin\u{ad}al int x = 1, y = 2; } }",
                (Some((1, 29)), "did not generate token \"fin\u{ad}al\""),
            ),
            (
                "class A { void f() { try { } catch (fin\u{ad}al E e) { } } }",
                (Some((1, 44)), "did not generate token \"fin\u{ad}al\""),
            ),
            (
                "class A { void f(fin\u{ad}al int x) { } }",
                (Some((1, 25)), "did not generate token \"fin\u{ad}al\""),
            ),
            (
                "class A { pri\u{ad}vate A() { } }",
                (Some((1, 11)), "expected token: 'A'; generated ( instead"),
            ),
            (
                "class A { pri\u{ad}vate @B A() { } }",
                (Some((1, 20)), "did not generate token \"pri\u{ad}vate\""),
            ),
            (
                "class A { pri\u{ad}vate <T> A() { } }",
                (
                    Some((1, 11)),
                    "expected token: 'pri\u{ad}vate'; generated < instead",
                ),
            ),
            (
                "class A { pri\u{ad}vate void f() { } }",
                (Some((1, 20)), "did not generate token \"pri\u{ad}vate\""),
            ),
            (
                "class A { pri\u{ad}vate int x, y; }",
                (Some((1, 20)), "did not generate token \"pri\u{ad}vate\""),
            ),
            (
                "class A { pri\u{ad}vate class B { } }",
                (
                    Some((1, 11)),
                    "expected token: 'pri\u{ad}vate'; generated class instead",
                ),
            ),
            (
                "class A { pri\u{ad}vate enum B { } }",
                (
                    Some((1, 11)),
                    "expected token: 'pri\u{ad}vate'; generated enum instead",
                ),
            ),
            (
                "class A { pri\u{ad}vate record B() { } }",
                (
                    Some((1, 11)),
                    "expected token: 'pri\u{ad}vate'; generated record instead",
                ),
            ),
            (
                "class A { pri\u{ad}vate interface B { } }",
                (
                    Some((1, 11)),
                    "expected token: 'pri\u{ad}vate'; generated interface instead",
                ),
            ),
            (
                "class A { pri\u{ad}vate @interface B { } }",
                (
                    Some((1, 11)),
                    "expected token: 'pri\u{ad}vate'; generated @ instead",
                ),
            ),
            (
                "class A { @B pri\u{ad}vate @interface B { } }",
                (
                    Some((1, 12)),
                    "expected token: 'pri\u{ad}vate'; generated @ instead",
                ),
            ),
            (
                "record R() { pub\u{ad}lic R { } }",
                (Some((1, 14)), "expected token: 'R'; generated { instead"),
            ),
            (
                "pub\u{ad}lic void main() { }",
                (Some((1, 9)), "did not generate token \"pub\u{ad}lic\""),
            ),
            (
                "pub\u{ad}lic int x; void main() { }",
                (Some((1, 9)), "did not generate token \"pub\u{ad}lic\""),
            ),
            (
                "interface A { def\u{ad}ault void f() { } }",
                (Some((1, 24)), "did not generate token \"def\u{ad}ault\""),
            ),
            (
                "class A { void f() { fin\u{ad}al class B { } } }",
                (
                    Some((1, 22)),
                    "expected token: 'fin\u{ad}al'; generated class instead",
                ),
            ),
            (
                "class A { @B(x\u{ad} = 1) int x; }",
                (
                    Some((1, 14)),
                    "expected token: 'x\u{ad}'; generated x instead",
                ),
            ),
            (
                "class A { @B\u{ad} int x; }",
                (
                    Some((1, 12)),
                    "expected token: 'B\u{ad}'; generated B instead",
                ),
            ),
            (
                "class A { @a.B\u{ad} int x; }",
                (
                    Some((1, 12)),
                    "expected token: 'B\u{ad}'; generated B instead",
                ),
            ),
            (
                "class A { @a\u{ad}.B int x; }",
                (
                    Some((1, 12)),
                    "expected token: 'a\u{ad}'; generated a instead",
                ),
            ),
            (
                "enum A { X\u{ad} }",
                (
                    Some((1, 1)),
                    "expected token: 'X\u{ad}'; generated X instead",
                ),
            ),
            (
                "enum A { @B X\u{ad}, Y }",
                (
                    Some((1, 11)),
                    "expected token: 'X\u{ad}'; generated X instead",
                ),
            ),
            (
                "class A { Object o = a.b\u{ad}.c.d(); }",
                (
                    Some((1, 22)),
                    "expected token: 'b\u{ad}'; generated b instead",
                ),
            ),
            (
                "class A { Object o = a.b.c.d\u{ad}().e(); }",
                (
                    Some((1, 22)),
                    "expected token: 'd\u{ad}'; generated d instead",
                ),
            ),
            (
                "class A { \\u0070rivate int x; }",
                (Some((1, 24)), "did not generate token \"\\\""),
            ),
            (
                "class A { @B \\u0070rivate int x; }",
                (Some((1, 27)), "did not generate token \"\\\""),
            ),
            (
                "class A { \\u0070rivate static int x; }",
                (Some((1, 31)), "did not generate token \"\\\""),
            ),
            (
                "@A module m\u{ad}.n { requires a\u{ad}; }",
                (
                    Some((1, 11)),
                    "expected token: 'm\u{ad}'; generated m instead",
                ),
            ),
            (
                "module m { exports a\u{ad} to b; }",
                (
                    Some((1, 20)),
                    "expected token: 'a\u{ad}'; generated a instead",
                ),
            ),
            (
                "module m { provides a with b\u{ad}, c; }",
                (
                    Some((1, 28)),
                    "expected token: 'b\u{ad}'; generated b instead",
                ),
            ),
            (
                "module m { uses a.b\u{ad}; }",
                (
                    Some((1, 17)),
                    "expected token: 'b\u{ad}'; generated b instead",
                ),
            ),
            (
                "module m { opens a\u{ad}; }",
                (
                    Some((1, 18)),
                    "expected token: 'a\u{ad}'; generated a instead",
                ),
            ),
            (
                "import module a.b\u{ad};",
                (
                    Some((1, 1)),
                    "expected token: 'b\u{ad}'; generated b instead",
                ),
            ),
            (
                "imp\u{ad}ort module a.b;",
                (
                    Some((1, 1)),
                    "expected token: 'imp\u{ad}ort'; generated import instead",
                ),
            ),
            (
                "; class A\u{ad} { }",
                (
                    Some((1, 1)),
                    "expected token: 'A\u{ad}'; generated A instead",
                ),
            ),
            (
                "class A { int f() { return 1; } @B(f(() -> { })) cla\u{ad}ss C { } }",
                (
                    Some((1, 44)),
                    "expected token: 'cla\u{ad}ss'; generated class instead",
                ),
            ),
            (
                "class A { void f() { try { } fina\u{ad}lly { } } }",
                (
                    Some((1, 26)),
                    "expected token: 'fina\u{ad}lly'; generated finally instead",
                ),
            ),
            (
                "class A { void f() { try { } cat\u{ad}ch (E e) { } } }",
                (
                    Some((1, 30)),
                    "expected token: 'cat\u{ad}ch'; generated catch instead",
                ),
            ),
            (
                "class A { @B(1) List<@C int> x\u{ad}; }",
                (
                    Some((1, 25)),
                    "expected token: 'x\u{ad}'; generated x instead",
                ),
            ),
            (
                "class A { List<@B ?> x\u{ad}; }",
                (
                    Some((1, 19)),
                    "expected token: 'x\u{ad}'; generated x instead",
                ),
            ),
            (
                "class A { List<@B C> x\u{ad}; }",
                (
                    Some((1, 19)),
                    "expected token: 'x\u{ad}'; generated x instead",
                ),
            ),
            (
                "class A { List<@B void> x\u{ad}; }",
                (
                    Some((1, 19)),
                    "expected token: 'x\u{ad}'; generated x instead",
                ),
            ),
            (
                "class A { <T> @B int f\u{ad}() { } }",
                (
                    Some((1, 18)),
                    "expected token: 'f\u{ad}'; generated f instead",
                ),
            ),
            (
                "class A { <T> @B void f\u{ad}() { } }",
                (
                    Some((1, 18)),
                    "expected token: 'f\u{ad}'; generated f instead",
                ),
            ),
            (
                "class A { <T> @B C f\u{ad}() { } }",
                (
                    Some((1, 18)),
                    "expected token: 'f\u{ad}'; generated f instead",
                ),
            ),
            (
                "class A { Object o = new @B C\u{ad}(); }",
                (
                    Some((1, 29)),
                    "expected token: 'C\u{ad}'; generated C instead",
                ),
            ),
            (
                "class A { public static final int x = 1; int x\u{ad}; }",
                (
                    Some((1, 42)),
                    "expected token: 'x\u{ad}'; generated x instead",
                ),
            ),
            (
                "stat\u{ad}ic non-sealed class A { }",
                (
                    Some((1, 1)),
                    "expected token: 'stat\u{ad}ic'; generated class instead",
                ),
            ),
            (
                "stat\u{ad}ic sealed class A permits B { }",
                (
                    Some((1, 1)),
                    "expected token: 'stat\u{ad}ic'; generated class instead",
                ),
            ),
            (
                "non-sealed\u{ad} class A { }",
                (Some((1, 1)), "java.util.NoSuchElementException (...)"),
            ),
            (
                "non-seal\u{ad}ed class A { }",
                (Some((1, 1)), "java.util.NoSuchElementException (...)"),
            ),
            (
                "non-seal\\u0065d class A { }",
                (Some((1, 1)), "java.util.NoSuchElementException (...)"),
            ),
            (
                "non-sealed\u{ad} interface A { }",
                (Some((1, 1)), "java.util.NoSuchElementException (...)"),
            ),
            (
                "non-sealed\u{ad} abstract class A { }",
                (Some((1, 1)), "java.util.NoSuchElementException (...)"),
            ),
            (
                "public non-sealed\u{ad} class A { }",
                (Some((1, 1)), "java.util.NoSuchElementException (...)"),
            ),
            (
                "public @X non-sealed\u{ad} class A { }",
                (Some((1, 9)), "java.util.NoSuchElementException (...)"),
            ),
            (
                "class A { non-sealed\u{ad} class B { } }",
                (Some((1, 11)), "java.util.NoSuchElementException (...)"),
            ),
            (
                "class A { non\\u002dsealed class B { } }",
                (Some((1, 11)), "java.util.NoSuchElementException (...)"),
            ),
            (
                "non\\u002dsealed class A { }",
                (Some((1, 1)), "java.util.NoSuchElementException (...)"),
            ),
            (
                "import org.jspecify.annotations.Nullable; non-sealed\u{ad} @Nullable class A { }",
                (Some((1, 43)), "java.util.NoSuchElementException (...)"),
            ),
            (
                "import org.jspecify.annotations.Nullable; non-sealed\u{ad} @Nullable public class A { }",
                (Some((1, 43)), "java.util.NoSuchElementException (...)"),
            ),
            (
                "import org.jspecify.annotations.Nullable; non-sealed\u{ad} @X @Nullable class A { }",
                (
                    Some((1, 43)),
                    "java.lang.UnsupportedOperationException: ANNOTATION (...)",
                ),
            ),
            (
                "import org.jspecify.annotations.Nullable; non-sealed\u{ad} @Nullable @X class A { }",
                (
                    Some((1, 43)),
                    "java.lang.UnsupportedOperationException: ANNOTATION (...)",
                ),
            ),
            (
                "@X non-sealed\u{ad} class A { }",
                (Some((1, 2)), "java.util.NoSuchElementException (...)"),
            ),
            (
                "non-sealed\u{ad} @X class A { }",
                (
                    Some((1, 1)),
                    "java.lang.UnsupportedOperationException: ANNOTATION (...)",
                ),
            ),
            (
                "non\\u002dsealed @X class A { }",
                (
                    Some((1, 1)),
                    "java.lang.UnsupportedOperationException: ANNOTATION (...)",
                ),
            ),
            (
                "non-sealed\u{ad} public @X class A { }",
                (
                    Some((1, 1)),
                    "java.lang.UnsupportedOperationException: ANNOTATION (...)",
                ),
            ),
            (
                "non\u{ad}-sealed class A { }",
                (
                    Some((1, 1)),
                    "expected token: 'non\u{ad}'; generated class instead",
                ),
            ),
            (
                "non\u{ad}-sealed\u{ad} @X class A { }",
                (Some((1, 14)), "did not generate token \"non\u{ad}\""),
            ),
            (
                "non-sealed class A\u{ad} { }",
                (
                    Some((1, 1)),
                    "expected token: 'A\u{ad}'; generated A instead",
                ),
            ),
            (
                "@A pri\u{ad}vate @B public class A { }",
                (Some((1, 13)), "did not generate token \"pri\u{ad}vate\""),
            ),
            (
                "module m { requires sta\u{ad}tic transitive a; }",
                (Some((1, 40)), "did not generate token \"sta\u{ad}tic\""),
            ),
            (
                "class A { void f(fin\u{ad}al var.B x) { } }",
                (Some((1, 25)), "did not generate token \"fin\u{ad}al\""),
            ),
            (
                "class A { fin\u{ad}al var.B x; }",
                (Some((1, 18)), "did not generate token \"fin\u{ad}al\""),
            ),
            (
                "class A { void f() { fin\u{ad}al var<C> x = 1; } }",
                (Some((1, 29)), "did not generate token \"fin\u{ad}al\""),
            ),
            (
                "class A { Object o = (fin\u{ad}al var<C> x) -> 1; }",
                (Some((1, 30)), "did not generate token \"fin\u{ad}al\""),
            ),
            (
                "class A { Object o = (fin\u{ad}al var.B x) -> 1; }",
                (Some((1, 30)), "did not generate token \"fin\u{ad}al\""),
            ),
            (
                "class A { void f(fin\u{ad}al var<C> x) { } }",
                (Some((1, 25)), "did not generate token \"fin\u{ad}al\""),
            ),
            (
                "class A { fin\u{ad}al var<C> x; }",
                (Some((1, 18)), "did not generate token \"fin\u{ad}al\""),
            ),
            (
                "class A { boolean b = o instanceof B(fin\u{ad}al var.C x); }",
                (
                    Some((1, 38)),
                    "expected token: 'fin\u{ad}al'; generated x instead",
                ),
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { void f() { try (@Nullable var x = y) { } } }",
                (Some((1, 70)), "expected token: 'var'; generated x instead"),
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { void f() { @Nullable var var = 1; } }",
                (Some((1, 65)), "expected token: 'var'; generated = instead"),
            ),
            (
                "pack\u{ad}age p;\nclass A { }",
                (None, "Index -1 out of bounds for length 2 (...)"),
            ),
            (
                "pack\u{ad}age p;\nclass A { }\n",
                (None, "Index -1 out of bounds for length 2 (...)"),
            ),
            (
                "/** a */\npack\u{ad}age p;\n\nclass A { }\n\n",
                (None, "Index -1 out of bounds for length 5 (...)"),
            ),
            (
                "class A { void f() { a.@A() @x.B b\u{ad}(); } }",
                (Some((1, 22)), "java.lang.AssertionError: a.@A @x.B b (...)"),
            ),
            (
                "class A { void f() { a\u{ad}.@A() @x.B b(); } }",
                (Some((1, 22)), "java.lang.AssertionError: a.@A @x.B b (...)"),
            ),
            (
                "class A { 名\u{ad}前 x; }",
                (
                    Some((1, 11)),
                    "expected token: '名\u{ad}前'; generated 名前 instead",
                ),
            ),
            (
                "class A { Object o = (var @A [] var\u{ad}) -> 1; }",
                (
                    Some((1, 28)),
                    "expected token: 'var\u{ad}'; generated var instead",
                ),
            ),
            (
                "class A { Object o = (fin\u{ad}al var @A [] x) -> 1; }",
                (Some((1, 30)), "did not generate token \"fin\u{ad}al\""),
            ),
            (
                "class A { void f() { var @A [] var = 1; } }",
                (Some((1, 11)), "expected token: '@'; generated = instead"),
            ),
            (
                "class A { void f() { var x @A [] = 1; } }",
                (Some((1, 11)), "expected token: '@'; generated = instead"),
            ),
            (
                "class A { void f() { var var @A [] = 1; } }",
                (Some((1, 11)), "expected token: '@'; generated = instead"),
            ),
            (
                "class A { void f() { var va\u{ad}r @A [] = 1; } }",
                (
                    Some((1, 11)),
                    "expected token: 'va\u{ad}r'; generated = instead",
                ),
            ),
            (
                "class A { void f() { fin\u{ad}al var x @A [] = 1; } }",
                (
                    Some((1, 11)),
                    "expected token: 'fin\u{ad}al'; generated x instead",
                ),
            ),
            (
                "class A { void f() { for (var var @A [] : y) { } } }",
                (Some((1, 27)), "expected token: '@'; generated : instead"),
            ),
            (
                "class A { void f() { for (var x @A [] : y) { } } }",
                (Some((1, 27)), "expected token: '@'; generated : instead"),
            ),
            (
                "class A { void f() { for (var @A [] var @B [] : y) { } } }",
                (Some((1, 27)), "expected token: '@'; generated : instead"),
            ),
            (
                "class A { void f() { try (var x @A [] = y) { } } }",
                (Some((1, 22)), "expected token: '@'; generated = instead"),
            ),
            (
                "class A { void f() { try (var @A [] var = y) { } } }",
                (Some((1, 22)), "expected token: '@'; generated = instead"),
            ),
            (
                "class A { Object o = (fin\u{ad}al var x @A []) -> 1; }",
                (Some((1, 30)), "did not generate token \"fin\u{ad}al\""),
            ),
            (
                "class A { Object o = (var va\u{ad}r @A []) -> 1; }",
                (
                    Some((1, 23)),
                    "expected token: 'va\u{ad}r'; generated var instead",
                ),
            ),
            (
                "class A { boolean b = o instanceof B(fin\u{ad}al var @A [] x); }",
                (
                    Some((1, 38)),
                    "expected token: 'fin\u{ad}al'; generated x instead",
                ),
            ),
            (
                "class A { var @A [] var; }",
                (Some((1, 1)), "expected token: '@'; generated } instead"),
            ),
            (
                "class A { fin\u{ad}al var @A [] x; }",
                (
                    Some((1, 1)),
                    "expected token: 'fin\u{ad}al'; generated x instead",
                ),
            ),
            (
                "class A { @X fin\u{ad}al var @A [] var = 1; }",
                (
                    Some((1, 12)),
                    "expected token: 'fin\u{ad}al'; generated var instead",
                ),
            ),
            (
                "class A { void f() { var va\u{ad}r; } }",
                (
                    Some((1, 11)),
                    "expected token: 'va\u{ad}r'; generated } instead",
                ),
            ),
            (
                "class A { void f() { var x @A []; } }",
                (Some((1, 11)), "expected token: '@'; generated } instead"),
            ),
            (
                "class A { void f() { int x\\u003b } }",
                (Some((1, 22)), "expected token: '\\'; generated } instead"),
            ),
            (
                "class A { int x\\u003b }",
                (Some((1, 11)), "expected token: '\\'; generated } instead"),
            ),
            (
                "class A { int x\\u003b int y; }",
                (Some((1, 23)), "did not generate token \"\\\""),
            ),
            (
                "class A { void f() { int x = 1\\u003b g(); } }",
                (Some((1, 38)), "did not generate token \"\\\""),
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { @Nullable var @A [] x; }",
                (Some((1, 54)), "expected token: 'var'; generated x instead"),
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { void f() { @Nullable var va\u{ad}r; } }",
                (
                    Some((1, 65)),
                    "expected token: 'va\u{ad}r'; generated } instead",
                ),
            ),
            (
                "class A { void f() { fin\u{ad}al var x; } }",
                (
                    Some((1, 11)),
                    "expected token: 'fin\u{ad}al'; generated x instead",
                ),
            ),
            (
                "class A { @X fin\u{ad}al var<C> @A [] x; }",
                (Some((1, 21)), "did not generate token \"fin\u{ad}al\""),
            ),
            (
                "class A { void f() { fin\u{ad}al var<C> x @A []; } }",
                (Some((1, 29)), "did not generate token \"fin\u{ad}al\""),
            ),
            (
                "class A { void f() { fin\u{ad}al var.B x @A []; } }",
                (Some((1, 29)), "did not generate token \"fin\u{ad}al\""),
            ),
            (
                "class A { fin\u{ad}al var.B @A [] x; }",
                (Some((1, 18)), "did not generate token \"fin\u{ad}al\""),
            ),
        ];
        for (input, (line_column, message)) in cases {
            let rejection = crate::pipeline::Profile::Gjf.pipeline()(input).err();

            assert_eq!(
                rejection.map(|rejection| (
                    rejection.line_column.map(|at| (at.line, at.column)),
                    rejection.message
                )),
                Some((line_column, message.to_owned())),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_gjf_pipeline_with_requires_words_the_oracle_refuses_then_returns_its_rejection() {
        let cases = [
            (
                "module a { requires transitive; }",
                (
                    Some((1, 21)),
                    "expected token: ';'; generated transitive instead",
                ),
            ),
            (
                "module a { requires transitive.b; }",
                (
                    Some((1, 21)),
                    "expected token: '.'; generated transitive instead",
                ),
            ),
            (
                "module a { requires static transitive; }",
                (
                    Some((1, 28)),
                    "expected token: ';'; generated transitive instead",
                ),
            ),
            (
                "module a { requires transitive transitive; }",
                (
                    Some((1, 32)),
                    "expected token: ';'; generated transitive instead",
                ),
            ),
            (
                "module a { requires transitive static transitive; }",
                (
                    Some((1, 39)),
                    "expected token: ';'; generated transitive instead",
                ),
            ),
            (
                "module a { requires static transitive.b; }",
                (
                    Some((1, 28)),
                    "expected token: '.'; generated transitive instead",
                ),
            ),
            (
                "module a { requires transitive transitive.b; }",
                (
                    Some((1, 32)),
                    "expected token: '.'; generated transitive instead",
                ),
            ),
            (
                "module a { requires static transitive transitive; }",
                (
                    Some((1, 39)),
                    "expected token: ';'; generated transitive instead",
                ),
            ),
            (
                "module a { requires transitive.transitive; }",
                (
                    Some((1, 21)),
                    "expected token: '.'; generated transitive instead",
                ),
            ),
            (
                "module a { requires transitive/* c */; }",
                (
                    Some((1, 21)),
                    "expected token: ';'; generated transitive instead",
                ),
            ),
            (
                "module a { requires /* c */ transitive; }",
                (
                    Some((1, 29)),
                    "expected token: ';'; generated transitive instead",
                ),
            ),
            (
                "module a { requires /* c */ static /* d */ transitive /* e */; }",
                (
                    Some((1, 44)),
                    "expected token: ';'; generated transitive instead",
                ),
            ),
            (
                "module a { requires transitive /* c */ .b; }",
                (
                    Some((1, 21)),
                    "expected token: '.'; generated transitive instead",
                ),
            ),
            (
                "module a { requires transitive // c\n; }",
                (
                    Some((1, 21)),
                    "expected token: ';'; generated transitive instead",
                ),
            ),
            (
                "module a { requires static // c\n transitive.b.c; }",
                (
                    Some((2, 2)),
                    "expected token: '.'; generated transitive instead",
                ),
            ),
            (
                "module a { requires trans\\u0069tive; }",
                (
                    Some((1, 21)),
                    "expected token: 'trans\\u0069tive'; generated transitive instead",
                ),
            ),
            (
                "module a { requires trans\\u0069tive.b; }",
                (
                    Some((1, 21)),
                    "expected token: 'trans\\u0069tive'; generated transitive instead",
                ),
            ),
            (
                "module a { requires static trans\\u0069tive; }",
                (
                    Some((1, 28)),
                    "expected token: 'trans\\u0069tive'; generated transitive instead",
                ),
            ),
            (
                "module a { requires transitive trans\\u0069tive; }",
                (
                    Some((1, 32)),
                    "expected token: 'trans\\u0069tive'; generated transitive instead",
                ),
            ),
            (
                "module a { requires trans\\u0069tive transitive; }",
                (Some((1, 37)), "did not generate token \"trans\\u0069tive\""),
            ),
            (
                "module a { requires trans\\u0069tive b; }",
                (Some((1, 37)), "did not generate token \"trans\\u0069tive\""),
            ),
            (
                "module a { requires trans\\u0069tive static transitive; }",
                (Some((1, 44)), "did not generate token \"trans\\u0069tive\""),
            ),
            (
                "module a { requires trans\u{ad}itive; }",
                (
                    Some((1, 21)),
                    "expected token: 'trans\u{ad}itive'; generated transitive instead",
                ),
            ),
            (
                "module a { requires trans\u{ad}itive.b; }",
                (
                    Some((1, 21)),
                    "expected token: 'trans\u{ad}itive'; generated transitive instead",
                ),
            ),
            (
                "module a { requires static trans\u{ad}itive; }",
                (
                    Some((1, 28)),
                    "expected token: 'trans\u{ad}itive'; generated transitive instead",
                ),
            ),
            (
                "module a { requires transitive trans\u{ad}itive; }",
                (
                    Some((1, 32)),
                    "expected token: 'trans\u{ad}itive'; generated transitive instead",
                ),
            ),
            (
                "module a { requires trans\u{ad}itive transitive; }",
                (Some((1, 33)), "did not generate token \"trans\u{ad}itive\""),
            ),
            (
                "module a { requires trans\u{ad}itive b; }",
                (Some((1, 33)), "did not generate token \"trans\u{ad}itive\""),
            ),
            (
                "module a { requires sta\\u0074ic transitive; }",
                (Some((1, 33)), "did not generate token \"sta\\u0074ic\""),
            ),
            (
                "module a { requires sta\\u0074ic transitive b; }",
                (Some((1, 44)), "did not generate token \"sta\\u0074ic\""),
            ),
            (
                "module a { requires sta\u{ad}tic transitive; }",
                (Some((1, 29)), "did not generate token \"sta\u{ad}tic\""),
            ),
            (
                "module a { requires sta\u{ad}tic b; }",
                (Some((1, 29)), "did not generate token \"sta\u{ad}tic\""),
            ),
            (
                "module a { requires transitive sta\\u0074ic b; }",
                (Some((1, 44)), "did not generate token \"sta\\u0074ic\""),
            ),
            (
                "module a { requires transitive sta\\u0074ic transitive; }",
                (Some((1, 44)), "did not generate token \"sta\\u0074ic\""),
            ),
            (
                "module a { requires transitive.trans\\u0069tive; }",
                (
                    Some((1, 21)),
                    "expected token: '.'; generated transitive instead",
                ),
            ),
            (
                "module a { requires transitive.trans\u{ad}itive; }",
                (
                    Some((1, 21)),
                    "expected token: '.'; generated transitive instead",
                ),
            ),
            (
                "module a { requires b; requires transitive; }",
                (
                    Some((1, 33)),
                    "expected token: ';'; generated transitive instead",
                ),
            ),
            (
                "open module transitive { requires\n    transitive;\n}",
                (
                    Some((2, 5)),
                    "expected token: ';'; generated transitive instead",
                ),
            ),
            (
                "import java.util.List; module a { exports a; requires transitive; }",
                (
                    Some((1, 55)),
                    "expected token: ';'; generated transitive instead",
                ),
            ),
        ];
        for (input, (line_column, message)) in cases {
            let rejection = crate::pipeline::Profile::Gjf.pipeline()(input).err();

            assert_eq!(
                rejection.map(|rejection| (
                    rejection.line_column.map(|at| (at.line, at.column)),
                    rejection.message
                )),
                Some((line_column, message.to_owned())),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_gjf_pipeline_with_a_name_the_oracle_may_take_for_a_modifier_then_returns_its_answer() {
        let cases = [
            (
                "sealed sealed() { }",
                Err((Some((1, 1)), "expected token: ')'; generated ( instead")),
            ),
            (
                "sealed sealed(int x) { }",
                Err((Some((1, 1)), "expected token: 'int'; generated ( instead")),
            ),
            (
                "sealed sealed(A this) { }",
                Err((Some((1, 1)), "expected token: 'A'; generated ( instead")),
            ),
            (
                "sealed sealed(A this, int y) { }",
                Err((Some((1, 1)), "expected token: 'A'; generated ( instead")),
            ),
            ("sealed() { }", Ok("sealed() {}\n")),
            ("public sealed() { }", Ok("public sealed() {}\n")),
            ("static sealed(int x) { }", Ok("static sealed(int x) {}\n")),
            ("public int sealed() { }", Ok("public int sealed() {}\n")),
            (
                "sealed sealed();",
                Err((Some((1, 1)), "expected token: ')'; generated ( instead")),
            ),
            (
                "sealed sealed() throws E { }",
                Err((Some((1, 1)), "expected token: ')'; generated ( instead")),
            ),
            (
                "sealed sealed.B x;",
                Err((
                    Some((1, 8)),
                    "expected token: '.'; generated sealed instead",
                )),
            ),
            (
                "sealed public sealed() { }",
                Err((Some((1, 1)), "expected token: ')'; generated ( instead")),
            ),
            (
                "sealed public sealed(int x) { }",
                Err((Some((1, 1)), "expected token: 'int'; generated ( instead")),
            ),
            (
                "sealed static sealed() { }",
                Err((Some((1, 1)), "expected token: ')'; generated ( instead")),
            ),
            (
                "sealed final int sealed = 1;",
                Ok("sealed final int sealed = 1;\n"),
            ),
            (
                "public sealed sealed() { }",
                Err((Some((1, 1)), "expected token: ')'; generated ( instead")),
            ),
            (
                "@X sealed sealed() { }",
                Err((Some((1, 2)), "expected token: ')'; generated ( instead")),
            ),
            (
                "sealed @X sealed() { }",
                Err((Some((1, 9)), "expected token: ')'; generated ( instead")),
            ),
            (
                "sealed @X public sealed() { }",
                Err((Some((1, 9)), "expected token: ')'; generated ( instead")),
            ),
            (
                "sealed public @X sealed() { }",
                Err((Some((1, 16)), "expected token: ')'; generated ( instead")),
            ),
            (
                "@X @Y sealed public sealed() { }",
                Err((Some((1, 5)), "expected token: ')'; generated ( instead")),
            ),
            (
                "sealed public <T> sealed() { }",
                Ok("public sealed<T> sealed() {}\n"),
            ),
            ("sealed <T> sealed() { }", Ok("sealed<T> sealed() {}\n")),
            (
                "sealed /* c */ sealed() { }",
                Err((Some((1, 1)), "expected token: ')'; generated ( instead")),
            ),
            (
                "sealed // c\n sealed() { }",
                Err((Some((1, 1)), "expected token: ')'; generated ( instead")),
            ),
            (
                "sealed\n\nsealed() { }",
                Err((Some((1, 1)), "expected token: ')'; generated ( instead")),
            ),
            (
                "/** d */ sealed sealed() { }",
                Err((Some((1, 10)), "expected token: ')'; generated ( instead")),
            ),
            (
                "sealed sealed /* c */ () { }",
                Err((Some((1, 1)), "expected token: ')'; generated ( instead")),
            ),
            (
                "sealed sealed(@X int x) { }",
                Err((Some((1, 1)), "expected token: '@'; generated ( instead")),
            ),
            (
                "sealed sealed(final int x) { }",
                Err((Some((1, 1)), "expected token: 'final'; generated ( instead")),
            ),
            (
                "sealed sealed(int x, int y) { }",
                Err((Some((1, 1)), "expected token: 'int'; generated ( instead")),
            ),
            (
                "sealed sealed() { } void main() { }",
                Err((Some((1, 1)), "expected token: ')'; generated ( instead")),
            ),
            (
                "sealed sealed() { } class A { }",
                Err((Some((1, 1)), "expected token: ')'; generated ( instead")),
            ),
            (
                "int x; sealed sealed() { }",
                Err((Some((1, 8)), "expected token: ')'; generated ( instead")),
            ),
            ("non() { }", Ok("non() {}\n")),
            (
                "non-sealed static @X non x;",
                Err((Some((1, 20)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "record non(int x) { non-sealed public @X non { } }",
                Err((Some((1, 40)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "class A { non-sealed final non x; }",
                Err((Some((1, 1)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "class A { public non-sealed final non x; }",
                Err((Some((1, 1)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "class A { @X non-sealed final non x; }",
                Err((Some((1, 12)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "class A { non-sealed final @X non x; }",
                Err((Some((1, 29)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "class A { non-sealed @X final non x; }",
                Err((Some((1, 23)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "class A { non-sealed @X non x; }",
                Err((Some((1, 23)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "class A { non-sealed @Nullable non x; }",
                Err((Some((1, 23)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "class A { non-sealed @X() non x; }",
                Err((Some((1, 23)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "class A { non-sealed @X non() { } }",
                Err((Some((1, 23)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "class A { sealed @X non x; }",
                Ok("class A {\n  sealed @X non x;\n}\n"),
            ),
            (
                "class A { sealed @X int sealed; }",
                Ok("class A {\n  sealed @X int sealed;\n}\n"),
            ),
            (
                "class A { sealed @Nullable int x; }",
                Ok("class A {\n  sealed @Nullable int x;\n}\n"),
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { non-sealed @Nullable non x; }",
                Err((Some((1, 65)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { non-sealed @Nullable non f() { } }",
                Err((Some((1, 65)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { non-sealed @Nullable non x, y; }",
                Err((Some((1, 65)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { non-sealed @Nullable int x; }",
                Ok(
                    "import org.jspecify.annotations.Nullable;\n\nclass A {\n  non-sealed @Nullable int x;\n}\n",
                ),
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { non-sealed @X @Nullable non x; }",
                Err((Some((1, 68)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { non-sealed @Nullable @X non x; }",
                Err((Some((1, 75)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { non-sealed @Nullable <T> non f() { } }",
                Ok(
                    "import org.jspecify.annotations.Nullable;\n\nclass A {\n  non-sealed @Nullable <T> non f() {}\n}\n",
                ),
            ),
            (
                "import org.jspecify.annotations.Nullable; sealed @Nullable sealed() { }",
                Err((Some((1, 51)), "expected token: ')'; generated ( instead")),
            ),
            (
                "import org.jspecify.annotations.Nullable; sealed @Nullable sealed(int x) { }",
                Err((Some((1, 51)), "expected token: 'int'; generated ( instead")),
            ),
            (
                "import org.jspecify.annotations.Nullable; sealed public @Nullable sealed() { }",
                Err((Some((1, 58)), "expected token: ')'; generated ( instead")),
            ),
            (
                "import org.jspecify.annotations.Nullable; sealed @Nullable B() { }",
                Ok("import org.jspecify.annotations.Nullable;\n\nsealed\n@Nullable\nB() {}\n"),
            ),
            (
                "import org.jspecify.annotations.Nullable; @Nullable sealed sealed() { }",
                Err((Some((1, 44)), "expected token: ')'; generated ( instead")),
            ),
            (
                "class A { void f() { final non x; } }",
                Ok("class A {\n  void f() {\n    final non x;\n  }\n}\n"),
            ),
            (
                "class A { void f(final non x) { } }",
                Ok("class A {\n  void f(final non x) {}\n}\n"),
            ),
            (
                "class A { final non x; }",
                Ok("class A {\n  final non x;\n}\n"),
            ),
            (
                "class A { Object o = new B() { non-sealed final non x; }; }",
                Err((Some((1, 26)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "class A { non-sealed final non /* c */ x; }",
                Err((Some((1, 1)), "java.util.NoSuchElementException (...)")),
            ),
            ("non-sealed class non { }", Ok("non-sealed class non {}\n")),
            (
                "sealed seal\u{ad}ed() { }",
                Ok("sealed seal\u{ad}ed() {}\n"),
            ),
            (
                "sealed public seal\u{ad}ed() { }",
                Ok("public sealed seal\u{ad}ed() {}\n"),
            ),
            (
                "sealed pub\u{ad}lic sealed() { }",
                Err((Some((1, 1)), "expected token: ')'; generated ( instead")),
            ),
            (
                "sealed public seal\u{ad}ed(int x) { }",
                Ok("public sealed seal\u{ad}ed(int x) {}\n"),
            ),
            (
                "sealed s\\u0065aled() { }",
                Ok("sealed s\\u0065aled() {}\n"),
            ),
            (
                "sealed B() { }",
                Err((Some((1, 1)), "'sealed' is not allowed here")),
            ),
            (
                "class A { sealed sealed() { } }",
                Err((Some((1, 18)), "'sealed' is not allowed here")),
            ),
            (
                "class A { sealed static { } }",
                Err((Some((1, 18)), "'sealed' is not allowed here")),
            ),
            (
                "class A { default sealed static { } }",
                Err((Some((1, 26)), "'sealed' is not allowed here")),
            ),
            (
                "class A { non-sealed static { } }",
                Err((Some((1, 21)), "<identifier> expected")),
            ),
            (
                "class A { sealed non-sealed static { } }",
                Err((Some((1, 28)), "<identifier> expected")),
            ),
            (
                "class non { non-sealed static { } }",
                Err((Some((1, 23)), "<identifier> expected")),
            ),
            (
                "class A { non-sealed { } }",
                Err((Some((1, 14)), "<identifier> expected")),
            ),
            (
                "non-sealed sealed() { }",
                Err((
                    Some((1, 8)),
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "sealed non-sealed() { }",
                Err((
                    Some((1, 8)),
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "sealed sealed sealed() { }",
                Err((Some((1, 8)), "repeated modifier")),
            ),
            (
                "class A { non-sealed fin\u{ad}al non x; }",
                Err((Some((1, 29)), "did not generate token \"fin\u{ad}al\"")),
            ),
            (
                "sealed s\\u0065aled(int x) { }",
                Ok("sealed s\\u0065aled(int x) {}\n"),
            ),
            (
                "s\\u0065aled sealed() { }",
                Err((
                    Some((1, 1)),
                    "expected token: 'sealed'; generated ( instead",
                )),
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { non-sealed fin\u{ad}al @Nullable non x; }",
                Err((Some((1, 71)), "did not generate token \"fin\u{ad}al\"")),
            ),
            (
                "class A { non-sealed final non non; }",
                Err((Some((1, 1)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "class A { non-sealed @X sealed.B x; }",
                Err((
                    Some((1, 25)),
                    "expected token: '.'; generated sealed instead",
                )),
            ),
            (
                "class A { sealed final sealed.B x; }",
                Err((Some((1, 18)), "repeated modifier")),
            ),
            (
                "class A { sealed final non x; }",
                Ok("class A {\n  sealed final non x;\n}\n"),
            ),
            (
                "class A { non-sealed @X(1) non x; }",
                Err((Some((1, 25)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "class A { non-sealed final int non; }",
                Ok("class A {\n  non-sealed final int non;\n}\n"),
            ),
            (
                "class A { non-sealed @X(1)non x; }",
                Err((Some((1, 25)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "sealed @X(1)sealed() { }",
                Err((Some((1, 11)), "expected token: ')'; generated ( instead")),
            ),
        ];
        for (input, expected) in cases {
            let answer = crate::pipeline::Profile::Gjf.pipeline()(input).map_err(|rejection| {
                (
                    rejection.line_column.map(|at| (at.line, at.column)),
                    rejection.message,
                )
            });

            assert_eq!(
                answer
                    .as_ref()
                    .map(|output| output.as_ref())
                    .map_err(|(at, message)| (*at, message.as_str())),
                expected,
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_gjf_pipeline_with_modifiers_before_an_initializer_then_returns_the_oracle_answer() {
        let cases = [
            (
                "class A { default { } }",
                Err((
                    Some((1, 11)),
                    "expected token: 'default'; generated { instead",
                )),
            ),
            (
                "class A { default { int x = 1; } }",
                Err((
                    Some((1, 11)),
                    "expected token: 'default'; generated { instead",
                )),
            ),
            (
                "enum E { ; default { } }",
                Err((
                    Some((1, 12)),
                    "expected token: 'default'; generated { instead",
                )),
            ),
            (
                "enum E { A { default { } } }",
                Err((
                    Some((1, 14)),
                    "expected token: 'default'; generated { instead",
                )),
            ),
            (
                "class A { Object o = new B() { default { } }; }",
                Err((
                    Some((1, 32)),
                    "expected token: 'default'; generated { instead",
                )),
            ),
            (
                "class A { void f() { class B { default { } } } }",
                Err((
                    Some((1, 32)),
                    "expected token: 'default'; generated { instead",
                )),
            ),
            (
                "class A { default static { } }",
                Err((
                    Some((1, 11)),
                    "expected token: 'default'; generated static instead",
                )),
            ),
            (
                "class A { static default { } }",
                Err((
                    Some((1, 11)),
                    "expected token: 'default'; generated static instead",
                )),
            ),
            (
                "record R(int a) { default static { } }",
                Err((
                    Some((1, 19)),
                    "expected token: 'default'; generated static instead",
                )),
            ),
            (
                "class A { default /** @deprecated */ { } }",
                Err((
                    Some((1, 11)),
                    "expected token: 'default'; generated { instead",
                )),
            ),
            (
                "class A { /** d */ default { } }",
                Err((
                    Some((1, 20)),
                    "expected token: 'default'; generated { instead",
                )),
            ),
            (
                "class A { static /* c */ default /* d */ { } }",
                Err((
                    Some((1, 11)),
                    "expected token: 'default'; generated static instead",
                )),
            ),
            (
                "class A { ; default { } }",
                Err((
                    Some((1, 10)),
                    "expected token: 'default'; generated { instead",
                )),
            ),
            (
                "class A { { } default { } }",
                Err((
                    Some((1, 15)),
                    "expected token: 'default'; generated { instead",
                )),
            ),
            (
                "class A {\n\n  default\n\n  {\n  }\n}",
                Err((
                    Some((3, 3)),
                    "expected token: 'default'; generated { instead",
                )),
            ),
            (
                "class A { static { } }",
                Ok("class A {\n  static {\n  }\n}\n"),
            ),
            (
                "class A { static /* c */ { } }",
                Ok("class A {\n  static /* c */ {\n  }\n}\n"),
            ),
            (
                "class A { int x; static { int y; } { } }",
                Ok("class A {\n  int x;\n\n  static {\n    int y;\n  }\n\n  {\n  }\n}\n"),
            ),
        ];
        for (input, expected) in cases {
            let answer = crate::pipeline::Profile::Gjf.pipeline()(input).map_err(|rejection| {
                (
                    rejection.line_column.map(|at| (at.line, at.column)),
                    rejection.message,
                )
            });

            assert_eq!(
                answer
                    .as_ref()
                    .map(|output| output.as_ref())
                    .map_err(|(at, message)| (*at, message.as_str())),
                expected,
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_gjf_pipeline_with_brackets_behind_a_variable_name_then_returns_the_oracle_answer() {
        let cases = [
            (
                "class A { void f() { try (A x @D [] = y) { } } }",
                Err((
                    Some((1, 27)),
                    "com.google.common.base.VerifyException (...)",
                )),
            ),
            (
                "class A { void f() { try (final A x @D [] = y) { } } }",
                Err((
                    Some((1, 33)),
                    "com.google.common.base.VerifyException (...)",
                )),
            ),
            (
                "class A { void f() { try (A @B [] x @D [] = y) { } } }",
                Err((
                    Some((1, 30)),
                    "com.google.common.base.VerifyException (...)",
                )),
            ),
            (
                "class A { void f() { try (A x [] @D [] = y) { } } }",
                Err((
                    Some((1, 27)),
                    "com.google.common.base.VerifyException (...)",
                )),
            ),
            (
                "class A { void f() { try (A x @D [] [] = y) { } } }",
                Err((
                    Some((1, 27)),
                    "com.google.common.base.VerifyException (...)",
                )),
            ),
            (
                "class A { void f() { try (A x @D [] = y; A z = y) { } } }",
                Err((
                    Some((1, 27)),
                    "com.google.common.base.VerifyException (...)",
                )),
            ),
            (
                "class A { void f() { try (A x = y; A z @D [] = y) { } } }",
                Err((
                    Some((1, 36)),
                    "com.google.common.base.VerifyException (...)",
                )),
            ),
            (
                "class A { void f() { try (A @B [] @C [] x @D [] @E [] = y) { } } }",
                Err((
                    Some((1, 36)),
                    "com.google.common.base.VerifyException (...)",
                )),
            ),
            (
                "class A { void f() { try (a.b.C x @D [] = y) { } } }",
                Err((
                    Some((1, 27)),
                    "com.google.common.base.VerifyException (...)",
                )),
            ),
            (
                "class A { void f() { try (A<B> x @D [] = y) { } } }",
                Err((
                    Some((1, 29)),
                    "com.google.common.base.VerifyException (...)",
                )),
            ),
            (
                "class A { void f() { try (var x @D [] = y) { } } }",
                Err((Some((1, 22)), "expected token: '@'; generated = instead")),
            ),
            (
                "class A { void f() { try (A x [] = y) { } } }",
                Ok("class A {\n  void f() {\n    try (A x[] = y) {}\n  }\n}\n"),
            ),
            (
                "class A { void f() { try (A @B [] x = y) { } } }",
                Ok("class A {\n  void f() {\n    try (A @B [] x = y) {}\n  }\n}\n"),
            ),
            (
                "class A { void f() { try (A @B [] x [] = y) { } } }",
                Ok("class A {\n  void f() {\n    try (A @B [] x[] = y) {}\n  }\n}\n"),
            ),
            (
                "class A { void f() { A x @D [] = y; } }",
                Ok("class A {\n  void f() {\n    A x @D [] = y;\n  }\n}\n"),
            ),
            (
                "class A { void f() { for (A x @D [] : y) { } } }",
                Ok("class A {\n  void f() {\n    for (A x @D [] : y) {}\n  }\n}\n"),
            ),
            (
                "class A { void f() { for (A x @D [] = y; ; ) { } } }",
                Ok("class A {\n  void f() {\n    for (A x @D [] = y; ; ) {}\n  }\n}\n"),
            ),
            (
                "class A { void f() { try { } catch (A x @D []) { } } }",
                Ok(
                    "class A {\n  void f() {\n    try {\n    } catch (A x @D []) {\n    }\n  }\n}\n",
                ),
            ),
            (
                "class A { void f() { for (var a @X [] = y; ; ) { } } }",
                Err((Some((1, 22)), "expected token: '@'; generated = instead")),
            ),
        ];
        for (input, expected) in cases {
            let answer = crate::pipeline::Profile::Gjf.pipeline()(input).map_err(|rejection| {
                (
                    rejection.line_column.map(|at| (at.line, at.column)),
                    rejection.message,
                )
            });

            assert_eq!(
                answer
                    .as_ref()
                    .map(|output| output.as_ref())
                    .map_err(|(at, message)| (*at, message.as_str())),
                expected,
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_gjf_pipeline_with_brackets_in_a_catch_parameter_then_returns_the_oracle_answer() {
        let cases = [
            (
                "class A { void f() { try { } catch (E | F b[]) { } } }",
                Err((
                    Some((1, 37)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { void f() { try { } catch (final E | F b[][]) { } } }",
                Err((
                    Some((1, 37)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { void f() { try { } catch (E | F b @X []) { } } }",
                Err((
                    Some((1, 37)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { void f() { try { } catch (E b[]) { } } }",
                Ok("class A {\n  void f() {\n    try {\n    } catch (E b[]) {\n    }\n  }\n}\n"),
            ),
            (
                "class A { void f() { try { } catch (E | F b) { } } }",
                Ok("class A {\n  void f() {\n    try {\n    } catch (E | F b) {\n    }\n  }\n}\n"),
            ),
            (
                "class A { void f() { try { } catch (E b @X []) { } } }",
                Ok(
                    "class A {\n  void f() {\n    try {\n    } catch (E b @X []) {\n    }\n  }\n}\n",
                ),
            ),
            (
                "class A { void f() { try { } catch (E @Y [] b @X []) { } } }",
                Ok(
                    "class A {\n  void f() {\n    try {\n    } catch (E @Y [] b @X []) {\n    }\n  }\n}\n",
                ),
            ),
            (
                "class A { void f() { try { } catch (E [] b) { } } }",
                Ok("class A {\n  void f() {\n    try {\n    } catch (E[] b) {\n    }\n  }\n}\n"),
            ),
            (
                "class A { void f() { try { } catch (E [] | F b) { } } }",
                Ok(
                    "class A {\n  void f() {\n    try {\n    } catch (E[] | F b) {\n    }\n  }\n}\n",
                ),
            ),
            (
                "class A { void f() { try { } catch (E [] | F b[]) { } } }",
                Err((
                    Some((1, 37)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { void f() { try { } catch (E | F [] b) { } } }",
                Ok(
                    "class A {\n  void f() {\n    try {\n    } catch (E | F[] b) {\n    }\n  }\n}\n",
                ),
            ),
            (
                "class A { void f() { try { } catch (E | F [] b[]) { } } }",
                Err((
                    Some((1, 37)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { void f() { try { } catch (E | F | G b[]) { } } }",
                Err((
                    Some((1, 37)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { void f() { try { } catch (E | F | G b) { } } }",
                Ok(
                    "class A {\n  void f() {\n    try {\n    } catch (E | F | G b) {\n    }\n  }\n}\n",
                ),
            ),
            (
                "class A { void f() { try { } catch (@X E | F b[]) { } } }",
                Err((
                    Some((1, 38)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { void f() { try { } catch (final @X E | F b[]) { } } }",
                Err((
                    Some((1, 44)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { void f() { try { } catch (@X final @Y(1) E | F b[]) { } } }",
                Err((
                    Some((1, 49)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { void f() { try { } catch (E | F b /* c */ []) { } } }",
                Err((
                    Some((1, 37)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { void f() { try { } catch (E | F b[ /* c */ ]) { } } }",
                Err((
                    Some((1, 37)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { void f() { try { } catch (/* c */ E | F b[]) { } } }",
                Err((
                    Some((1, 45)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { void f() { try { } catch (E |\n F b // c\n []) { } } }",
                Err((
                    Some((1, 37)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { void f() { try { } catch (E c) { } catch (F | G b[]) { } } }",
                Err((
                    Some((1, 53)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { void f() { try { } catch (E | H c[]) { } catch (F | G b[]) { } } }",
                Err((
                    Some((1, 37)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { void f() { try { int @X x; } catch (E | F b[]) { } } }",
                Err((Some((1, 32)), "illegal start of expression")),
            ),
            (
                "class A { void f() { try { } catch (E | F b[]) { } } void g() { try (int x @X [] = y) { } } }",
                Err((
                    Some((1, 37)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { void f() { try (int x @X [] = y) { } } void g() { try { } catch (E | F b[]) { } } }",
                Err((
                    Some((1, 27)),
                    "com.google.common.base.VerifyException (...)",
                )),
            ),
            (
                "class A { void f() { try { try { } catch (E | F b[]) { } } finally { } } }",
                Err((
                    Some((1, 43)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { void f() { try { } catch (E b) { try { } catch (E | F b[]) { } } } }",
                Err((
                    Some((1, 59)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { Runnable r = () -> { try { } catch (E | F b[]) { } }; }",
                Err((
                    Some((1, 47)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { { try { } catch (E | F b[]) { } } }",
                Err((
                    Some((1, 28)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { static { try { } catch (E | F b[]) { } } }",
                Err((
                    Some((1, 35)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "void f() { try { } catch (E | F b[]) { } }",
                Err((
                    Some((1, 27)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { void f() { try { } catch (var | F b[]) { } } }",
                Err((Some((1, 37)), "'var' is not allowed here")),
            ),
            (
                "class A { void f() { try { } catch (@X var | F b[]) { } } }",
                Err((Some((1, 40)), "'var' is not allowed here")),
            ),
            (
                "class A { void f() { try { } catch (var | F var[]) { } } }",
                Err((Some((1, 37)), "'var' is not allowed here")),
            ),
            (
                "class A { void f() { try { } catch (var.x | F b[]) { } } }",
                Err((Some((1, 37)), "expected token: '.'; generated b instead")),
            ),
            (
                "class A { void f() { try { } catch (E | var b[]) { } } }",
                Err((Some((1, 41)), "'var' is not allowed here")),
            ),
            (
                "class A { void f() { try { } catch (var | F b) { } } }",
                Err((Some((1, 37)), "'var' is not allowed here")),
            ),
            (
                "class A { void f() { try { } catch (var b[]) { } } }",
                Err((Some((1, 37)), "'var' is not allowed here")),
            ),
            (
                "class A { void f() { try { } catch (void | F b[]) { } } }",
                Err((
                    Some((1, 37)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { void f() { try { } catch (E | F _[]) { } } }",
                Err((
                    Some((1, 43)),
                    "the underscore keyword '_' is not allowed to be followed by brackets",
                )),
            ),
            (
                "class A { void f() { try { } catch (E | F this[]) { } } }",
                Err((
                    Some((1, 43)),
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "class A { void f() { try { } catch (E | F b[] c) { } } }",
                Err((Some((1, 46)), "')' expected")),
            ),
            (
                "class A { void f() { try { } catch (a.@X E | F b[]) { } } }",
                Err((
                    Some((1, 37)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { void f() { try { } catch (E<F> | F b[]) { } } }",
                Err((
                    Some((1, 37)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
            (
                "class A { void f() { try { } catch (var.x | F var[]) { } } }",
                Err((
                    Some((1, 37)),
                    "java.lang.IllegalStateException: expected manual descent into union types (...)",
                )),
            ),
        ];
        for (input, expected) in cases {
            let answer = crate::pipeline::Profile::Gjf.pipeline()(input).map_err(|rejection| {
                (
                    rejection.line_column.map(|at| (at.line, at.column)),
                    rejection.message,
                )
            });

            assert_eq!(
                answer
                    .as_ref()
                    .map(|output| output.as_ref())
                    .map_err(|(at, message)| (*at, message.as_str())),
                expected,
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_gjf_pipeline_with_a_word_the_oracle_writes_from_the_source_then_returns_its_output() {
        let cases = [
            (
                "class A { boolean b = tr\\u00adue; }",
                "class A {\n  boolean b = tr\\u00adue;\n}\n",
            ),
            (
                "class A { @X B\u{ad}() { } }",
                "class A {\n  @X\n  B\u{ad}() {}\n}\n",
            ),
            (
                "class A { boolean b = true\u{ad}; }",
                "class A {\n  boolean b = true\u{ad};\n}\n",
            ),
            (
                "class A { static pri\\u0076ate int x; }",
                "class A {\n  private static int x;\n}\n",
            ),
            (
                "class A { static pri\u{ad}vate int x; }",
                "class A {\n  private static int x;\n}\n",
            ),
            (
                "class A { stat\u{ad}ic pri\u{ad}vate int x; }",
                "class A {\n  private static int x;\n}\n",
            ),
            (
                "non-sealed pub\u{ad}lic class A { }",
                "public non-sealed class A {}\n",
            ),
            (
                "class A { @X A\\u0041() { } }",
                "class A {\n  @X\n  A\\u0041() {}\n}\n",
            ),
            (
                "class A { @X A\u{ad}() { } }",
                "class A {\n  @X\n  A\u{ad}() {}\n}\n",
            ),
            (
                "class A { A\u{ad}() { } }",
                "class A {\n  A\u{ad}() {}\n}\n",
            ),
            (
                "record R(int x) { R\u{ad} { } }",
                "record R(int x) {\n  R\u{ad} {}\n}\n",
            ),
            (
                "class A { boolean b = t\\u0072ue; }",
                "class A {\n  boolean b = t\\u0072ue;\n}\n",
            ),
            (
                "class A { boolean b = tr\u{ad}ue; Object c = nu\u{ad}ll; boolean d = fal\u{ad}se; }",
                "class A {\n  boolean b = tr\u{ad}ue;\n  Object c = nu\u{ad}ll;\n  boolean d = fal\u{ad}se;\n}\n",
            ),
            (
                "class A { @B(tr\u{ad}ue) int x; }",
                "class A {\n  @B(tr\u{ad}ue)\n  int x;\n}\n",
            ),
            (
                "class A { /** {@link B\u{ad}} */ int x; /* tr\u{ad}ue */ int y; }",
                "class A {\n  /** {@link B\u{ad}} */\n  int x; /* tr\u{ad}ue */\n\n  int y;\n}\n",
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { void f() { @Nullable String x = 1; } }",
                "import org.jspecify.annotations.Nullable;\n\nclass A {\n  void f() {\n    @Nullable String x = 1;\n  }\n}\n",
            ),
            (
                "class A { boolean b = o instanceof B(var var); }",
                "class A {\n  boolean b = o instanceof B(var var);\n}\n",
            ),
            (
                "class A { boolean b = o instanceof B(var _); }",
                "class A {\n  boolean b = o instanceof B(var _);\n}\n",
            ),
            (
                "class A { Object o = (var var) -> 1; }",
                "class A {\n  Object o = (var var) -> 1;\n}\n",
            ),
            (
                "class A { void f() { for (var var : y) { } } }",
                "class A {\n  void f() {\n    for (var var : y) {}\n  }\n}\n",
            ),
            (
                "class A { void f() { try (var var = y) { } } }",
                "class A {\n  void f() {\n    try (var var = y) {}\n  }\n}\n",
            ),
            (
                "non-sealed stat\u{ad}ic class A { }",
                "static non-sealed class A {}\n",
            ),
            (
                "class A { void f() { var.B var = 1; } }",
                "class A {\n  void f() {\n    var.B var = 1;\n  }\n}\n",
            ),
            (
                "class A { void f(var.B var) { } }",
                "class A {\n  void f(var.B var) {}\n}\n",
            ),
            ("class A { var.B var; }", "class A {\n  var.B var;\n}\n"),
            (
                "class A { Object o = (var.B var) -> 1; }",
                "class A {\n  Object o = (var.B var) -> 1;\n}\n",
            ),
            (
                "class A { Object o = (var @B ... var) -> 1; }",
                "class A {\n  Object o = (var @B ... var) -> 1;\n}\n",
            ),
            (
                "class A { Object o = (int y, var @B ... var) -> 1; }",
                "class A {\n  Object o = (int y, var @B ... var) -> 1;\n}\n",
            ),
            (
                "class A { Object o = (final var @B ... var) -> 1; }",
                "class A {\n  Object o = (final var @B ... var) -> 1;\n}\n",
            ),
            (
                "class A { Object o = (@C var @B ... var) -> 1; }",
                "class A {\n  Object o = (@C var @B ... var) -> 1;\n}\n",
            ),
            (
                "class A { Object o = (var @B @C ... var) -> 1; }",
                "class A {\n  Object o = (var @B @C ... var) -> 1;\n}\n",
            ),
            (
                "class A { Object o = (var[] @B ... var) -> 1; }",
                "class A {\n  Object o = (var[] @B ... var) -> 1;\n}\n",
            ),
            (
                "class A { Object o = (var<C> var) -> 1; }",
                "class A {\n  Object o = (var<C> var) -> 1;\n}\n",
            ),
            (
                "class A { void f() { var<C> var = 1; } }",
                "class A {\n  void f() {\n    var<C> var = 1;\n  }\n}\n",
            ),
            (
                "class A { void f() { try (var<C> var = 1) { } } }",
                "class A {\n  void f() {\n    try (var<C> var = 1) {}\n  }\n}\n",
            ),
            (
                "class A { boolean b = o instanceof var.B var; }",
                "class A {\n  boolean b = o instanceof var.B var;\n}\n",
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { void f() { @Nullable var.B x = 1; } }",
                "import org.jspecify.annotations.Nullable;\n\nclass A {\n  void f() {\n    @Nullable var.B x = 1;\n  }\n}\n",
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { void f() { @Nullable var<B> x = 1; } }",
                "import org.jspecify.annotations.Nullable;\n\nclass A {\n  void f() {\n    @Nullable var<B> x = 1;\n  }\n}\n",
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { void f(@Nullable var.B x) { } }",
                "import org.jspecify.annotations.Nullable;\n\nclass A {\n  void f(@Nullable var.B x) {}\n}\n",
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { @Nullable var.B x; }",
                "import org.jspecify.annotations.Nullable;\n\nclass A {\n  @Nullable var.B x;\n}\n",
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { Object o = (@Nullable var.B x) -> 1; }",
                "import org.jspecify.annotations.Nullable;\n\nclass A {\n  Object o = (@Nullable var.B x) -> 1;\n}\n",
            ),
            (
                "import org.jspecify.annotations.Nullable; class A { void f() { @Nullable final var x = 1; } }",
                "import org.jspecify.annotations.Nullable;\n\nclass A {\n  void f() {\n    @Nullable final var x = 1;\n  }\n}\n",
            ),
            ("class A { 名前 x; }", "class A {\n  名前 x;\n}\n"),
            (
                "class A { Object o = (var [] @A [] var) -> 1; }",
                "class A {\n  Object o = (var[] @A [] var) -> 1;\n}\n",
            ),
            (
                "class A { Object o = (var @A [] var) -> 1; }",
                "class A {\n  Object o = (var @A [] var) -> 1;\n}\n",
            ),
            (
                "class A { Object o = (var x @A []) -> 1; }",
                "class A {\n  Object o = (var x @A []) -> 1;\n}\n",
            ),
            (
                "class A { Object o = (var var @A []) -> 1; }",
                "class A {\n  Object o = (var var @A []) -> 1;\n}\n",
            ),
            (
                "class A { void f() { var.B var @A [] = 1; } }",
                "class A {\n  void f() {\n    var.B var @A [] = 1;\n  }\n}\n",
            ),
            (
                "class A { void f() { B x @A [] = 1; } }",
                "class A {\n  void f() {\n    B x @A [] = 1;\n  }\n}\n",
            ),
            (
                "class A { void f() { B x @A [] [] = 1; } }",
                "class A {\n  void f() {\n    B x @A [][] = 1;\n  }\n}\n",
            ),
            (
                "class A { int x; ; int y;; }",
                "class A {\n  int x;\n  int y;\n}\n",
            ),
        ];
        for (input, expected) in cases {
            let formatted = crate::pipeline::Profile::Gjf.pipeline()(input);

            assert_eq!(formatted, Ok(expected.to_owned()), "{input:?}");
        }
    }

    #[test]
    fn when_gjf_pipeline_with_an_escape_in_the_quotes_of_a_text_block_then_returns_what_the_oracle_does()
     {
        let cases = [
            (
                "class A {\n  String s = \\u0022\"\"\n      a\n        b\n    \"\"\";\n}\n",
                Ok(
                    "class A {\n  String s =\n      \\u0022\"\"\n      a\n        b\n    \"\"\";\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n      a\n        b\"\"\";\n}\n",
                Ok("class A {\n  String s =\n      \\u0022\"\"\n      a\n        b\"\"\";\n}\n"),
            ),
            (
                "class A {\n  String s = \"\\u0022\"\n      a\n        b\"\"\";\n}\n",
                Ok("class A {\n  String s =\n      \"\\u0022\"\n      a\n        b\"\"\";\n}\n"),
            ),
            (
                "class A {\n  String s = \"\"\\u0022\n      a\n        b\"\"\";\n}\n",
                Ok("class A {\n  String s =\n      \"\"\\u0022\n      a\n        b\"\"\";\n}\n"),
            ),
            (
                "class A {\n  String s = \\u0022\\u0022\"\n      a\n        b\"\"\";\n}\n",
                Ok(
                    "class A {\n  String s =\n      \\u0022\\u0022\"\n      a\n        b\"\"\";\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \\u0022\\u0022\\u0022\n      a\n        b\"\"\";\n}\n",
                Ok(
                    "class A {\n  String s =\n      \\u0022\\u0022\\u0022\n      a\n        b\"\"\";\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \\uuu0022\"\"\n      a\n        b\"\"\";\n}\n",
                Ok("class A {\n  String s =\n      \\uuu0022\"\"\n      a\n        b\"\"\";\n}\n"),
            ),
            (
                "class A {\n  void f() {\n    g(\\u0022\"\"\n  a\n   b\n  \"\"\", 1);\n  }\n}\n",
                Ok(
                    "class A {\n  void f() {\n    g(\n        \\u0022\"\"\n  a\n   b\n  \"\"\",\n        1);\n  }\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n  a\n   b\n  \"\"\"; // c\n}\n",
                Ok("class A {\n  String s =\n      \\u0022\"\"\n  a\n   b\n  \"\"\"; // c\n}\n"),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n  a\n   b\n  \"\"\".length();\n}\n",
                Ok(
                    "class A {\n  String s =\n      \\u0022\"\"\n  a\n   b\n  \"\"\"\n          .length();\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \"\"\"\n      a\n        b\"\"\";\n}\n",
                Ok(
                    "class A {\n  String s =\n      \"\"\"\n      a\n        b\\\n      \"\"\";\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \"\"\"\n      a\n        b\\u0022\"\";\n}\n",
                Err((Some((5, 15)), "illegal unicode escape")),
            ),
            (
                "class A {\n  String s = \"\"\"\n      a\n        b\"\"\\u0022;\n}\n",
                Err((Some((5, 15)), "illegal unicode escape")),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n      a\n        b\\u0022\"\";\n}\n",
                Ok(
                    "class A {\n  String s =\n      \\u0022\"\"\n      a\n        b\\u0022\"\";\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n      a\n        b\n   \\u0022\\u0022\\u0022;\n}\n",
                Ok(
                    "class A {\n  String s =\n      \\u0022\"\"\n      a\n        b\n   \\u0022\\u0022\\u0022;\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\\u000aa\"\"\";\n}\n",
                Ok("class A {\n  String s = \\u0022\"\"\\u000aa\"\"\";\n}\n"),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\\u000a\"\"\";\n}\n",
                Ok("class A {\n  String s = \\u0022\"\"\\u000a\"\"\";\n}\n"),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\\u000a\n  a\"\"\";\n}\n",
                Ok("class A {\n  String s =\n      \\u0022\"\"\\u000a\n  a\"\"\";\n}\n"),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n      a\\u000ab\"\"\";\n}\n",
                Ok("class A {\n  String s =\n      \\u0022\"\"\n      a\\u000ab\"\"\";\n}\n"),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n      a\\u005c\n        b\"\"\";\n}\n",
                Ok(
                    "class A {\n  String s =\n      \\u0022\"\"\n      a\\u005c\n        b\"\"\";\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n\"\"\";\n}\n",
                Ok("class A {\n  String s =\n      \\u0022\"\"\n\"\"\";\n}\n"),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n  a \"b\" \"\"c\n  \"x\" \"\"\";\n}\n",
                Ok(
                    "class A {\n  String s =\n      \\u0022\"\"\n  a \"b\" \"\"c\n  \"x\" \"\"\";\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \\u0022\"\"  \n  a  \n  b\t \n   \n  \"\"\";\n}\n",
                Ok("class A {\n  String s =\n      \\u0022\"\"\n  a\n  b\n\n  \"\"\";\n}\n"),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\t\n\t\ta\n\t  b\n\t\"\"\";\n}\n",
                Ok("class A {\n  String s =\n      \\u0022\"\"\n\t\ta\n\t  b\n\t\"\"\";\n}\n"),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n  \u{3042}\u{1f600} \u{e9}\n   \u{1f600}\"\"\";\n}\n",
                Ok(
                    "class A {\n  String s =\n      \\u0022\"\"\n  \u{3042}\u{1f600} \u{e9}\n   \u{1f600}\"\"\";\n}\n",
                ),
            ),
            (
                "class A {\n  String s = x + \\u0022\"\"\n  a\n   b\n  \"\"\" + y;\n}\n",
                Ok(
                    "class A {\n  String s =\n      x\n          + \\u0022\"\"\n  a\n   b\n  \"\"\"\n          + y;\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n  a\n   b\n  \"\"\".formatted(1).length().a().b();\n}\n",
                Ok(
                    "class A {\n  String s =\n      \\u0022\"\"\n  a\n   b\n  \"\"\"\n          .formatted(1)\n          .length()\n          .a()\n          .b();\n}\n",
                ),
            ),
            (
                "class A {\n  @B(\\u0022\"\"\n  a\n   b\n  \"\"\") int x;\n}\n",
                Ok("class A {\n  @B(\n      \\u0022\"\"\n  a\n   b\n  \"\"\")\n  int x;\n}\n"),
            ),
            (
                "class A {\n  void f() {\n    switch (x) { case \\u0022\"\"\n  a\n   b\n  \"\"\", \"b\" -> g(); }\n  }\n}\n",
                Ok(
                    "class A {\n  void f() {\n    switch (x) {\n      case \\u0022\"\"\n  a\n   b\n  \"\"\",\n          \"b\" ->\n          g();\n    }\n  }\n}\n",
                ),
            ),
            (
                "class A {\n  void f() {\n    return \\u0022\"\"\n  a\n   b\n  \"\"\";\n  }\n}\n",
                Ok(
                    "class A {\n  void f() {\n    return \\u0022\"\"\n  a\n   b\n  \"\"\";\n  }\n}\n",
                ),
            ),
            (
                "class A {\n  String[] s = {\\u0022\"\"\n  a\n   b\n  \"\"\", \"b\"};\n}\n",
                Ok(
                    "class A {\n  String[] s = {\n    \\u0022\"\"\n  a\n   b\n  \"\"\",\n    \"b\"\n  };\n}\n",
                ),
            ),
            (
                "class A {\n  String s = /* c */ \\u0022\"\"\n  a\n   b\n  \"\"\";\n}\n",
                Ok("class A {\n  String s = /* c */\n      \\u0022\"\"\n  a\n   b\n  \"\"\";\n}\n"),
            ),
            (
                "class A {\n  void f() {\n    String.format(\\u0022\"\"\n  %s\n   b\n  \"\"\", 1);\n  }\n}\n",
                Ok(
                    "class A {\n  void f() {\n    String.format(\n        \\u0022\"\"\n  %s\n   b\n  \"\"\",\n        1);\n  }\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \"\\u0022;\n}\n",
                Ok("class A {\n  String s = \"\\u0022;\n}\n"),
            ),
        ];
        for (input, expected) in cases {
            let formatted = crate::pipeline::Profile::Gjf.pipeline()(input);

            assert_eq!(
                formatted,
                expected
                    .map(str::to_owned)
                    .map_err(|(place, message)| Located {
                        line_column: place.map(|(line, column)| LineColumn { line, column }),
                        message: message.to_owned(),
                    }),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_gjf_reflow_pipeline_with_escapes_in_the_quotes_or_at_the_joints_of_literals_then_returns_what_the_oracle_does()
     {
        let runs = [
            ("WORDS", "word ".repeat(26)),
            ("LETTERS", "y".repeat(110)),
            ("YS", "y".repeat(90)),
            ("COMMENT", "c".repeat(100)),
            ("NINETY", "c".repeat(90)),
            ("WIDE", "\u{3042}".repeat(94)),
            ("ASTRAL", "\u{1f600}".repeat(47)),
            ("TABS", "\t".repeat(94)),
        ];
        let written = |text: &str| {
            runs.iter()
                .fold(text.to_owned(), |text, (name, run)| text.replace(name, run))
        };
        let cases = [
            (
                "class A {\n  String s = \\u0022\"\"\n  WORDS\"\"\";\n}\n",
                Err(
                    "it would produce code that does not parse (3:14: error: unclosed string literal). (...)",
                ),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n  WORDS\\u0022\\u0022\\u0022;\n}\n",
                Err(
                    "it would produce code that does not parse (3:14: error: unclosed string literal). (...)",
                ),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\\u000aWORDS\"\"\";\n}\n",
                Err(
                    "it would produce code that does not parse (3:14: error: unclosed string literal). (...)",
                ),
            ),
            (
                "class A {\n  String s = \"\\u0022\"\n  WORDS\"\"\";\n}\n",
                Err("it would unexpectedly change the AST. (...)"),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n  WORDS\n  \"\"\";\n}\n",
                Ok(
                    "class A {\n  String s =\n      \\u0022\"\"\n  word word word word word word word word word word word word word word word word word word word word word word word word word word\n  \"\"\";\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n  a\"\"\" + x + \"YS\";\n}\n",
                Ok(
                    "class A {\n  String s =\n      \\u0022\"\"\n  a\"\"\"\n          + x\n          + \"YS\";\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n  a\n  \"\"\"; // COMMENT\n}\n",
                Err("it would produce code that does not parse (3:14: error: ';' expected). (...)"),
            ),
            (
                "class A {\n  String s = \"\\u0022\"\n  a\n  \"\"\"; // COMMENT\n}\n",
                Err(
                    "it would produce code that does not parse (3:15: error: illegal text block open delimiter sequence, missing line terminator). (...)",
                ),
            ),
            (
                "class A {\n  String s = \"\"\\u0022\n  a\n  \"\"\"; // COMMENT\n}\n",
                Err(
                    "it would produce code that does not parse (3:15: error: illegal text block open delimiter sequence, missing line terminator). (...)",
                ),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\nabcdLETTERS\"\"\";\n}\n",
                Err("it would produce code that does not parse (3:14: error: ';' expected). (...)"),
            ),
            (
                "class A {\n  String s = \"\\u0022\"\nabcdLETTERS\"\"\";\n}\n",
                Err(
                    "it would produce code that does not parse (3:15: error: illegal text block open delimiter sequence, missing line terminator). (...)",
                ),
            ),
            (
                "class A {\n  String s = \"\"\"\n  WORDS\"\"\";\n}\n",
                Ok(
                    "class A {\n  String s =\n      \"\"\"\n      word word word word word word word word word word word word word word word word word word word word word word word word word word\\\n      \"\"\";\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n  WORDS\"\"\".length();\n}\n",
                Ok(
                    "class A {\n  String s =\n      \\u0022\"\"\n  WORDS\"\"\"\n          .length();\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n  a\"\"\" + \"WORDS\";\n}\n",
                Err(
                    "it would produce code that does not parse (3:14: error: unclosed string literal). (...)",
                ),
            ),
            (
                "class A {\n  String s = \"WORDS\" + \\u0022\"\"\n  a\"\"\";\n}\n",
                Err(
                    "it would produce code that does not parse (4:61: error: unclosed string literal). (...)",
                ),
            ),
            (
                "class A {\n  String s = \"\"\"\n  a\"\"\" + \"WORDS\";\n}\n",
                Err(
                    "it would produce code that does not parse (3:7: error: unclosed text block). (...)",
                ),
            ),
            (
                "class A {\n  void f() {\n    g(\\u0022\"\"\n  WORDS\"\"\", 1);\n  }\n}\n",
                Err(
                    "it would produce code that does not parse (4:16: error: unclosed string literal). (...)",
                ),
            ),
            (
                "class A {\n  String s = \"\\u0022\"\\u000aa\"\"\"; // COMMENT\n}\n",
                Ok("class A {\n  String s =\n      \"\\u0022\"\\u000aa\"\"\"; // COMMENT\n}\n"),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\\u000aa\"\"\"; // COMMENT\n}\n",
                Err(
                    "it would produce code that does not parse (3:14: error: unclosed string literal). (...)",
                ),
            ),
            (
                "class A {\n  String s = \\u0022WORDS\";\n}\n",
                Err("it would unexpectedly change the AST. (...)"),
            ),
            (
                "class A {\n  String s = \"WORDS\\u0022;\n}\n",
                Err(
                    "it would produce code that does not parse (4:60: error: illegal unicode escape). (...)",
                ),
            ),
            (
                "class A {\n  String s = \\u0022WORDS\" + \"b\";\n}\n",
                Err("it would unexpectedly change the AST. (...)"),
            ),
            (
                "class A {\n  String s = \"WORDS\\u0022 + \"b\";\n}\n",
                Err("it would unexpectedly change the AST. (...)"),
            ),
            (
                "class A {\n  String s = \"WORDS\" + \\u0022b\";\n}\n",
                Err("it would unexpectedly change the AST. (...)"),
            ),
            (
                "class A {\n  String s = \\u0022b\" + \\u0022c\"; // COMMENT\n}\n",
                Err("it would unexpectedly change the AST. (...)"),
            ),
            (
                "class A {\n  String s = \"WORDS\" + \"b\";\n}\n",
                Ok(
                    "class A {\n  String s =\n      \"word word word word word word word word word word word word word word word word word word\"\n          + \" word word word word word word word word b\";\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n  a\n  \"\"\" + \"WORDS\";\n}\n",
                Err(
                    "it would produce code that does not parse (3:14: error: unclosed string literal). (...)",
                ),
            ),
            (
                "class A {\n  String s = \"WORDS\" /* c */ + \\u0022\"\"\n  a\n  \"\"\";\n}\n",
                Ok(
                    "class A {\n  String s =\n      \"word word word word word word word word word word word word word word word word word word\"\n          + \" word word word word word word word word \" /* c */\n          + \\u0022\"\"\n  a\n  \"\"\";\n}\n",
                ),
            ),
            (
                "class A {\n  String s = x + \\u0022\"\"\n  WORDS\"\"\" + \"b\";\n}\n",
                Err(
                    "it would produce code that does not parse (4:20: error: unclosed string literal). (...)",
                ),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n  a\n  \"\"\";\n  String t = \\u0022\"\"\n  WORDS\"\"\";\n}\n",
                Err(
                    "it would produce code that does not parse (7:14: error: unclosed string literal). (...)",
                ),
            ),
            (
                "@A(\\u0022\"\"\n  WORDS\"\"\")\nclass B {}\n",
                Err(
                    "it would produce code that does not parse (2:12: error: unclosed string literal). (...)",
                ),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n  WORDS\"\"\"[0];\n}\n",
                Err(
                    "it would produce code that does not parse (3:14: error: unclosed string literal). (...)",
                ),
            ),
            (
                "class A {\r\n  String s = \\u0022\"\"\r\n  WORDS\"\"\";\r\n}\r\n",
                Err(
                    "it would produce code that does not parse (3:14: error: unclosed string literal). (...)",
                ),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n  a\n  \"\"\"; // NINETY\n}\n",
                Ok("class A {\n  String s =\n      \\u0022\"\"\n  a\n  \"\"\"; // NINETY\n}\n"),
            ),
            (
                "class A {\n  String s = \\u0022\"\"\n  a\n  \"\"\"; // NINETYc\n}\n",
                Err("it would produce code that does not parse (3:14: error: ';' expected). (...)"),
            ),
            (
                "class A {\n  String s = \"\\u0022\"\n  WIDE\"\"\";\n}\n",
                Ok("class A {\n  String s =\n      \"\\u0022\"\n  WIDE\"\"\";\n}\n"),
            ),
            (
                "class A {\n  String s = \"\\u0022\"\n  WIDE\u{3042}\"\"\";\n}\n",
                Err("it would unexpectedly change the AST. (...)"),
            ),
            (
                "class A {\n  String s = \"\\u0022\"\n  ASTRAL\"\"\";\n}\n",
                Ok("class A {\n  String s =\n      \"\\u0022\"\n  ASTRAL\"\"\";\n}\n"),
            ),
            (
                "class A {\n  String s = \"\\u0022\"\n  ASTRALk\"\"\";\n}\n",
                Err("it would unexpectedly change the AST. (...)"),
            ),
            (
                "class A {\n  String s = \\u0022\\u0022\\u0022\n  TABS\"\"\";\n}\n",
                Ok("class A {\n  String s =\n      \\u0022\\u0022\\u0022\n  TABS\"\"\";\n}\n"),
            ),
            (
                "class A {\n  String s = \\u0022\\u0022\\u0022\n  TABS\t\"\"\";\n}\n",
                Err(
                    "it would produce code that does not parse (3:19: error: unclosed string literal). (...)",
                ),
            ),
            (
                "class A {\n  String s = \"\\1\" + \"2 WORDS\";\n}\n",
                Err("it would unexpectedly change the AST. (...)"),
            ),
            (
                "class A {\n  String s = \"\\1\" + \"2\"; // COMMENT\n}\n",
                Err("it would unexpectedly change the AST. (...)"),
            ),
            (
                "class A {\n  String s = \"\\0\" + \"8 WORDS\";\n}\n",
                Ok(
                    "class A {\n  String s =\n      \"\\08 word word word word word word word word word word word word word word word word word\"\n          + \" word word word word word word word word word \";\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \"\\101\" + \"1 WORDS\";\n}\n",
                Ok(
                    "class A {\n  String s =\n      \"\\1011 word word word word word word word word word word word word word word word word word\"\n          + \" word word word word word word word word word \";\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \"x\" + \"\\1\" + \"2 WORDS\" + x + \"\\1\" + \"2\";\n}\n",
                Err("it would unexpectedly change the AST. (...)"),
            ),
            (
                "class A {\n  String t = \"\\1\" + \"2\";\n  String s = \"WORDS\";\n}\n",
                Ok(
                    "class A {\n  String t = \"\\1\" + \"2\";\n  String s =\n      \"word word word word word word word word word word word word word word word word word word\"\n          + \" word word word word word word word word \";\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \"\\1\" + /* c */ \"2\" + x + \"WORDS\";\n}\n",
                Ok(
                    "class A {\n  String s =\n      \"\\1\"\n          + /* c */ \"2\"\n          + x\n          + \"word word word word word word word word word word word word word word word word word\"\n          + \" word word word word word word word word word \";\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \"\\1\" + \"\\u0032 WORDS\";\n}\n",
                Err("it would unexpectedly change the AST. (...)"),
            ),
            (
                "class A {\n  String s = \"\\uD83D\" + \"\\uDE00 WORDS\";\n}\n",
                Ok(
                    "class A {\n  String s =\n      \"\\uD83D\\uDE00 word word word word word word word word word word word word word word word word\"\n          + \" word word word word word word word word word word \";\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \"\\uD83D\" + \"\\uDE00\"; // COMMENT\n}\n",
                Ok(
                    "class A {\n  String s =\n      \"\\uD83D\"\n          + \"\\uDE00\"; // COMMENT\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \"\\\\\" + \"u0041 WORDS\";\n}\n",
                Ok(
                    "class A {\n  String s =\n      \"\\\\u0041 word word word word word word word word word word word word word word word word word\"\n          + \" word word word word word word word word word \";\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \"\\\"\" + \"\\\" WORDS\";\n}\n",
                Ok(
                    "class A {\n  String s =\n      \"\\\"\\\" word word word word word word word word word word word word word word word word word\"\n          + \" word word word word word word word word word \";\n}\n",
                ),
            ),
            (
                "class A {\n  String s = \"\"\"\n  a\n  \"\"\"; // COMMENT\n}\n",
                Ok("class A {\n  String s =\n      \"\"\"\n      a\n      \"\"\"; // COMMENT\n}\n"),
            ),
            (
                "class A {\n  // COMMENT\n  String s = \\u0022\"\"\n  a\n  \"\"\"; // NINETY\n}\n",
                Ok(
                    "class A {\n  // COMMENT\n  String s =\n      \\u0022\"\"\n  a\n  \"\"\"; // NINETY\n}\n",
                ),
            ),
        ];
        for (input, expected) in cases {
            let formatted = crate::pipeline::Profile::GjfReflow.pipeline()(&written(input));

            assert_eq!(
                formatted,
                expected.map(written).map_err(|reason| Located {
                    line_column: None,
                    message: format!(
                        "Something has gone terribly wrong. We planned to make the below formatting change, but have aborted because {reason}"
                    ),
                }),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_gjf_pipeline_with_a_text_block_whose_first_line_ends_with_an_escape_then_returns_what_the_oracle_does()
     {
        let cases = [
            (
                "class A {\n  String s = \"\"\"\\u000aa\"\"\";\n}\n",
                Err((Some((2, 14)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "class A {\n  String s = \"\"\"\\u000a\"\"\";\n}\n",
                Err((Some((2, 14)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "class A {\n  String s = \"\"\"\\u000d\\u000a  a\"\"\";\n}\n",
                Err((Some((2, 14)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "class A {\n int x = 1; // c\n\n void f() { g(1,\n \"\"\"\\u000aa\"\"\"); }\n}\n",
                Err((Some((5, 2)), "java.util.NoSuchElementException (...)")),
            ),
            (
                "class A {\n  String s = \"\"\"\\u000a\n  a\"\"\";\n}\n",
                Ok("class A {\n  String s =\n      \"\"\"\\u000a\n      a\\\n      \"\"\";\n}\n"),
            ),
        ];
        for (input, expected) in cases {
            let formatted = crate::pipeline::Profile::Gjf.pipeline()(input);

            assert_eq!(
                formatted,
                expected
                    .map(str::to_owned)
                    .map_err(|(place, message)| Located {
                        line_column: place.map(|(line, column)| LineColumn { line, column }),
                        message: message.to_owned(),
                    }),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_compilation_unit_with_a_top_level_method_annotated_after_type_parameters_then_returns_its_token_check_rejection()
     {
        let cases = [
            (
                "class A{<T> @A int f() {}}",
                "expected token: 'int'; generated @ instead",
            ),
            (
                "class A{<T> @A String f() {}}",
                "expected token: 'String'; generated @ instead",
            ),
            (
                "class A{<T> @A @B void f() {}}",
                "expected token: 'void'; generated @ instead",
            ),
            (
                "class A{@B <T> @A void f() {}}",
                "expected token: 'void'; generated @ instead",
            ),
        ];
        for (member_source, expected) in cases {
            let mut top_level = parser::parse(member_source).unwrap();
            let members = top_level
                .unit
                .items
                .drain(..)
                .filter_map(|item| match item {
                    parser::compilation_unit::Item::Declaration(declaration) => {
                        match declaration.form {
                            parser::type_declarations::Form::Class { body, .. } => {
                                Some(body.members)
                            }
                            _ => None,
                        }
                    }
                    _ => None,
                })
                .flatten()
                .map(|member| parser::compilation_unit::Item::Member(Box::new(member)));
            top_level.unit.items = members.collect();
            let source = format!(
                "{}{} ",
                " ".repeat("class A{".len()),
                &member_source["class A{".len()..member_source.len() - 1]
            );
            let member: Vec<_> = top_level
                .tokens()
                .into_iter()
                .filter(|token| token.start >= "class A{".len() && token.end < member_source.len())
                .collect();
            let input = input::build(&source, &member);
            let mut visitor = Visitor {
                builder: Builder::from(&input),
                source: &source,
                decoded: &top_level.text,
                hug_points: HashMap::new(),
                not_huggable: std::collections::HashSet::new(),
                type_annotations: std::collections::HashSet::new(),
                markdown_positions: HashMap::new(),
                enclosing: visitor::Enclosing::Declaration,
                utf16: &Utf16::default(),
            };

            let visited = visitor.compilation_unit(&top_level.unit);

            assert!(
                matches!(&visited, Err(Unformatted::Rejected { message, .. }) if message == expected),
                "{member_source}: {visited:?}"
            );
        }
    }

    #[test]
    fn when_compilation_unit_with_a_top_level_constructor_annotated_after_type_parameters_then_returns_its_token_check_rejection()
     {
        let cases = [
            "class A{<T> @Q void B() {}}",
            "class A{@P <T> @Q void B() {}}",
            "class A{<T> @Q @R void B() {}}",
        ];
        for member_source in cases {
            let mut top_level = parser::parse(member_source).unwrap();
            let void = member_source.find("void").unwrap();
            let members = top_level
                .unit
                .items
                .drain(..)
                .filter_map(|item| match item {
                    parser::compilation_unit::Item::Declaration(declaration) => {
                        match declaration.form {
                            parser::type_declarations::Form::Class { body, .. } => {
                                Some(body.members)
                            }
                            _ => None,
                        }
                    }
                    _ => None,
                })
                .flatten()
                .map(|member| match member {
                    parser::declarations::Member::Method(method) => {
                        let parser::declarations::Method {
                            modifiers, returns, ..
                        } = *method.clone();
                        let appended = match returns {
                            parser::declarations::Returns::Void { annotations, .. } => annotations,
                            _ => Vec::new(),
                        };
                        parser::declarations::Member::Method(Box::new(
                            parser::declarations::Method {
                                modifiers: parser::modifiers::Modifiers {
                                    modifiers: modifiers
                                        .modifiers
                                        .into_iter()
                                        .chain(appended.into_iter().map(|annotation| {
                                            parser::modifiers::Modifier::Annotation(Box::new(
                                                annotation,
                                            ))
                                        }))
                                        .collect(),
                                    flags: modifiers.flags,
                                },
                                returns: parser::declarations::Returns::Constructor,
                                ..*method
                            },
                        ))
                    }
                    other => other,
                })
                .map(|member| parser::compilation_unit::Item::Member(Box::new(member)));
            top_level.unit.items = members.collect();
            let source = format!(
                "{}{}{}{} ",
                " ".repeat("class A{".len()),
                &member_source["class A{".len()..void],
                " ".repeat("void".len()),
                &member_source[void + "void".len()..member_source.len() - 1]
            );
            let member: Vec<_> = top_level
                .tokens()
                .into_iter()
                .filter(|token| {
                    token.start >= "class A{".len()
                        && token.end < member_source.len()
                        && token.start != void
                })
                .collect();
            let input = input::build(&source, &member);
            let mut visitor = Visitor {
                builder: Builder::from(&input),
                source: &source,
                decoded: &top_level.text,
                hug_points: HashMap::new(),
                not_huggable: std::collections::HashSet::new(),
                type_annotations: std::collections::HashSet::new(),
                markdown_positions: HashMap::new(),
                enclosing: visitor::Enclosing::Declaration,
                utf16: &Utf16::default(),
            };

            let visited = visitor.compilation_unit(&top_level.unit);

            assert!(
                matches!(&visited, Err(Unformatted::Rejected { message, .. }) if message == "expected token: 'Q'; generated ( instead"),
                "{member_source}: {visited:?}"
            );
        }
    }

    #[test]
    fn when_stepped_with_a_text_then_returns_the_parse_as_it_was_only_for_its_own_text() {
        let unread = || {
            Parsed::try_from("class A {}\n".to_owned())
                .ok()
                .map(|parsed| Parse::ImportsUnread(Rc::new(parsed)))
        };
        let ordered = || {
            unread().and_then(|parse| match format(parse, &Utf16::default()) {
                Ok(Stepped::Parsed(parse)) => Some(parse),
                Ok(Stepped::Unparsed(_)) | Err(_) => None,
            })
        };
        let cases = [
            (ordered(), "class A {}\n", "imports ordered"),
            (unread(), "class A {}\n", "imports unread"),
            (ordered(), "class B {}\n", "unparsed"),
            (unread(), "class B {}\n", "unparsed"),
        ];
        for (parse, text, expected) in cases {
            let stepped = parse.map(|parse| match parse.stepped(text.to_owned()) {
                Stepped::Parsed(Parse::ImportsOrdered(parsed)) => {
                    ("imports ordered", parsed.text.clone())
                }
                Stepped::Parsed(Parse::ImportsUnread(parsed)) => {
                    ("imports unread", parsed.text.clone())
                }
                Stepped::Unparsed(text) => ("unparsed", text),
            });

            assert_eq!(stepped, Some((expected, text.to_owned())));
        }
    }

    #[test]
    fn when_parse_try_from_with_a_stepped_text_then_returns_its_parse_or_one_with_imports_unread() {
        let parsed = || {
            Parsed::try_from("class A {}\n".to_owned())
                .ok()
                .map(Rc::new)
        };
        let cases = [
            (
                parsed().and_then(|parsed| {
                    format(Parse::ImportsUnread(parsed), &Utf16::default()).ok()
                }),
                Ok("imports ordered"),
            ),
            (
                parsed().map(|parsed| Stepped::Parsed(Parse::ImportsUnread(parsed))),
                Ok("imports unread"),
            ),
            (
                Some(Stepped::Unparsed("class A {}\n".to_owned())),
                Ok("imports unread"),
            ),
            (
                Some(Stepped::Unparsed("class A { int x = ; }\n".to_owned())),
                Err(Refused {
                    text: "class A { int x = ; }\n".to_owned(),
                    error: ParseError::Diagnostic(parser::Diagnostic {
                        offset: 18,
                        message: "illegal start of expression".to_owned(),
                    }),
                }),
            ),
        ];
        for (stepped, expected) in cases {
            let parse = stepped.map(|stepped| {
                Parse::try_from(stepped).map(|parse| match parse {
                    Parse::ImportsOrdered(_) => "imports ordered",
                    Parse::ImportsUnread(_) => "imports unread",
                })
            });

            assert_eq!(parse, Some(expected));
        }
    }

    #[test]
    fn when_pass_with_a_parse_then_returns_the_parse_of_its_output_with_its_imports_ordered() {
        let unordered = "import b.B;\nimport a.A;\n\nclass C {\n  A a;\n  B b;\n}\n";
        let unformatted = "import b.B;\nimport a.A;\n\nclass C { A a; B b; }\n";
        let crowded = "import a.A;\nimport b.B;\n\nclass C { A a; B b; }\n";
        let ordered = "import a.A;\nimport b.B;\n\nclass C {\n  A a;\n  B b;\n}\n";
        let unread = |text: &str| {
            Parsed::try_from(text.to_owned())
                .ok()
                .map(|parsed| Parse::ImportsUnread(Rc::new(parsed)))
        };
        let passed_once = |text: &str| {
            unread(text).and_then(|parse| {
                match pass(
                    &parse,
                    input::build(&parse.text, &parse.tokens),
                    &Utf16::default(),
                ) {
                    Ok(Stepped::Parsed(parse)) => Some(parse),
                    Ok(Stepped::Unparsed(_)) | Err(_) => None,
                }
            })
        };
        let cases = [
            (unread(unordered), "unparsed", ordered),
            (unread(unformatted), "unparsed", ordered),
            (unread(crowded), "imports ordered", ordered),
            (unread(ordered), "imports ordered", ordered),
            (passed_once(crowded), "imports ordered", ordered),
            (passed_once(ordered), "imports ordered", ordered),
        ];
        for (parse, kept, expected) in cases {
            let passed = parse.as_ref().map(|parse| {
                pass(
                    parse,
                    input::build(&parse.text, &parse.tokens),
                    &Utf16::default(),
                )
                .map(|passed| match passed {
                    Stepped::Parsed(Parse::ImportsOrdered(parsed)) => {
                        ("imports ordered", parsed.text.clone())
                    }
                    Stepped::Parsed(Parse::ImportsUnread(parsed)) => {
                        ("imports unread", parsed.text.clone())
                    }
                    Stepped::Unparsed(text) => ("unparsed", text),
                })
            });

            assert_eq!(passed, Some(Ok((kept, expected.to_owned()))));
        }
    }

    #[test]
    fn when_format_with_a_parse_of_ordered_imports_then_returns_the_parse_of_its_output() {
        let cases = [
            (
                "import a.A;\nimport b.B;\n\nclass C { A a; B b; }\n",
                "import a.A;\nimport b.B;\n\nclass C {\n  A a;\n  B b;\n}\n",
            ),
            (
                "import a.A;\nimport b.B;\n\nclass C {\n  static public A a;\n  B b;\n}\n",
                "import a.A;\nimport b.B;\n\nclass C {\n  public static A a;\n  B b;\n}\n",
            ),
            (
                "import a.A;\nimport b.B;\n\nclass C {\n  A a;;\n  B b;\n}\n",
                "import a.A;\nimport b.B;\n\nclass C {\n  A a;\n  B b;\n}\n",
            ),
            (
                "import a.A;\nimport b.B;\n\nclass C {\n  A a;\n  B b;\n}\n",
                "import a.A;\nimport b.B;\n\nclass C {\n  A a;\n  B b;\n}\n",
            ),
        ];
        for (input, expected) in cases {
            let ordered = Parsed::try_from(input.to_owned())
                .ok()
                .map(Rc::new)
                .and_then(|parsed| {
                    order_imports(&parsed, || {
                        let (toks, _, _) = input::toks(&parsed.text, &parsed.tokens);
                        toks
                    })
                    .ok()
                })
                .and_then(|ordered| Parse::try_from(ordered).ok());

            let formatted = ordered.map(|ordered| {
                let entered = match &ordered {
                    Parse::ImportsOrdered(_) => "imports ordered",
                    Parse::ImportsUnread(_) => "imports unread",
                };
                format(ordered, &Utf16::default()).map(|formatted| match formatted {
                    Stepped::Parsed(Parse::ImportsOrdered(parsed)) => {
                        (entered, "imports ordered", parsed.text.clone())
                    }
                    Stepped::Parsed(Parse::ImportsUnread(parsed)) => {
                        (entered, "imports unread", parsed.text.clone())
                    }
                    Stepped::Unparsed(text) => (entered, "unparsed", text),
                })
            });

            assert_eq!(
                formatted,
                Some(Ok((
                    "imports ordered",
                    "imports ordered",
                    expected.to_owned()
                ))),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_gjf_pipeline_with_a_value_of_a_resource_then_returns_the_oracle_answer() {
        let cases = [
            (
                "class A { void f() { try (A x [] = { }) { } } }",
                Ok("class A {\n  void f() {\n    try (A x[] = {}) {}\n  }\n}\n"),
            ),
            (
                "class A { void f() { try (A [] x = { }) { } } }",
                Ok("class A {\n  void f() {\n    try (A[] x = {}) {}\n  }\n}\n"),
            ),
            (
                "class A { void f() { try (A x = { }) { } } }",
                Ok("class A {\n  void f() {\n    try (A x = {}) {}\n  }\n}\n"),
            ),
            (
                "class A { void f() { try (var x = { }) { } } }",
                Ok("class A {\n  void f() {\n    try (var x = {}) {}\n  }\n}\n"),
            ),
            (
                "class A { void f() { try (final A [] x = { }) { } } }",
                Ok("class A {\n  void f() {\n    try (final A[] x = {}) {}\n  }\n}\n"),
            ),
            (
                "class A { void f() { try (A [] x = { }; ) { } } }",
                Ok("class A {\n  void f() {\n    try (A[] x = {}; ) {}\n  }\n}\n"),
            ),
            (
                "class A { void f() { try (A [] x = { 1, 2 }; B y = z) { } } }",
                Ok(
                    "class A {\n  void f() {\n    try (A[] x = {1, 2};\n        B y = z) {}\n  }\n}\n",
                ),
            ),
            (
                "class A { void f() { try (A x @D [] = { }) { } } }",
                Err((
                    Some((1, 27)),
                    "com.google.common.base.VerifyException (...)",
                )),
            ),
            (
                "class A { void f() { try (A [][] x = { { 1 }, { }, { 2, 3 } }) { } } }",
                Ok("class A {\n  void f() {\n    try (A[][] x = {{1}, {}, {2, 3}}) {}\n  }\n}\n"),
            ),
            (
                "class A { void f() { try (A [] x = { 1, }) { } } }",
                Ok("class A {\n  void f() {\n    try (A[] x = {\n      1,\n    }) {}\n  }\n}\n"),
            ),
            (
                "class A { void f() { try (A [] x = { , }) { } } }",
                Ok("class A {\n  void f() {\n    try (A[] x = {,}) {}\n  }\n}\n"),
            ),
            (
                "class A { void f() { try (A [] x = { /* a */ 1, // b\n 2 /* c */ }) { } } }",
                Ok(
                    "class A {\n  void f() {\n    try (A[] x = {\n      /* a */\n      1, // b\n      2 /* c */\n    }) {}\n  }\n}\n",
                ),
            ),
            (
                "class A { void f() { try (A [] x = { // b\n }) { } } }",
                Ok("class A {\n  void f() {\n    try (A[] x = { // b\n    }) {}\n  }\n}\n"),
            ),
            (
                "class A { void f() { try (A [] x = { aaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccccccc, dddddddd }) { } } }",
                Ok(
                    "class A {\n  void f() {\n    try (A[] x = {\n      aaaaaaaaaaaaaaaaaaaaaaaaaaaa,\n      bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,\n      cccccccccccccccccccccccc,\n      dddddddd\n    }) {}\n  }\n}\n",
                ),
            ),
            (
                "class A { void f() { try (A [] x = { aaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccccccc, dddddddd, }; B y = { 1 }) { } } }",
                Ok(
                    "class A {\n  void f() {\n    try (A[] x = {\n          aaaaaaaaaaaaaaaaaaaaaaaaaaaa,\n          bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,\n          cccccccccccccccccccccccc,\n          dddddddd,\n        };\n        B y = {1}) {}\n  }\n}\n",
                ),
            ),
            (
                "class A { void f() { try (A x = () -> { }) { } } }",
                Ok("class A {\n  void f() {\n    try (A x = () -> {}) {}\n  }\n}\n"),
            ),
            (
                "class A { void f() { try (A x = a ? b : c) { } } }",
                Ok("class A {\n  void f() {\n    try (A x = a ? b : c) {}\n  }\n}\n"),
            ),
            (
                "class A { void f() { try (A _ = { }) { } } }",
                Ok("class A {\n  void f() {\n    try (A _ = {}) {}\n  }\n}\n"),
            ),
            (
                "class A { void f() { try (A x = { (var y) -> { }, new A[] { 1 } }) { } } }",
                Ok(
                    "class A {\n  void f() {\n    try (A x = {(var y) -> {}, new A[] {1}}) {}\n  }\n}\n",
                ),
            ),
        ];
        for (input, expected) in cases {
            let answer = crate::pipeline::Profile::Gjf.pipeline()(input).map_err(|rejection| {
                (
                    rejection.line_column.map(|at| (at.line, at.column)),
                    rejection.message,
                )
            });

            assert_eq!(
                answer
                    .as_ref()
                    .map(|output| output.as_ref())
                    .map_err(|(at, message)| (*at, message.as_str())),
                expected,
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_unused_imports_pipeline_with_an_array_initializer_of_a_resource_then_returns_the_oracle_answer()
     {
        let cases = [
            (
                "import a.B;\nclass A { void f() { try (A [] x = { }) { } } }",
                "class A { void f() { try (A [] x = { }) { } } }",
            ),
            (
                "import a.B;\nclass A { void f() { try (A [] x = { new B() }) { } } }",
                "import a.B;\nclass A { void f() { try (A [] x = { new B() }) { } } }",
            ),
            (
                "import a.B;\nclass A { void f() { try (A [] x = { { B.c }, y }) { } } }",
                "import a.B;\nclass A { void f() { try (A [] x = { { B.c }, y }) { } } }",
            ),
            (
                "import a.B;\nclass A { void f() { try (A x @B [] = { }) { } } }",
                "import a.B;\nclass A { void f() { try (A x @B [] = { }) { } } }",
            ),
            (
                "import a.B;\nclass A { void f() { try (var x = { }; B y = { 1 }) { } } }",
                "import a.B;\nclass A { void f() { try (var x = { }; B y = { 1 }) { } } }",
            ),
        ];
        for (input, expected) in cases {
            let answer = crate::pipeline::Profile::UnusedImports.pipeline()(input);

            assert_eq!(answer.as_deref().ok(), Some(expected), "{input:?}");
        }
    }

    #[test]
    fn when_gjf_pipeline_with_a_line_break_between_a_sign_and_its_number_then_returns_the_oracle_layout()
     {
        let cases = [
            ("class A { int x = -\n1; }", "class A {\n  int x = -1;\n}\n"),
            (
                "class A { double x = - // c\n1.0; }",
                "class A {\n  double x = - // c\n      1.0;\n}\n",
            ),
            (
                "class A { int x = - // c\n0x1; }",
                "class A {\n  int x = - // c\n      0x1;\n}\n",
            ),
            (
                "class A { int x = + // c\n1; }",
                "class A {\n  int x = + // c\n      1;\n}\n",
            ),
        ];
        for (input, expected) in cases {
            let formatted = crate::pipeline::Profile::Gjf.pipeline()(input);

            assert_eq!(formatted, Ok(expected.to_owned()), "{input:?}");
        }
    }

    #[test]
    fn when_gjf_pipeline_with_a_message_over_lines_then_returns_its_first_line() {
        let cases = [
            (
                "class A { int x = - /* c */ 1; }",
                (1, 19),
                "expected token: '1'; generated /* c */ 1 instead",
            ),
            (
                "class A { int x = - // c\n1; }",
                (1, 19),
                "expected token: '1'; generated // c (...)",
            ),
            (
                "class A { int x = -\n// c\n1; }",
                (1, 19),
                "expected token: '1'; generated // c (...)",
            ),
            (
                "class A { int x = - // c\n/* d */ 1; }",
                (1, 19),
                "expected token: '1'; generated // c (...)",
            ),
            (
                "class A { int x = - /* c\n d */ 1L; }",
                (1, 19),
                "expected token: '1L'; generated /* c (...)",
            ),
            (
                "class A { int x = - /** c\n */ 1 + 2; }",
                (1, 19),
                "expected token: '1'; generated /** c (...)",
            ),
            (
                "class A { @X(- // c\n1) int x; }",
                (1, 14),
                "expected token: '1'; generated // c (...)",
            ),
            (
                "class A { void f() { switch (a) { case - // c\n1: } } }",
                (1, 40),
                "expected token: '1'; generated // c (...)",
            ),
            (
                "class A { void f() { a.@A(() -> { }) @x.B b\u{ad}(); } }",
                (1, 22),
                "java.lang.AssertionError: a.@A(()->{ (...)",
            ),
        ];
        for (input, place, message) in cases {
            let rejection = crate::pipeline::Profile::Gjf.pipeline()(input).err();

            assert_eq!(
                rejection.map(|rejection| (
                    rejection.line_column.map(|at| (at.line, at.column)),
                    rejection.message
                )),
                Some((Some(place), message.to_owned())),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_pipelines_with_a_fence_info_decoding_a_surrogate_into_code_then_returns_the_oracle_error()
     {
        let cases = [
            ("&#10;&#xDE00;b", (3, 1), r"'\ude00'"),
            ("&#10;int &#xDE00;b; // ", (3, 5), r"'\ude00'"),
            ("&NewLine;&#xD83D;", (3, 1), r"'\ud83d'"),
            (
                "&#10;int x = \"&#xDE00;\" + &#xDE00;; // ",
                (3, 15),
                r"'\ude00'",
            ),
            ("&#10;&#xE000;&#xDE00;b", (3, 1), r"'\ue000'"),
            ("&#10;/* &#xDE00; */ \\ue600 // ", (3, 9), r"'\ue600'"),
        ];
        for (info, (line, column), character) in cases {
            for profile in [
                crate::pipeline::Profile::Gjf,
                crate::pipeline::Profile::GjfReflow,
                crate::pipeline::Profile::GjfTrim,
            ] {
                let input = format!("class A {{\n/// ```a{info}\nvoid f() {{}}\n}}\n");

                let rejection = profile.pipeline()(&input).err();

                assert_eq!(
                    rejection,
                    Some(Located {
                        line_column: Some(LineColumn { line, column }),
                        message: format!("illegal character: {character}"),
                    }),
                    "{input:?}"
                );
            }
        }
    }

    #[test]
    fn when_gjf_reflow_pipeline_with_a_wrap_that_leaves_a_surrogate_as_code_then_returns_the_oracle_error()
     {
        let input = format!(
            "class A {{\n/// ```a&#10;String s = \"zzzz {}\\n\" + \"\"\"&#10;{} \"\" b\" &#xDE00; cccccccccccccccccccc\"\"\"; // \nvoid f() {{}}\n}}\n",
            "z".repeat(88),
            "a".repeat(78)
        );

        let rejection = crate::pipeline::Profile::GjfReflow.pipeline()(&input).err();

        assert_eq!(
            rejection,
            Some(Located {
                line_column: None,
                message: r"Something has gone terribly wrong. We planned to make the below formatting change, but have aborted because it would produce code that does not parse (8:18: error: illegal character: '\ude00'). (...)"
                    .to_owned(),
            })
        );
    }

    #[test]
    fn when_gjf_reflow_pipeline_with_a_surrogate_in_the_tokens_of_a_message_then_returns_it_as_a_question_mark()
     {
        let cases = [
            (
                "int x = -/* &#xDE00; */1; // ",
                "expected token: '1'; generated /* ? */1 instead",
            ),
            (
                "int x = - /* &#xE000;&#xD83D; */ 1; // ",
                "expected token: '1'; generated /* \u{E000}? */ 1 instead",
            ),
        ];
        for (code, message) in cases {
            let input = format!(
                "class A {{\n/// ```a&#10;{code}\nvoid f() {{}}\n  String s = \"{} {}\";\n}}\n",
                "x".repeat(60),
                "y".repeat(60)
            );

            let rejection = crate::pipeline::Profile::GjfReflow.pipeline()(&input).err();

            assert_eq!(
                rejection,
                Some(Located {
                    line_column: Some(LineColumn { line: 3, column: 9 }),
                    message: message.to_owned(),
                }),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_gjf_pipeline_with_an_import_error_over_lines_then_returns_the_first_line_of_the_message()
     {
        let cases = [
            (
                "import /* a\n b */ a.B; class A { B b; }",
                "Unexpected token after import: /* a (...)",
            ),
            (
                "import a./* a */B; class A { B b; }",
                "Could not parse imported name, at:  (...)",
            ),
        ];
        for (input, expected) in cases {
            let message = crate::pipeline::Profile::Gjf.pipeline()(input)
                .err()
                .map(|rejection| rejection.message);

            assert_eq!(message.as_deref(), Some(expected), "{input:?}");
        }
    }

    #[test]
    fn when_gjf_pipeline_with_a_dimension_or_a_comment_before_an_ellipsis_then_returns_the_oracle_layout()
     {
        let cases = [
            (
                "class A { void f(C[].x [] // c\n... p) { } }",
                "class A {\n  void f(\n      C[].x[] // c\n              ...\n          p) {}\n}\n",
            ),
            (
                "record R(C[].x [] // c\n... p) { }",
                "record R(\n    C[].x[] // c\n            ...\n        p) {}\n",
            ),
            (
                "class A { Object o = (C[].x [] // c\n... p) -> 1; }",
                "class A {\n  Object o =\n      (C[].x[] // c\n                  ...\n              p) -> 1;\n}\n",
            ),
            (
                "class A { void f(int [] // c\n@Y ... p) { } }",
                "class A {\n  void f(\n      int[] // c\n              @Y ...\n          p) {}\n}\n",
            ),
            (
                "class A { void f(int @Y [] ... p) { } }",
                "class A {\n  void f(int @Y []... p) {}\n}\n",
            ),
            (
                "class A { void f(C[].x @Y ... p) { } }",
                "class A {\n  void f(C[].x @Y ... p) {}\n}\n",
            ),
            (
                "class A { Object o = (void ... p) -> 1; }",
                "class A {\n  Object o = (void... p) -> 1;\n}\n",
            ),
        ];
        for (input, expected) in cases {
            let formatted = crate::pipeline::Profile::Gjf.pipeline()(input);

            assert_eq!(formatted, Ok(expected.to_owned()), "{input:?}");
        }
    }

    #[test]
    fn when_gjf_pipeline_with_dimensions_behind_a_selected_type_of_a_parameter_then_returns_the_oracle_layout()
     {
        let cases = [
            (
                "class A { void f(int.@X(new B() { int d; }) x [] c) { } }",
                "class A {\n  void f(\n      int.@X(\n              new B() {\n                int d;\n              })\n          x[]\n          c) {}\n}\n",
            ),
            (
                "class A { void f(int.@X(new B() { int d; }) x [] ... c) { } }",
                "class A {\n  void f(\n      int.@X(\n              new B() {\n                int d;\n              })\n          x[]...\n          c) {}\n}\n",
            ),
            (
                "class A { void f(int.@X(new B() { int d; }) x.y [] c) { } }",
                "class A {\n  void f(\n      int.@X(\n                  new B() {\n                    int d;\n                  })\n              x\n              .y[]\n          c) {}\n}\n",
            ),
            (
                "class A { void f(int.@X(new B() { int d; }) x<B> [] c) { } }",
                "class A {\n  void f(\n      int.@X(\n                  new B() {\n                    int d;\n                  })\n              x<\n              B>[]\n          c) {}\n}\n",
            ),
            (
                "class A { void f(C[].@X(new B() { int d; }) x [] c) { } }",
                "class A {\n  void f(\n      C[].@X(\n              new B() {\n                int d;\n              })\n          x[]\n          c) {}\n}\n",
            ),
            (
                "class A { void f(C[].@X(new B() { int d; }) x [] ... c) { } }",
                "class A {\n  void f(\n      C[].@X(\n              new B() {\n                int d;\n              })\n          x[]...\n          c) {}\n}\n",
            ),
            (
                "class A { void f(C[].@X(new B() { int d; }) x.y [] c) { } }",
                "class A {\n  void f(\n      C[].@X(\n                  new B() {\n                    int d;\n                  })\n              x\n              .y[]\n          c) {}\n}\n",
            ),
            (
                "class A { void f(C @X(new B() { int d; }) [].x [] c) { } }",
                "class A {\n  void f(\n      C\n                  @X(\n                      new B() {\n                        int d;\n                      })\n                  []\n              .x[]\n          c) {}\n}\n",
            ),
            (
                "class A { void f(C[].@X(new B() { int d; }) x c) { } }",
                "class A {\n  void f(\n      C[].@X(\n              new B() {\n                int d;\n              })\n          x\n          c) {}\n}\n",
            ),
            (
                "class A { void f(A.@X(new B() { int d; }) x [] c) { } }",
                "class A {\n  void f(\n      A.@X(\n              new B() {\n                int d;\n              })\n          x[]\n          c) {}\n}\n",
            ),
            (
                "class A { void f(int.@X(new B() { int d; }) x c) { } }",
                "class A {\n  void f(\n      int.@X(\n              new B() {\n                int d;\n              })\n          x\n          c) {}\n}\n",
            ),
            (
                "class A { void f(int.@X x [] c) { } }",
                "class A {\n  void f(int.@X x[] c) {}\n}\n",
            ),
            (
                "class A { void f(C[].x [] // c\n@Z ... p) { } }",
                "class A {\n  void f(\n      C[].x[] // c\n              @Z ...\n          p) {}\n}\n",
            ),
            (
                "class A { void f(int.@X(new B() { int d; }) x [] c, int d) { } }",
                "class A {\n  void f(\n      int.@X(\n              new B() {\n                int d;\n              })\n          x[]\n          c,\n      int d) {}\n}\n",
            ),
            (
                "class A { void f(int.@X(new B() { int d; }) x [] this, int d) { } }",
                "class A {\n  void f(\n      int.@X(\n                  new B() {\n                    int d;\n                  })\n              x[]\n          this,\n      int d) {}\n}\n",
            ),
            (
                "class A { class C { C(int.@X(new B() { int d; }) x [] A.this) { } } }",
                "class A {\n  class C {\n    C(\n        int.@X(\n                    new B() {\n                      int d;\n                    })\n                x[]\n            A.this) {}\n  }\n}\n",
            ),
            (
                "class A { A(C[].@X(new B() { int d; }) x [] c) { } }",
                "class A {\n  A(\n      C[].@X(\n              new B() {\n                int d;\n              })\n          x[]\n          c) {}\n}\n",
            ),
            (
                "class A { void f() { Object o = (int.@X(new B() { int d; }) x []) y; } }",
                "class A {\n  void f() {\n    Object o =\n        (int.@X(\n                    new B() {\n                      int d;\n                    })\n                x[])\n            y;\n  }\n}\n",
            ),
            (
                "record R(C[].x [] // c\n@Z ... p) { }",
                "record R(\n    C[].x[] // c\n            @Z ...\n        p) {}\n",
            ),
            (
                "record R(C[] // c\n.x [] c, int d) { }",
                "record R(\n    C[] // c\n            .x[]\n        c,\n    int d) {}\n",
            ),
        ];
        for (input, expected) in cases {
            let formatted = crate::pipeline::Profile::Gjf.pipeline()(input);

            assert_eq!(formatted, Ok(expected.to_owned()), "{input:?}");
        }
    }

    #[test]
    fn when_gjf_pipeline_with_annotations_pushed_back_inside_the_type_of_a_parameter_then_returns_what_the_oracle_does()
     {
        let cases = [
            (
                "class A { void f(A<int @B",
                Err((Some((1, 26)), "reached end of file while parsing")),
            ),
            (
                "class A { void f(A<A<B> @C",
                Err((Some((1, 27)), "reached end of file while parsing")),
            ),
            (
                "class A { void f(A<int @B ; x) { } }",
                Err((Some((1, 27)), "> or ',' expected")),
            ),
            (
                "class A { void f(A<int @B> @C x) { } }",
                Err((Some((1, 28)), "illegal start of type")),
            ),
            (
                "class A { void f(A<int @B> @C",
                Err((Some((1, 28)), "reached end of file while parsing")),
            ),
            (
                "class A { void f(A<int @B> x, A<int> ... @C y) { } }",
                Err((Some((1, 24)), "illegal start of type")),
            ),
            (
                "class A { void f(A<int @B> ... x) { } }",
                Err((Some((1, 20)), "expected token: '@'; generated > instead")),
            ),
            (
                "class A { Object o = (A<int @B> ... x) -> 1; }",
                Err((Some((1, 25)), "expected token: '@'; generated > instead")),
            ),
            (
                "record R(A<int @B> ... x) { }",
                Err((Some((1, 12)), "expected token: '@'; generated > instead")),
            ),
            (
                "class A { void f(int[] @B() .x",
                Err((Some((1, 24)), "reached end of file while parsing")),
            ),
            (
                "class A { void f(A<@C(x = (int @B",
                Err((Some((1, 34)), "reached end of file while parsing")),
            ),
            (
                "class A { void f(A<int @B> x) { } }",
                Err((Some((1, 24)), "illegal start of type")),
            ),
            (
                "class A { void f(A<B @C> x) { } }",
                Err((Some((1, 22)), "illegal start of type")),
            ),
            (
                "class A { void f(A<B @C",
                Err((Some((1, 22)), "reached end of file while parsing")),
            ),
            (
                "class A { List<int @B> x; }",
                Err((Some((1, 20)), "illegal start of type")),
            ),
            (
                "class A { void f(int @X(f() @Y) ... c) { } }",
                Err((Some((1, 25)), "expected token: '@'; generated ) instead")),
            ),
            (
                "class A { void f(A<int[] @Y> ... c) { } }",
                Err((Some((1, 20)), "expected token: '@'; generated > instead")),
            ),
            (
                "class A { void f(int @X((B @Y b) -> 1) ... c) { } }",
                Err((Some((1, 30)), "')' expected")),
            ),
            (
                "class A { A(A<int @B> ... x) { } }",
                Err((Some((1, 15)), "expected token: '@'; generated > instead")),
            ),
            (
                "record R(int a) { R(A<int @B> ... x) { } }",
                Err((Some((1, 23)), "expected token: '@'; generated > instead")),
            ),
            (
                "record R(A<int @B> x) { R { } }",
                Err((Some((1, 16)), "illegal start of type")),
            ),
            (
                "class A { void g() { h((A<int @B> ... x) -> 1); } }",
                Err((Some((1, 27)), "expected token: '@'; generated > instead")),
            ),
            (
                "class A { Object o = (A<int @B>) (B<int @C> ... x) -> 1; }",
                Err((Some((1, 29)), "illegal start of type")),
            ),
            (
                "class A { void f(A<int @B> this) { } }",
                Err((Some((1, 24)), "illegal start of type")),
            ),
            (
                "class A { void f() { try { } catch (A<int @B> e) { } } }",
                Err((Some((1, 43)), "illegal start of type")),
            ),
            (
                "class A { void f(A<B<C<int @D>>> ... x) { } }",
                Err((Some((1, 24)), "expected token: '@'; generated > instead")),
            ),
            (
                "class A { void f(A<? extends int[] @D> ... y) { } }",
                Err((Some((1, 30)), "expected token: '@'; generated > instead")),
            ),
            (
                "class A { void f(A<? super B<C> @D> ... y) { } }",
                Err((Some((1, 30)), "expected token: '@'; generated > instead")),
            ),
            (
                "class A { void f(A<B.C @D> ... y) { } }",
                Err((Some((1, 24)), "illegal start of type")),
            ),
            (
                "class A { void f(A<a.@X B[] @D> ... y) { } }",
                Err((Some((1, 23)), "expected token: '@'; generated > instead")),
            ),
            (
                "class A { void f(A<void @D> ... y) { } }",
                Err((Some((1, 25)), "> or ',' expected")),
            ),
            (
                "class A { void f(A<B @D ...> y) { } }",
                Err((Some((1, 25)), "> or ',' expected")),
            ),
            (
                "class A { void f(A<int @D ...> y) { } }",
                Err((Some((1, 27)), "> or ',' expected")),
            ),
            (
                "class A { void f(A<int @D> @E ... y) { } }",
                Err((Some((1, 20)), "expected token: '@'; generated > instead")),
            ),
            (
                "class A { void f(A<int @D>.B<int @E> ... y) { } }",
                Err((Some((1, 20)), "expected token: '@'; generated > instead")),
            ),
            (
                "class A { void f(A<int @D>.B<int @E> y) { } }",
                Err((Some((1, 34)), "illegal start of type")),
            ),
            (
                "class A { void f(int @X((int[] @B) x) [] ... c) { } }",
                Err((Some((1, 26)), "expected token: '@'; generated ) instead")),
            ),
            (
                "class A { void f(int @X(int[] @B ::new) [] ... c) { } }",
                Err((Some((1, 25)), "expected token: '@'; generated : instead")),
            ),
            (
                "class A { void f(int @X(x instanceof int[] @B) [] ... c) { } }",
                Err((Some((1, 38)), "expected token: '@'; generated ) instead")),
            ),
            (
                "class A { void f(int @X(switch (o) { case int[] @B t -> 1; default -> 0; }) [] ... c) { } }",
                Err((Some((1, 52)), "'.class' expected")),
            ),
            (
                "class A { void f(A<@X((C c) -> 1) int @B> ... x) { } }",
                Err((Some((1, 39)), "illegal start of type")),
            ),
            (
                "class A { void f(A<@X((c) -> 1) D, int @B> ... x) { } }",
                Err((Some((1, 34)), "expected token: '@'; generated > instead")),
            ),
            (
                "class A { void f(A<int @B, @X((C c) -> 1) D> ... x) { } }",
                Err((Some((1, 24)), "illegal start of type")),
            ),
            (
                "class A { void f(int @X(() -> { int x @B; }) [] ... c) { } }",
                Err((Some((1, 33)), "expected token: '@'; generated } instead")),
            ),
            (
                "class A { void f(int @X(new Object() { int x @B; }) [] ... c) { } }",
                Err((Some((1, 40)), "expected token: '@'; generated } instead")),
            ),
            (
                "class A { void f(int @X(new Object() { int g() @B { } }) [] ... c) { } }",
                Err((Some((1, 40)), "expected token: '@'; generated { instead")),
            ),
            (
                "class A { void f(int @X(a.b() @B) [] ... c) { } }",
                Err((Some((1, 25)), "expected token: '@'; generated ) instead")),
            ),
            (
                "class A { void f(int @X(a.b() @B .c()) [] ... c) { } }",
                Err((Some((1, 25)), "expected token: '@'; generated ) instead")),
            ),
            (
                "class A { void f(int @X(a[0] @B) [] ... c) { } }",
                Err((Some((1, 27)), "expected token: '@'; generated ) instead")),
            ),
            (
                "class A { void f(int @X(a @B) [] ... c) { } }",
                Err((Some((1, 27)), "illegal start of expression")),
            ),
            (
                "class A { void f(int @X(a.b() @B) c) { } }",
                Err((Some((1, 22)), "illegal start of type")),
            ),
            (
                "class A { void f(A<int @B @C> ... x) { } }",
                Err((Some((1, 20)), "expected token: '@'; generated > instead")),
            ),
            (
                "class A { void f(A<int @B [] @C> ... x) { } }",
                Err((Some((1, 25)), "expected token: '@'; generated > instead")),
            ),
            (
                "class A { void f(A<int @B []> ... x) { } }",
                Ok("class A {\n  void f(A<int @B []>... x) {}\n}\n"),
            ),
            (
                "class A { void f(A<int @B, int @C> x) { } }",
                Err((Some((1, 32)), "illegal start of type")),
            ),
            (
                "class A { void f(A<int @B> ... x, int y) { } }",
                Err((
                    Some((1, 32)),
                    "varargs parameter must be the last parameter",
                )),
            ),
            (
                "class A { void f(int y, A<int @B> ... x) { } }",
                Err((Some((1, 27)), "expected token: '@'; generated > instead")),
            ),
            (
                "class A { void f() { A<int @B> x; } }",
                Err((Some((1, 28)), "illegal start of type")),
            ),
            (
                "class A { Object o = (A<int @B>) x; }",
                Err((Some((1, 29)), "illegal start of type")),
            ),
            (
                "class A extends B<int @C> { }",
                Err((Some((1, 23)), "illegal start of type")),
            ),
            (
                "class A { void f(A<int @B #",
                Err((Some((1, 27)), "illegal character: '#'")),
            ),
            (
                "class A { void f(int[] @B() .x ... y) { } }",
                Ok("class A {\n  void f(int[] @B.x ... y) {}\n}\n"),
            ),
            (
                "class A { void f(int[] @B() .x @C ... y) { } }",
                Err((Some((1, 18)), "expected token: '@'; generated . instead")),
            ),
            (
                "class A { void f(int[] @B() .x y) { } }",
                Err((Some((1, 24)), "illegal start of type")),
            ),
            (
                "class A { void f(B @C ... y) { } }",
                Ok("class A {\n  void f(B @C ... y) {}\n}\n"),
            ),
            (
                "class A { void f(int @X(x instanceof @A B<T>[]::m.super [0] @Y) ... c) { } }",
                Err((None, "Unexpected type tree: B<T>[]::m.super()[0] (...)")),
            ),
            (
                "class A { List<B @C ...> x; }",
                Err((Some((1, 18)), "illegal start of type")),
            ),
            (
                "class A { void f(int @X(a.b() @B [0 x) [] ... c) { } }",
                Err((Some((1, 36)), "']' expected")),
            ),
            (
                "class A { void f(int @X(a.b() @B [0] .c @C) [] ... c) { } }",
                Err((Some((1, 25)), "expected token: '@'; generated [ instead")),
            ),
            (
                "class A { void f(int @X(a.b() @B [0] .c @C) [] c) { } }",
                Err((Some((1, 41)), "illegal start of type")),
            ),
            (
                "class A { void f(int @X(@B @C x) [] ... c) { } }",
                Err((Some((1, 27)), "')' expected")),
            ),
            (
                "class A { void f(int @X(x instanceof @A B<T>[]::m.super [0] @Y) c) { } }",
                Err((None, "Unexpected type tree: B<T>[]::m.super()[0] (...)")),
            ),
            (
                "class A { void f(@A(new int[] @B {1}) int.b ... x) { } }",
                Err((Some((1, 31)), "illegal start of expression")),
            ),
            (
                "class A { void f(@A(new int[] @B {1}) int.b x) { } }",
                Err((Some((1, 31)), "illegal start of expression")),
            ),
            (
                "class A { void f(a.b @A @B ... x) { } }",
                Ok("class A {\n  void f(a.b @A @B ... x) {}\n}\n"),
            ),
            (
                "class A { void f(a.b @A() .c x) { } }",
                Err((Some((1, 22)), "illegal start of type")),
            ),
            (
                "class A { void f(a<int @A>.b<int @B> @C ... x) { } }",
                Err((Some((1, 20)), "expected token: '@'; generated > instead")),
            ),
            (
                "class A { void f(a<int @A() .b> ... x) { } }",
                Err((Some((1, 20)), "expected token: '@'; generated > instead")),
            ),
            (
                "class A { void f(a<int.b @A> ... x) { } }",
                Err((Some((1, 20)), "expected token: '@'; generated > instead")),
            ),
            (
                "class A { void f(int @A() .b @B x) { } }",
                Err((Some((1, 30)), "illegal start of type")),
            ),
            (
                "class A { void f(int @A(new int[] @B {1}) [].b ... x) { } }",
                Err((Some((1, 29)), "expected token: '@'; generated { instead")),
            ),
            (
                "class A { void f(int @A(new int[] @B {1}) [].b x) { } }",
                Err((Some((1, 35)), "illegal start of type")),
            ),
            (
                "class A { void f(int @X(x instanceof @A B<T>[]::m.super [0] @Y y) ... c) { } }",
                Err((Some((1, 57)), "'(' expected")),
            ),
            (
                "class A { void f(int @X(x instanceof @A B<T>[]::m.super [0] @Y (y)) ... c) { } }",
                Err((None, "Unexpected type tree: B<T>[]::m.super()[0] (...)")),
            ),
            (
                "class A { void f(int @X(B @C ...) [] ... c) { } }",
                Err((Some((1, 29)), "')' expected")),
            ),
            (
                "class A { void f(int @X(a.B @C ...) [] ... c) { } }",
                Err((Some((1, 31)), "')' expected")),
            ),
            (
                "class A { void f(int @X(B @C ... ) c) { } }",
                Err((Some((1, 29)), "')' expected")),
            ),
            (
                "class A { void f(int @X(B @C ...",
                Err((Some((1, 29)), "')' expected")),
            ),
            (
                "class A { void f(int @X(B<D> @C ...) [] ... c) { } }",
                Err((Some((1, 33)), "illegal start of expression")),
            ),
            (
                "class A { void f(int @X(B @C) [] ... c) { } }",
                Err((Some((1, 27)), "illegal start of expression")),
            ),
            (
                "class A { Object o = f(B @C ...); }",
                Err((Some((1, 26)), "illegal start of expression")),
            ),
            (
                "class A { void f(int @X(a.<T>b @C ...) [] ... c) { } }",
                Err((Some((1, 35)), "illegal start of expression")),
            ),
            (
                "class A { void f(int @X(@D B.@E F @C ...) c) { } }",
                Err((Some((1, 27)), "')' expected")),
            ),
            (
                "class A { void f(int @X(B @C((int d) -> 1) ...) c) { } }",
                Err((Some((1, 27)), "illegal start of expression")),
            ),
            (
                "class A { void f(int @X(B @C(D @E ...) ...) c) { } }",
                Err((Some((1, 34)), "')' expected")),
            ),
            (
                "class A { void f(int @X({B @C ...}) c) { } }",
                Err((Some((1, 30)), "annotation is missing element value")),
            ),
            (
                "class A { void f(int @X(f(B @C ...)) c) { } }",
                Err((Some((1, 31)), "')' or ',' expected")),
            ),
            (
                "class A { void f(int @X(a @C [0] ...) c) { } }",
                Err((Some((1, 27)), "illegal start of expression")),
            ),
            (
                "class A { Object o = (int @X(B @C ...) [] ... c) -> 1; }",
                Err((Some((1, 34)), "')' expected")),
            ),
            (
                "record R(int @X(B @C ...) c) { }",
                Err((Some((1, 21)), "')' expected")),
            ),
            (
                "class A { void f() { try { } catch (E @X(B @C ...) c) { } } }",
                Err((Some((1, 44)), "illegal start of expression")),
            ),
            (
                "class A { void f(int @X(B @C ... #",
                Err((Some((1, 29)), "')' expected")),
            ),
            (
                "class A { Object o = (int[].D @X(f() @Y) [] @Z [] ... p) -> 1; }",
                Err((Some((1, 38)), "did not generate token \"@\"")),
            ),
            (
                "class A { void f(int[].D @X(f() @Y) [] @Z [] ... p) { } }",
                Err((Some((1, 33)), "did not generate token \"@\"")),
            ),
            (
                "record R(int[].D @X(f() @Y) [] @Z [] ... p) { }",
                Err((Some((1, 25)), "did not generate token \"@\"")),
            ),
            (
                "class A { void f(var @X(f() @Y) [] @Z [] ... p) { } }",
                Err((Some((1, 18)), "expected token: '@'; generated p instead")),
            ),
            (
                "class A { void f(B<C>.D @X(f() @Y) [] @Z [] ... p) { } }",
                Err((Some((1, 32)), "did not generate token \"@\"")),
            ),
            (
                "class A { Object o = (var @X(f() @Y) [] @Z [] ... p) -> 1; }",
                Err((Some((1, 22)), "expected token: '@'; generated p instead")),
            ),
            (
                "class A { void f(var @X(f() @Y) [] @Z [] ... var) { } }",
                Err((Some((1, 29)), "did not generate token \"@\"")),
            ),
            (
                "class A { Object o = (var @X(f() @Y) [] @Z [] ... var) -> 1; }",
                Err((Some((1, 34)), "did not generate token \"@\"")),
            ),
            (
                "record R(int @X(f() @Y) [] @Z [] ... p) { }",
                Err((Some((1, 21)), "did not generate token \"@\"")),
            ),
            (
                "class A { void f(int @W [] @X(f() @Y) [] @Z [] ... p) { } }",
                Err((Some((1, 35)), "did not generate token \"@\"")),
            ),
            (
                "class A { void f(int @W [] @X(f() @Y) [] ... p) { } }",
                Err((Some((1, 31)), "expected token: '@'; generated ) instead")),
            ),
            (
                "class A { void f(int [] @X(f() @Y) [] [] @Z [] ... p) { } }",
                Err((Some((1, 32)), "did not generate token \"@\"")),
            ),
            (
                "class A { void f(int @X(f() @Y @V) [] @Z [] ... p) { } }",
                Err((Some((1, 29)), "did not generate token \"@\"")),
            ),
            (
                "class A { void f(int @X(f() @Y, g() @V) [] @Z [] ... p) { } }",
                Err((Some((1, 37)), "did not generate token \"@\"")),
            ),
            (
                "class A { void f(A<int @X(f() @Y) []> @Z [] ... p) { } }",
                Err((Some((1, 27)), "expected token: '@'; generated ) instead")),
            ),
            (
                "class A { void f(a.@X(f() @Y) B @Z [] ... p) { } }",
                Err((Some((1, 23)), "expected token: '@'; generated ) instead")),
            ),
            (
                "class A { void f(int @Z(f() @X) [] @B [] @V ... c) { } }",
                Err((Some((1, 25)), "expected token: '@'; generated ) instead")),
            ),
            (
                "class A { void f(int @Z(f() @X) [] @B [] c) { } }",
                Err((Some((1, 29)), "illegal start of type")),
            ),
            (
                "class A { void f(int @Z(f() @X) [] @B(g() @C) [] ... c) { } }",
                Err((Some((1, 25)), "expected token: '@'; generated ) instead")),
            ),
            (
                "class A { void f(int @Z(\"s\" @X) [] @B [] ... c) { } }",
                Err((Some((1, 29)), "did not generate token \"@\"")),
            ),
            (
                "class A { A(int @Z(f() @X) [] @B [] ... c) { } }",
                Err((Some((1, 24)), "did not generate token \"@\"")),
            ),
            (
                "class A { void f(int @Z(f()\n @X) [] @B [] ... c) { } }",
                Err((Some((2, 2)), "did not generate token \"@\"")),
            ),
            (
                "class A { void f(int[].@Q(f() @Y) D @X [] @Z [] ... p) { } }",
                Err((Some((1, 27)), "expected token: '@'; generated ) instead")),
            ),
            (
                "class A { void f(int @Q @Z(f() @X) [] @B [] ... c) { } }",
                Err((Some((1, 32)), "did not generate token \"@\"")),
            ),
            (
                "class A { void f(int @Z(f() @X) @B [] ... c) { } }",
                Err((Some((1, 25)), "expected token: '@'; generated ) instead")),
            ),
            (
                "class A { void f(int @Z(f() @X) [] [] ... c) { } }",
                Err((Some((1, 25)), "expected token: '@'; generated ) instead")),
            ),
            (
                "class A { void f(A<int @X> [] @B [] ... c) { } }",
                Err((Some((1, 20)), "expected token: '@'; generated > instead")),
            ),
            (
                "class A { void f(D @Z(f() @X) @B [] @Z() [] ... c) { } }",
                Err((Some((1, 27)), "did not generate token \"@\"")),
            ),
            (
                "class A { void f(D @Z(new Object() { int f @X; }) @B [] @Z() [] ... c) { } }",
                Err((Some((1, 44)), "did not generate token \"@\"")),
            ),
            (
                "class A { Object o = (int @Z(f() @X) [] @B [] ... c) -> 1; }",
                Err((Some((1, 34)), "did not generate token \"@\"")),
            ),
            (
                "class A { Object o = (int @Z [] @B ... c) -> 1; }",
                Ok("class A {\n  Object o = (int @Z [] @B ... c) -> 1;\n}\n"),
            ),
            (
                "class A { void f(int @Z(f() @X) [] @B [] @C [] ... c) { } }",
                Err((Some((1, 29)), "did not generate token \"@\"")),
            ),
        ];
        for (input, expected) in cases {
            let formatted = crate::pipeline::Profile::Gjf.pipeline()(input);

            assert_eq!(
                formatted,
                expected
                    .map(str::to_owned)
                    .map_err(|(place, message)| Located {
                        line_column: place.map(|(line, column)| LineColumn { line, column }),
                        message: message.to_owned(),
                    }),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_gjf_pipeline_with_annotations_behind_an_expression_before_an_ellipsis_then_returns_the_error_of_the_oracle()
     {
        let cases = [
            (
                "class A { void f(int @X(\"s\" @C .length()) [] ... c) { } }",
                (
                    Some((1, 25)),
                    "expected token: '\"s\"'; generated \"s\" @C .length instead",
                ),
            ),
            (
                "class A { void f(int @X(\"s\" @C) [] ... c) { } }",
                (
                    Some((1, 25)),
                    "expected token: '\"s\"'; generated \"s\" @C instead",
                ),
            ),
            (
                "class A { void f(int @X(1 @C) [] ... c) { } }",
                (Some((1, 25)), "expected token: '1'; generated 1 @C instead"),
            ),
            (
                "class A { void f(int @X(null @C) [] ... c) { } }",
                (
                    Some((1, 25)),
                    "expected token: 'null'; generated null @C instead",
                ),
            ),
            (
                "class A { void f(int @X(true @C) [] ... c) { } }",
                (
                    Some((1, 25)),
                    "expected token: 'true'; generated true @C instead",
                ),
            ),
            (
                "class A { void f(int @X('c' @C) [] ... c) { } }",
                (
                    Some((1, 25)),
                    "expected token: ''c''; generated 'c' @C instead",
                ),
            ),
            (
                "class A { void f(int[] @X(\"s\" @a.D) ... p) { } }",
                (
                    Some((1, 27)),
                    "expected token: '\"s\"'; generated \"s\" @a.D instead",
                ),
            ),
            (
                "class A { void f(int @X(1.5f @B) [] ... c) { } }",
                (
                    Some((1, 25)),
                    "expected token: '1.5f'; generated 1.5f @B instead",
                ),
            ),
            (
                "class A { void f(int @X(1L @B @C(2)) [] ... c) { } }",
                (
                    Some((1, 25)),
                    "expected token: '1L'; generated 1L @B @C(2) instead",
                ),
            ),
            (
                "class A { void f(int @X(\"s\" @B() ) ... c) { } }",
                (
                    Some((1, 25)),
                    "expected token: '\"s\"'; generated \"s\" @B() instead",
                ),
            ),
            (
                "class A { void f(int @X(1 /* a */ @B /* b */ (1)) [] ... c) { } }",
                (
                    Some((1, 25)),
                    "expected token: '1'; generated 1 /* a */ @B /* b */ (1) instead",
                ),
            ),
            (
                "class A { void f(int @X(\"s\"\n@B) ... c) { } }",
                (
                    Some((1, 25)),
                    "expected token: '\"s\"'; generated \"s\" (...)",
                ),
            ),
            (
                "class A { void f(int @X(-1 @B) [] ... c) { } }",
                (Some((1, 25)), "expected token: '1'; generated 1 @B instead"),
            ),
            (
                "class A { void f(int @X(- 1L @B) [] ... c) { } }",
                (
                    Some((1, 25)),
                    "expected token: '1L'; generated 1L @B instead",
                ),
            ),
            (
                "class A { void f(int @X(-/* c */1 @B) [] ... c) { } }",
                (
                    Some((1, 25)),
                    "expected token: '1'; generated /* c */1 @B instead",
                ),
            ),
            (
                "class A { void f(int @X(-1.0 @B) [] ... c) { } }",
                (
                    Some((1, 26)),
                    "expected token: '1.0'; generated 1.0 @B instead",
                ),
            ),
            (
                "class A { void f(int @X(+1 @B) [] ... c) { } }",
                (Some((1, 26)), "expected token: '1'; generated 1 @B instead"),
            ),
            (
                "class A { void f(int @X(~1 @B) [] ... c) { } }",
                (Some((1, 26)), "expected token: '1'; generated 1 @B instead"),
            ),
            (
                "class A { void f(int @X(- -1 @B) [] ... c) { } }",
                (Some((1, 27)), "expected token: '1'; generated 1 @B instead"),
            ),
            (
                "class A { void f(int @X((int) -1 @B) [] ... c) { } }",
                (Some((1, 31)), "expected token: '1'; generated 1 @B instead"),
            ),
            (
                "class A { void f(int @X((1 @B)) [] ... c) { } }",
                (Some((1, 26)), "expected token: '1'; generated 1 @B instead"),
            ),
            (
                "class A { void f(int @X(f(1 @B, 2)) [] ... c) { } }",
                (Some((1, 27)), "expected token: '1'; generated 1 @B instead"),
            ),
            (
                "class A { void f(int @X({1 @B, 2 @C}) [] ... c) { } }",
                (Some((1, 26)), "expected token: '1'; generated 1 @B instead"),
            ),
            (
                "class A { void f(int @X(new int[1 @B]) ... c) { } }",
                (Some((1, 33)), "expected token: '1'; generated 1 @B instead"),
            ),
            (
                "class A { void f(int @X(a ? 1 @B : 2) [] ... c) { } }",
                (Some((1, 29)), "expected token: '1'; generated 1 @B instead"),
            ),
            (
                "class A { void f(int @X(\"a\" + \"b\" @B + \"c\") [] ... c) { } }",
                (
                    Some((1, 31)),
                    "expected token: '\"b\"'; generated \"b\" @B instead",
                ),
            ),
            (
                "class A { void f(int @X(() -> 1 @B) [] ... c) { } }",
                (Some((1, 31)), "expected token: '1'; generated 1 @B instead"),
            ),
            (
                "class A { void f(int @X(switch (1) { case -1 @B -> 2; }) ... c) { } }",
                (Some((1, 43)), "expected token: '1'; generated 1 @B instead"),
            ),
            (
                "class A { Object o = (int @X(1 @B) [] ... c) -> 1; }",
                (Some((1, 30)), "expected token: '1'; generated 1 @B instead"),
            ),
            (
                "class A { void f(int @X(this @C) [] ... c) { } }",
                (Some((1, 25)), "expected token: '@'; generated ) instead"),
            ),
            (
                "class A { void f(int @X((1) @B) [] ... c) { } }",
                (Some((1, 26)), "expected token: '@'; generated ) instead"),
            ),
            (
                "class A { void f(int @X(int.class @B) [] ... c) { } }",
                (Some((1, 25)), "expected token: '@'; generated ) instead"),
            ),
            (
                "class A { void f(int @X(A.this @B) [] ... c) { } }",
                (Some((1, 25)), "expected token: '@'; generated ) instead"),
            ),
            (
                "class A { void f(int @X(super.a @B) [] ... c) { } }",
                (Some((1, 25)), "expected token: '@'; generated ) instead"),
            ),
            (
                "class A { void f(int @X(\"s\".length() @B) ... c) { } }",
                (Some((1, 25)), "expected token: '@'; generated ) instead"),
            ),
            (
                "class A { void f(int @X(\"s\"[0] @B) ... c) { } }",
                (Some((1, 29)), "expected token: '@'; generated ) instead"),
            ),
            (
                "class A { void f(int @X(1 @B ++) [] ... c) { } }",
                (Some((1, 25)), "expected token: '@'; generated + instead"),
            ),
            (
                "class A { void f(int @X(\"s\" @B() .a) ... c) { } }",
                (Some((1, 25)), "expected token: '@'; generated . instead"),
            ),
            (
                "class A { void f(int @X(\"s\" @B() [0]) ... c) { } }",
                (Some((1, 25)), "expected token: '@'; generated [ instead"),
            ),
            (
                "class A { void f(int @X(\"s\" @B() ::a) ... c) { } }",
                (Some((1, 25)), "expected token: '@'; generated : instead"),
            ),
            (
                "class A { void f(int @X(\"s\" @a.D) p) { } }",
                (Some((1, 22)), "illegal start of type"),
            ),
            (
                "class A { void f(int @X(new C() { void g() { a.@A(\"s\" @D) b(); } }) ... p) { } }",
                (
                    Some((1, 46)),
                    "java.lang.AssertionError: a.@A(\"s\") b (...)",
                ),
            ),
            (
                "class A { void f(int @X(new C() { void g() { a.@A('c' @D) b(); } }) ... p) { } }",
                (Some((1, 46)), "java.lang.AssertionError: a.@A('c') b (...)"),
            ),
            (
                "class A { void f(int @X(new C() { void g() { a.@A(\"s\" @D ++) b(); } }) ... p) { } }",
                (
                    Some((1, 46)),
                    "java.lang.AssertionError: a.@A(\"s\"++) b (...)",
                ),
            ),
            (
                "class A { void f(int @X(a instanceof @A B<T>.@C(\"s\" @D) D[]::m) ... p) { } }",
                (None, "Unexpected type tree: B<T>.@C(\"s\") D[]::m (...)"),
            ),
            (
                "class A { void f(int @X(a instanceof @A B<T>[]::m.n(\"s\" @D)) ... p) { } }",
                (None, "Unexpected type tree: B<T>[]::m.n(\"s\") (...)"),
            ),
            (
                "class A { void f(int @X(a instanceof @A B<T>[]::m + -1 @D) ... p) { } }",
                (None, "Unexpected type tree: B<T>[]::m + -1 (...)"),
            ),
        ];
        for (input, (place, message)) in cases {
            let rejection = crate::pipeline::Profile::Gjf.pipeline()(input).err();

            assert_eq!(
                rejection.map(|rejection| (
                    rejection.line_column.map(|at| (at.line, at.column)),
                    rejection.message
                )),
                Some((place, message.to_owned())),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_unused_imports_pipeline_with_annotations_pushed_back_inside_the_type_of_a_parameter_then_returns_what_the_oracle_does()
     {
        let cases = [
            (
                "import p.B;\nimport p.Q;\n\nclass A { void f(A<int @B> ... x) { } }",
                Ok("import p.B;\n\nclass A { void f(A<int @B> ... x) { } }"),
            ),
            (
                "import p.B;\nimport p.Q;\n\nclass A { Object o = (A<int @B> ... x) -> 1; }",
                Ok("import p.B;\n\nclass A { Object o = (A<int @B> ... x) -> 1; }"),
            ),
            (
                "import p.B;\nimport p.Q;\n\nrecord R(A<int @B> ... x) { }",
                Ok("import p.B;\n\nrecord R(A<int @B> ... x) { }"),
            ),
            (
                "import p.Y;\nimport p.Q;\n\nclass A { void f(int @X(f() @Y) ... c) { } }",
                Ok("\nclass A { void f(int @X(f() @Y) ... c) { } }"),
            ),
            (
                "import p.Y;\nimport p.Q;\n\nclass A { void f(A<int[] @Y> ... c) { } }",
                Ok("import p.Y;\n\nclass A { void f(A<int[] @Y> ... c) { } }"),
            ),
            (
                "import p.D;\nimport p.Q;\n\nclass A { void f(A<B<C> @D> ... y) { } }",
                Ok("import p.D;\n\nclass A { void f(A<B<C> @D> ... y) { } }"),
            ),
            (
                "import p.D;\nimport p.Q;\n\nclass A { void f(A<? extends int[] @D> ... y) { } }",
                Ok("import p.D;\n\nclass A { void f(A<? extends int[] @D> ... y) { } }"),
            ),
            (
                "import p.B;\nimport p.Q;\n\nclass A { void f(A<@X((c) -> 1) D, int @B> ... x) { } }",
                Ok("import p.B;\n\nclass A { void f(A<@X((c) -> 1) D, int @B> ... x) { } }"),
            ),
            (
                "import p.B;\nimport p.Q;\n\nclass A { void f(int @X(() -> { int x @B; }) ... c) { } }",
                Ok("\nclass A { void f(int @X(() -> { int x @B; }) ... c) { } }"),
            ),
            (
                "import p.B;\nimport p.Q;\n\nclass A { void f(int @X(new Object() { int g() @B { } }) [] ... c) { } }",
                Ok(
                    "import p.B;\n\nclass A { void f(int @X(new Object() { int g() @B { } }) [] ... c) { } }",
                ),
            ),
            (
                "import p.B;\nimport p.Q;\n\nclass A { void f(int @X((int[] @B) x) [] ... c) { } }",
                Ok("import p.B;\n\nclass A { void f(int @X((int[] @B) x) [] ... c) { } }"),
            ),
            (
                "import p.B;\nimport p.Q;\n\nclass A { void f(int @X(int[] @B ::new) [] ... c) { } }",
                Ok("import p.B;\n\nclass A { void f(int @X(int[] @B ::new) [] ... c) { } }"),
            ),
            (
                "import p.B;\nimport p.C;\nimport p.Q;\n\nclass A { void f(int[] @B() .x @C ... y) { } }",
                Ok("import p.C;\n\nclass A { void f(int[] @B() .x @C ... y) { } }"),
            ),
            (
                "import p.B;\nimport p.C;\nimport p.Q;\n\nclass A { void f(A<int @B> @C ... y) { } }",
                Ok("import p.C;\n\nclass A { void f(A<int @B> @C ... y) { } }"),
            ),
            (
                "import p.B;\nimport p.Q;\n\nclass A { void f(A<int @B> x) { } }",
                Err((Some((4, 24)), "illegal start of type")),
            ),
            (
                "import p.B;\nimport p.C;\n\nclass A { void f(int @A(new int[] @B {1}) [] @C() .b ... x) { } }",
                Ok(
                    "import p.C;\n\nclass A { void f(int @A(new int[] @B {1}) [] @C() .b ... x) { } }",
                ),
            ),
            (
                "import p.B;\nimport p.C;\n\nclass A { void f(int @A(new int[] @B {1}) [] @C() .b x) { } }",
                Err((Some((4, 46)), "illegal start of type")),
            ),
            (
                "import p.B;\nimport p.C;\n\nclass A { void f(int @A(new int[] @B {1}) [] .b ... x) { } }",
                Ok("import p.B;\n\nclass A { void f(int @A(new int[] @B {1}) [] .b ... x) { } }"),
            ),
        ];
        for (input, expected) in cases {
            let formatted = crate::pipeline::Profile::UnusedImports.pipeline()(input);

            assert_eq!(
                formatted,
                expected
                    .map(str::to_owned)
                    .map_err(|(place, message)| Located {
                        line_column: place.map(|(line, column)| LineColumn { line, column }),
                        message: message.to_owned(),
                    }),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_pipeline_with_brackets_behind_an_implicit_lambda_parameter_then_returns_javac_s_error()
    {
        let cases = [
            (
                "class A { Object o = (a, b @A []",
                ((1, 33), "reached end of file while parsing"),
            ),
            (
                "class A { Object o = (a, b @A [] ;",
                ((1, 33), "')' expected"),
            ),
            (
                "class A { Object o = (a, b []",
                ((1, 30), "reached end of file while parsing"),
            ),
            ("class A { Object o = (a, b [] ;", ((1, 30), "')' expected")),
            (
                "class A { Object o = (a, b @X [] @Y",
                ((1, 34), "reached end of file while parsing"),
            ),
            (
                "class A { Object o = (a [] @X, b) -> 1; }",
                ((1, 28), "illegal start of expression"),
            ),
            (
                "class A { Object o = (a, b [] @X, c) -> 1; }",
                ((1, 31), "illegal start of expression"),
            ),
            (
                "class A { Object o = (a, b [], c ->",
                ((1, 33), "')' expected"),
            ),
            (
                "class A { Object o = (a, b [], c) ; }",
                ((1, 34), "-> expected"),
            ),
            (
                "class A { Object o = (a, b [], c)",
                ((1, 34), "reached end of file while parsing"),
            ),
            (
                "class A { Object o = (a [], b) ->",
                ((1, 34), "reached end of file while parsing"),
            ),
            (
                "class A { Object o = (a [], b) -> 1 #; }",
                ((1, 37), "illegal character: '#'"),
            ),
            (
                "class A { Object o = (a [], b) -> { # }; }",
                ((1, 37), "illegal character: '#'"),
            ),
            (
                "class A { Object o = (a, b @A []) -> 1; }",
                ((1, 24), "')' expected"),
            ),
            (
                "class A { Object o = (a, b []) -> 1; }",
                ((1, 24), "')' expected"),
            ),
            (
                "class A { Object o = (a, b @A",
                ((1, 28), "reached end of file while parsing"),
            ),
            (
                "class A { Object o = (a [], b",
                ((1, 27), "'.class' expected"),
            ),
            (
                "class A { Object o = (a @X, b) -> 1; }",
                ((1, 25), "illegal start of expression"),
            ),
            (
                "class A { Object o = (_ [], b) -> 1; }",
                (
                    (1, 23),
                    "the underscore keyword '_' is not allowed to be followed by brackets",
                ),
            ),
            (
                "class A { Object o = (a, b [] [, c) -> 1; }",
                ((1, 24), "')' expected"),
            ),
            (
                "class A { Object o = (a, b @X(new int[] @Y {}) [], c) -> 1; }",
                ((1, 41), "illegal start of expression"),
            ),
            (
                "class A { Object o = (a [@X] [], b) -> 1; }",
                ((1, 28), "illegal start of expression"),
            ),
            (
                "class A { Object o = (a [] ..., b) -> 1; }",
                ((1, 31), "<identifier> expected"),
            ),
            (
                "class A { Object o = (a [#], b) -> 1; }",
                ((1, 26), "illegal character: '#'"),
            ),
            (
                "class A { void f(int @X((a, b @Y) -> 1) ... c) { } }",
                ((1, 27), "')' expected"),
            ),
            (
                "class A { Object o = (a [], b) -> { }.g(; }",
                ((1, 41), "illegal start of expression"),
            ),
            (
                "class A { Object o = (a [], b) -> { }.g(1; }",
                ((1, 42), "')' or ',' expected"),
            ),
            (
                "class A { Object o = (a [], b) -> { int; }; }",
                ((1, 37), "not a statement"),
            ),
            (
                "class A { Object o = (a [], b) -> (c [], d) -> ; }",
                ((1, 48), "illegal start of expression"),
            ),
            (
                "class A { Object o = (a [], b) -> g((c [] @X, d) -> 1); }",
                ((1, 43), "illegal start of expression"),
            ),
            (
                "class A { Object o = (a [], b) -> { \"x }; }",
                ((1, 37), "unclosed string literal"),
            ),
            (
                "class A { Object o = (a [/* c, b) -> 1; }",
                ((1, 26), "unclosed comment"),
            ),
            (
                "class A { Object o = (a [], _ [], c) -> 1; }",
                (
                    (1, 29),
                    "the underscore keyword '_' is not allowed to be followed by brackets",
                ),
            ),
            (
                "class A { Object o = (a [], b.c) -> 1; }",
                ((1, 29), "<identifier> expected"),
            ),
            (
                "class A { Object o = (a [], b,) -> 1; }",
                ((1, 27), "')' expected"),
            ),
            (
                "class A { Object o = (a [0], b) -> 1; }",
                ((1, 28), "')' expected"),
            ),
            (
                "class A { Object o = (assert [], c) -> 1; }",
                (
                    (1, 23),
                    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
                ),
            ),
            (
                "class A { Object o = (a [], int, _) -> { }; }",
                ((1, 28), "')' expected"),
            ),
            (
                "class A { Object o = (var @X [], yield [] [] @Y, c) -> 1; }",
                ((1, 46), "illegal start of expression"),
            ),
            (
                "class A { Object o = (a @X @Y [] [] @Z, b) -> 1; }",
                ((1, 37), "illegal start of expression"),
            ),
            (
                "class A { Object o = (a \\u005b], b) -> ; }",
                ((1, 40), "illegal start of expression"),
            ),
            (
                "class A { Object o = (D) (a [], b) -> ; }",
                ((1, 39), "illegal start of expression"),
            ),
            (
                "class A { Object o = x ? (a [], b) -> { int; } : 2; }",
                ((1, 41), "not a statement"),
            ),
            (
                "class A { void f() { g(x, (a [], b) -> ); } }",
                ((1, 40), "illegal start of expression"),
            ),
            (
                "class A { void f(@X((a [], b) -> ) int x) { } }",
                ((1, 34), "illegal start of expression"),
            ),
            (
                "class A { void f(Object o) { switch (o) { case R(@X((a [], b) -> ) int x) -> { } } } }",
                ((1, 66), "illegal start of expression"),
            ),
            (
                "class A { void f(Object o) { switch (o) { case R r when g((a [], b) -> ) -> { } } } }",
                ((1, 72), "illegal start of expression"),
            ),
            (
                "class A { void f(int @X((a [] @Y, d) -> ) ... c) { } }",
                ((1, 41), "illegal start of expression"),
            ),
            (
                "class A { void f(int @X((a, d @Y [] @Z) -> 1) ... c) { } }",
                ((1, 27), "')' expected"),
            ),
            (
                "class A { Object o = (a [], b) -> 1; int; }",
                ((1, 41), "<identifier> expected"),
            ),
            (
                "class A { Object o = (a [], b) -> { int x = 1",
                ((1, 46), "reached end of file while parsing"),
            ),
        ];
        for (input, ((line, column), message)) in cases {
            for profile in [
                crate::pipeline::Profile::Gjf,
                crate::pipeline::Profile::UnusedImports,
            ] {
                let formatted = profile.pipeline()(input);

                assert_eq!(
                    formatted,
                    Err(Located {
                        line_column: Some(LineColumn { line, column }),
                        message: message.to_owned(),
                    }),
                    "{input:?}"
                );
            }
        }
    }

    #[test]
    fn when_pipeline_in_gjf_with_brackets_behind_an_implicit_lambda_parameter_then_returns_the_crash_at_the_outermost_lambda()
     {
        let cases = [
            ("class A { Object o = (a [], b) -> 1; }", (1, 22)),
            ("class A { Object o = (a @A [], b) -> 1; }", (1, 22)),
            ("class A { Object o = (var[], b) -> 1; }", (1, 22)),
            (
                "class A { void f(int @X((a, b [] @Y, d) -> 1) ... c) { } }",
                (1, 25),
            ),
            ("class A { Object o = (a, b [], c) -> 1; }", (1, 22)),
            (
                "class A { Object o = (a, b @X [] @Y [], c [], d) -> 1; }",
                (1, 22),
            ),
            ("class A { Object o = (yield [], b) -> 1; }", (1, 22)),
            ("class A { Object o = (record [], b) -> 1; }", (1, 22)),
            ("class A { Object o = (a \\u005b], b) -> 1; }", (1, 22)),
            ("class A { Object o = (a [/* c */], b) -> 1; }", (1, 22)),
            ("class A { Object o = (a [],, b) -> 1; }", (1, 22)),
            ("class A { Object o = (a [], b) -> { }; }", (1, 22)),
            ("class A { Object o = (a [], b) -> { }.g(); }", (1, 22)),
            (
                "class A { Object o = (a [], b) -> (c [], d) -> 1; }",
                (1, 22),
            ),
            ("class A { Object o = (Object) (a [], b) -> 1; }", (1, 31)),
            ("class A { Object o = g(x, (a [], b) -> 1, y); }", (1, 27)),
            ("class A { Object o = x ? (a [], b) -> 1 : 2; }", (1, 26)),
            ("@X((a [], b) -> 1) class A { }", (1, 4)),
            ("@X((a [], b) -> 1) int x;", (1, 4)),
            (
                "class A { void f(Object o) { switch (o) { case R(@X((a [], b) -> 1) int x) -> { } } } }",
                (1, 53),
            ),
            (
                "class A { void f(Object o) { switch (o) { case R r when g((a [], b) -> 1) -> { } } } }",
                (1, 59),
            ),
            (
                "class A { void f(int x @X((a [], b) -> 1) []) { } }",
                (1, 27),
            ),
            (
                "class A { void f(int @X((a [] @Y, d) -> 1) ... c) { } }",
                (1, 25),
            ),
            (
                "import p.X; class A { Object o = (a @X [], b) -> 1; }",
                (1, 34),
            ),
            ("class A { Object o = (a [] [], b) -> 1; }", (1, 22)),
            ("class A { Object o = (a\\u005b], b) -> 1; }", (1, 22)),
            ("class A { Object o = g((a [], b) -> 1); }", (1, 24)),
            (
                "import p.X; import p.Y; class A { Object o = (a, b [] @Y [], c) -> { }; }",
                (1, 46),
            ),
        ];
        for (input, (line, column)) in cases {
            let formatted = crate::pipeline::Profile::Gjf.pipeline()(input);

            assert_eq!(
                formatted,
                Err(Located {
                    line_column: Some(LineColumn { line, column }),
                    message: "java.lang.NullPointerException: Cannot invoke \"com.sun.source.tree.Tree.getKind()\" because \"node\" is null (...)".to_owned(),
                }),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_pipeline_in_unused_imports_with_brackets_behind_an_implicit_lambda_parameter_then_returns_the_source_without_its_unused_imports()
     {
        let cases = [
            ("", "", "class A { Object o = (a [], b) -> 1; }"),
            ("", "", "class A { Object o = (a @A [], b) -> 1; }"),
            ("", "", "class A { Object o = (var[], b) -> 1; }"),
            (
                "",
                "",
                "class A { void f(int @X((a, b [] @Y, d) -> 1) ... c) { } }",
            ),
            ("", "", "class A { Object o = (a, b [], c) -> 1; }"),
            (
                "",
                "",
                "class A { Object o = (a, b @X [] @Y [], c [], d) -> 1; }",
            ),
            ("", "", "class A { Object o = (yield [], b) -> 1; }"),
            ("", "", "class A { Object o = (record [], b) -> 1; }"),
            ("", "", "class A { Object o = (a \\u005b], b) -> 1; }"),
            ("", "", "class A { Object o = (a [/* c */], b) -> 1; }"),
            ("", "", "class A { Object o = (a [],, b) -> 1; }"),
            ("", "", "class A { Object o = (a [], b) -> { }; }"),
            ("", "", "class A { Object o = (a [], b) -> { }.g(); }"),
            (
                "",
                "",
                "class A { Object o = (a [], b) -> (c [], d) -> 1; }",
            ),
            ("", "", "class A { Object o = (Object) (a [], b) -> 1; }"),
            ("", "", "class A { Object o = g(x, (a [], b) -> 1, y); }"),
            ("", "", "class A { Object o = x ? (a [], b) -> 1 : 2; }"),
            ("", "", "@X((a [], b) -> 1) class A { }"),
            ("", "", "@X((a [], b) -> 1) int x;"),
            (
                "",
                "",
                "class A { void f(Object o) { switch (o) { case R(@X((a [], b) -> 1) int x) -> { } } } }",
            ),
            (
                "",
                "",
                "class A { void f(Object o) { switch (o) { case R r when g((a [], b) -> 1) -> { } } } }",
            ),
            (
                "",
                "",
                "class A { void f(int x @X((a [], b) -> 1) []) { } }",
            ),
            (
                "",
                "",
                "class A { void f(int @X((a [] @Y, d) -> 1) ... c) { } }",
            ),
            (
                "import p.X; ",
                "import p.X; ",
                "class A { Object o = (a @X [], b) -> 1; }",
            ),
            ("", "", "class A { Object o = (a [] [], b) -> 1; }"),
            ("", "", "class A { Object o = (a\\u005b], b) -> 1; }"),
            ("", "", "class A { Object o = g((a [], b) -> 1); }"),
            (
                "import p.X; import p.Y; ",
                "import p.Y; ",
                "class A { Object o = (a, b [] @Y [], c) -> { }; }",
            ),
        ];
        for (imports, used, class) in cases {
            let input = format!("{imports}{class}");

            let formatted = crate::pipeline::Profile::UnusedImports.pipeline()(&input);

            assert_eq!(formatted, Ok(format!("{used}{class}")), "{input:?}");
        }
    }

    #[test]
    fn when_format_cleaned_with_brackets_behind_an_implicit_lambda_parameter_then_returns_the_crash_at_the_lambda()
     {
        let cases: [(&str, &[usize], (usize, usize)); 7] = [
            (
                "class A { Object o = (a, b) -> 1; int x []; }",
                &[0],
                (1, 22),
            ),
            (
                "class A { Object o = (a, b, c) -> 1; int x []; }",
                &[1],
                (1, 22),
            ),
            (
                "class A { Object o = (a, b, c, d) -> 1; int x []; }",
                &[2],
                (1, 22),
            ),
            (
                "class A { Object o = (a, b) -> 1; int x @X [] @Y []; }",
                &[0],
                (1, 22),
            ),
            (
                "class A { Object o = (a, b, c) -> 1; int x [] @Y []; }",
                &[1],
                (1, 22),
            ),
            (
                "class A { Object o = (a, b, c) -> { }; int x []; }",
                &[0, 1],
                (1, 22),
            ),
            (
                "class A {\n  Object o =\n      (a,\n          b, c) -> 1;\n  int x [];\n}\n",
                &[1],
                (3, 7),
            ),
        ];
        for (input, bracketed, (line, column)) in cases {
            let mut parsed = Parsed::try_from(input.to_owned()).expect("the source parses");
            let [Item::Declaration(declaration)] = parsed.unit.unit.items.as_mut_slice() else {
                panic!("{input:?}");
            };
            let Form::Class { body, .. } = &mut declaration.form else {
                panic!("{input:?}");
            };
            let [Member::Field(field), Member::Field(brackets)] = body.members.as_mut_slice()
            else {
                panic!("{input:?}");
            };
            let Some((_, Initializer::Expression(value))) =
                &mut field.declarators.first.initializer
            else {
                panic!("{input:?}");
            };
            let Operation::Operand(Operand::Lambda(lambda, _)) = &mut value.target.condition else {
                panic!("{input:?}");
            };
            let Parameters::Implicit(enclosed) = &mut lambda.parameters else {
                panic!("{input:?}");
            };
            let (first, rest) = &mut enclosed.listed;
            for (index, parameter) in std::iter::once(first)
                .chain(rest.iter_mut().map(|(_, parameter)| parameter))
                .enumerate()
            {
                if bracketed.contains(&index) {
                    parameter.dimensions = brackets.declarators.first.dimensions.clone().into();
                }
            }

            let formatted = format_cleaned(
                &parsed,
                input::build(&parsed.text, &parsed.tokens),
                &Utf16::default(),
            )
            .map(|formatted| formatted.lines.text)
            .map_err(|unformatted| located_in(input, unformatted));

            assert_eq!(
                formatted,
                Err(Located {
                    line_column: Some(LineColumn { line, column }),
                    message: "java.lang.NullPointerException: Cannot invoke \"com.sun.source.tree.Tree.getKind()\" because \"node\" is null (...)".to_owned(),
                }),
                "{input:?} {bracketed:?}"
            );
        }
    }

    #[test]
    fn when_read_with_names_before_the_name_of_a_variable_then_returns_the_import_of_the_first_and_the_rejection_of_the_last()
     {
        let imports = "import x.b; import x.c; import x.d; ";
        let cases = [
            (
                "class A { void f() { try { } catch (E ",
                ") { } catch (F g) { } } }",
                73,
            ),
            (
                "class A { void f() { try { } catch (final E ",
                ") { } } }",
                79,
            ),
            (
                "class A { void f() { try { } catch (E | F ",
                ") { } } }",
                77,
            ),
            ("record A(int a, B ", ") { }", 53),
            ("record A(int a, B... ", ") { }", 53),
            ("class A { Object o = (int a, B ", ") -> 1; }", 66),
            ("class A { Object o = (int a, B... ", ") -> 1; }", 66),
            ("class A { Object o = (var a, final var ", ") -> 1; }", 58),
        ];
        let qualified = [
            ("b.", "c", "expected token: 'b'; generated c instead"),
            ("b.c.", "d", "expected token: 'b'; generated d instead"),
            ("b.", "b", "expected token: '.'; generated ) instead"),
        ];
        for (before, after, column) in cases {
            for (qualifier, name, message) in qualified {
                let text = format!("{imports}{before}{qualifier}{name}{after}");
                let [formatted, cleaned] = [
                    crate::pipeline::Profile::Gjf,
                    crate::pipeline::Profile::UnusedImports,
                ]
                .map(|profile| {
                    profile.pipeline()(&text).map_err(|rejection| {
                        (
                            rejection.line_column.map(|at| (at.line, at.column)),
                            rejection.message,
                        )
                    })
                });

                assert_eq!(
                    formatted.err(),
                    Some((Some((1, column)), message.to_owned())),
                    "{text}"
                );
                assert_eq!(
                    cleaned.ok(),
                    Some(format!("import x.b; {before}{qualifier}{name}{after}")),
                    "{text}"
                );
            }
        }
    }

    #[test]
    fn when_pipelines_with_a_receiver_in_a_catch_or_a_repeated_or_restricted_name_then_returns_the_rejection_of_gjf_alone()
     {
        let cases = [
            (
                "class A { void f(@X(() -> { try { } catch (E a.this) { } }) int c) { } }",
                44,
                "expected token: 'a'; generated this instead",
            ),
            (
                "class A { void f(@X(() -> { try { } catch (E this.this) { } }) int c) { } }",
                44,
                "expected token: '.'; generated ) instead",
            ),
            (
                "class A { Object o = (var c, var a.var) -> 1; }",
                22,
                "expected token: 'a'; generated ) instead",
            ),
            (
                "class A { Object o = (int c, int a.a, int d) -> 1; }",
                30,
                "expected token: '.'; generated , instead",
            ),
            (
                "class A { void f(@X((int c, int a.b) -> 1) int d) { } }",
                29,
                "expected token: 'a'; generated b instead",
            ),
        ];
        for (source, column, message) in cases {
            let [formatted, cleaned] = [
                crate::pipeline::Profile::Gjf,
                crate::pipeline::Profile::UnusedImports,
            ]
            .map(|profile| {
                profile.pipeline()(source).map_err(|rejection| {
                    (
                        rejection.line_column.map(|at| (at.line, at.column)),
                        rejection.message,
                    )
                })
            });

            assert_eq!(
                formatted.err(),
                Some((Some((1, column)), message.to_owned())),
                "{source}"
            );
            assert_eq!(cleaned.ok().as_deref(), Some(source), "{source}");
        }
    }
}
