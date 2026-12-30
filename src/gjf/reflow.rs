use crate::gjf::escapes;
use crate::gjf::visitor::TEXT_BLOCK_DELIMITER;
use crate::gjf::walk::{Construct, Reader, Taken, Walk};
use crate::lexer::literal::string_value;
use crate::lexer::token::{Punct, Token, TokenClass, TokenKind};
use crate::parser::Unit;
use crate::parser::compilation_unit::CompilationUnit;
use crate::parser::continued::Enclosing;
use crate::parser::grammar::Lexeme;
use crate::parser::operators::{Operand, Operation};
use crate::parser::selectors::{Dotted, Head, Rest};
use std::collections::VecDeque;
use std::ops::Range;

const COLUMN_LIMIT: usize = 100;

const PLUS: TokenKind = TokenKind::Punct(Punct::Plus);

pub type Replacement = ((usize, usize), String);

#[derive(Debug, PartialEq, Eq)]
pub enum Folded<'a> {
    Token(&'a str),
    Text(Vec<u16>),
}

fn literal(operand: &Operand) -> Option<(&Lexeme, &[Rest])> {
    match operand {
        Operand::Headed(head, rest) => match (head.as_ref(), rest.first()) {
            (
                Head::Literal(constant),
                None
                | Some(Rest::Index(_) | Rest::Reference(_) | Rest::Dotted(_, Dotted::Created(_))),
            ) if matches!(
                constant.token.kind,
                TokenKind::StringLiteral | TokenKind::TextBlock
            ) =>
            {
                Some((constant, rest))
            }
            _ => None,
        },
        _ => None,
    }
}

fn link(leaf: &Operation) -> Option<&Lexeme> {
    match leaf {
        Operation::Operand(operand) => match literal(operand) {
            Some((constant, [])) => Some(constant),
            Some(_) | None => None,
        },
        Operation::Binary(..) | Operation::TypeTest(..) => None,
    }
}

fn operands<'a>(operation: &'a Operation, before: Vec<&'a Operation>) -> Vec<&'a Operation> {
    match operation {
        Operation::Binary(left, operator, _, right) if operator.token.kind == PLUS => {
            operands(right, operands(left, before))
        }
        _ => {
            let mut flat = before;
            flat.push(operation);
            flat
        }
    }
}

fn column(input: &str, position: usize) -> usize {
    let line_start = input[..position].rfind('\n').map_or(0, |index| index + 1);
    input[line_start..position].encode_utf16().count()
}

fn line_end(input: &str, position: usize) -> usize {
    let rest = &input[position..];
    rest.find(['\n', '\r'])
        .map_or(input.len(), |offset| position + offset)
}

fn replacements(
    input: &str,
    chain: &[Option<&Lexeme>],
    found: Vec<Replacement>,
) -> Vec<Replacement> {
    let joinable = |left: Option<&Lexeme>, right: Option<&Lexeme>| match (left, right) {
        (Some(left), Some(right)) => input[left.token.end..right.token.start]
            .chars()
            .all(|c| c.is_whitespace() || c == '"' || c == '+'),
        _ => false,
    };
    let long = |link: &Option<&Lexeme>| {
        link.is_some_and(|literal| {
            !input[literal.token.start..].starts_with(TEXT_BLOCK_DELIMITER)
                && column(input, line_end(input, literal.token.end)) > COLUMN_LIMIT
        })
    };
    let mut found = found;
    found.extend(
        chain
            .iter()
            .enumerate()
            .filter(|(_, link)| long(link))
            .map(|(index, _)| {
                let start_index = (0..index)
                    .rev()
                    .take_while(|&before| joinable(chain[before], chain[before + 1]))
                    .last()
                    .unwrap_or(index);
                let end_index = (index + 1..chain.len())
                    .take_while(|&after| joinable(chain[after - 1], chain[after]))
                    .last()
                    .map_or(index + 1, |after| after + 1);
                let chosen: Vec<&Lexeme> = chain[start_index..end_index]
                    .iter()
                    .flatten()
                    .copied()
                    .collect();
                let first_start = chosen[0].token.start;
                let last_end = chosen[chosen.len() - 1].token.end;
                let trailing = input[last_end..line_end(input, last_end)]
                    .encode_utf16()
                    .count();
                let texts = chosen.iter().map(|literal| {
                    let mut within = input[literal.token.start + 1..literal.token.end].chars();
                    within.next_back();
                    within.as_str()
                });
                let text = reflow(
                    column(input, first_start),
                    trailing,
                    &string_components(texts),
                    start_index == 0,
                );
                ((first_start, last_end), text)
            }),
    );
    found
}

struct Long<'a> {
    input: &'a str,
}

impl Reader for Long<'_> {
    type Found = Replacement;

    fn read(&self, _: Construct, found: Vec<Replacement>) -> Vec<Replacement> {
        found
    }

    fn take(&self, taken: Taken, found: Vec<Replacement>) -> Vec<Replacement> {
        match taken {
            Taken::Operation(operation @ Operation::Binary(_, operator, _, _))
                if operator.token.kind == PLUS =>
            {
                let leaves = operands(operation, Vec::new());
                let chain: Vec<Option<&Lexeme>> = leaves.iter().map(|leaf| link(leaf)).collect();
                leaves
                    .iter()
                    .zip(&chain)
                    .filter(|(_, link)| link.is_none())
                    .fold(
                        replacements(self.input, &chain, found),
                        |found, (leaf, _)| leaf.walk(self, found),
                    )
            }
            Taken::Operation(_) => taken.walk(self, found),
            Taken::Operand(operand) => match literal(operand) {
                Some((literal, rest)) => {
                    rest.walk(self, replacements(self.input, &[Some(literal)], found))
                }
                None => taken.walk(self, found),
            },
            Taken::Continued(first, rest) => {
                let (found, chain) = std::iter::once(first).chain(rest).fold(
                    (found, vec![None]),
                    |(found, chain), enclosing| match enclosing {
                        Enclosing::Binary(operator, right) if operator.token.kind == PLUS => {
                            let leaves = operands(right, Vec::new());
                            let links: Vec<Option<&Lexeme>> =
                                leaves.iter().map(|leaf| link(leaf)).collect();
                            let found = leaves
                                .iter()
                                .zip(&links)
                                .filter(|(_, link)| link.is_none())
                                .fold(found, |found, (leaf, _)| leaf.walk(self, found));
                            let mut chain = chain;
                            chain.extend(links);
                            (found, chain)
                        }
                        Enclosing::Binary(..) | Enclosing::TypeTest(..) => (
                            enclosing.walk(self, replacements(self.input, &chain, found)),
                            vec![None],
                        ),
                    },
                );
                replacements(self.input, &chain, found)
            }
        }
    }
}

struct Folds;

impl Folds {
    fn inside(&self, operation: &Operation, found: Vec<Range<usize>>) -> Vec<Range<usize>> {
        match operation {
            Operation::Operand(operand) => operand.walk(self, found),
            Operation::Binary(left, _, _, right) => self.inside(right, self.inside(left, found)),
            Operation::TypeTest(tested, _, target) => target.walk(self, self.inside(tested, found)),
        }
    }
}

impl Reader for Folds {
    type Found = Range<usize>;

    fn read(&self, _: Construct, found: Vec<Range<usize>>) -> Vec<Range<usize>> {
        found
    }

    fn take(&self, taken: Taken, found: Vec<Range<usize>>) -> Vec<Range<usize>> {
        let chain: Vec<Option<&Lexeme>> = match taken {
            Taken::Operation(root) => operands(root, Vec::new()).into_iter().map(link).collect(),
            Taken::Operand(_) => Vec::new(),
            Taken::Continued(first, rest) => {
                let summed: Vec<&Operation> = std::iter::once(first)
                    .chain(rest)
                    .rev()
                    .map_while(|enclosing| match enclosing {
                        Enclosing::Binary(operator, right) if operator.token.kind == PLUS => {
                            Some(right.as_ref())
                        }
                        Enclosing::Binary(..) | Enclosing::TypeTest(..) => None,
                    })
                    .collect();
                std::iter::once(None)
                    .chain(
                        summed
                            .into_iter()
                            .rev()
                            .flat_map(|right| operands(right, Vec::new()))
                            .map(link),
                    )
                    .collect()
            }
        };
        let folded = {
            let mut folded = found;
            folded.extend(chain.split(Option::is_none).filter_map(|run| match run {
                [Some(first), .., Some(last)] => Some(first.token.start..last.token.end),
                _ => None,
            }));
            folded
        };
        match taken {
            Taken::Operation(root) => self.inside(root, folded),
            Taken::Operand(_) => taken.walk(self, folded),
            Taken::Continued(first, rest) => std::iter::once(first).chain(rest).fold(
                folded,
                |found, enclosing| match enclosing {
                    Enclosing::Binary(_, right) => self.inside(right, found),
                    Enclosing::TypeTest(_, target) => target.walk(self, found),
                },
            ),
        }
    }
}

fn text(input: &str, unit: &Unit, literal: &Token) -> Vec<u16> {
    let spelled = &input[literal.start..literal.end];
    let decoded: Vec<char> = escapes::decoded(spelled, literal.start, &unit.text)
        .chars()
        .collect();
    string_value(&decoded)
        .encode_utf16()
        .map(|code| match code {
            0xd800..=0xdfff => 0xfffd,
            code => code,
        })
        .collect()
}

pub fn folded<'a>(input: &'a str, unit: &Unit) -> Vec<Folded<'a>> {
    let runs = unit.unit.walk(&Folds, Vec::new());
    unit.tokens()
        .iter()
        .filter(|token| matches!(token.kind.class(), TokenClass::Significant))
        .fold(Vec::new(), |mut before, token| {
            let within = runs
                .iter()
                .any(|run| run.start < token.start && token.start < run.end);
            match (token.kind, within, before.last_mut()) {
                (PLUS, true, _) => {}
                (
                    TokenKind::StringLiteral | TokenKind::TextBlock,
                    true,
                    Some(Folded::Text(earlier)),
                ) => {
                    earlier.extend(text(input, unit, token));
                }
                (TokenKind::StringLiteral | TokenKind::TextBlock, _, _) => {
                    before.push(Folded::Text(text(input, unit, token)));
                }
                _ => before.push(Folded::Token(&input[token.start..token.end])),
            }
            before
        })
}

pub fn wrap(input: &str, unit: &CompilationUnit) -> Vec<Replacement> {
    let computed = unit.walk(&Long { input }, Vec::new());
    let mut replacements: Vec<Replacement> = Vec::new();
    for (range, text) in computed {
        replacements.retain(|(existing, _)| *existing != range);
        replacements.push((range, text));
    }
    replacements.sort_by_key(|((start, _), _)| *start);
    replacements
}

pub fn apply(input: &str, replacements: &[Replacement]) -> String {
    let (output, cursor) = replacements.iter().fold(
        (String::new(), 0),
        |(output, cursor), ((start, end), text)| (output + &input[cursor..*start] + text, *end),
    );
    output + &input[cursor..]
}

fn split_points(chars: &[char]) -> Vec<usize> {
    let escaped =
        |at: usize, what: char| chars.get(at) == Some(&'\\') && chars.get(at + 1) == Some(&what);
    let newline = |at: usize| match (escaped(at, 'r'), escaped(at + 2, 'n'), escaped(at, 'n')) {
        (true, true, _) => 4,
        (true, false, _) | (false, _, true) => 2,
        (false, _, false) => 0,
    };
    let mut points = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        match (
            chars[index].is_whitespace(),
            escaped(index, 't'),
            newline(index),
        ) {
            (true, _, _) => {
                points.push(index);
                index += 1;
            }
            (false, true, _) => {
                points.push(index);
                index += 2;
            }
            (false, false, 0) => {
                index += match chars[index] {
                    '\\' => 2,
                    _ => 1,
                };
            }
            (false, false, _) => {
                while newline(index) > 0 {
                    index += newline(index);
                }
                points.push(index);
            }
        }
    }
    points
}

fn string_components<'a>(texts: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    let mut piece = String::new();
    for text in texts {
        let chars: Vec<char> = text.chars().collect();
        let start = split_points(&chars).into_iter().fold(0, |start, split| {
            match split > start || !piece.is_empty() {
                true => {
                    piece.extend(&chars[start..split]);
                    result.push(std::mem::take(&mut piece));
                    split
                }
                false => start,
            }
        });
        if !piece.is_empty() {
            result.push(std::mem::take(&mut piece));
        }
        piece.extend(&chars[start..]);
    }
    if !piece.is_empty() {
        result.push(piece);
    }
    result
}

struct Reflowed {
    width: isize,
    continuing: bool,
    lines: Vec<String>,
}

fn take_line(input: &mut VecDeque<&str>, width: isize) -> String {
    let mut line = String::new();
    while let Some(&text) = input.front() {
        let used = line.encode_utf16().count().cast_signed();
        if used > 4 && used + text.encode_utf16().count().cast_signed() > width {
            break;
        }
        input.pop_front();
        line.push_str(text);
        if text.ends_with("\\n") || text.ends_with("\\r") {
            break;
        }
    }
    line
}

fn reflow(start_column: usize, trailing: usize, components: &[String], first: bool) -> String {
    let mut input: VecDeque<&str> = components.iter().map(String::as_str).collect();
    let mut state = Reflowed {
        width: COLUMN_LIMIT.cast_signed() - start_column.cast_signed() - 2,
        continuing: first,
        lines: Vec::new(),
    };
    while !input.is_empty() {
        let total: usize = input.iter().map(|text| text.encode_utf16().count()).sum();
        if total.cast_signed() <= state.width {
            state.width -= trailing.cast_signed();
        }
        let line = take_line(&mut input, state.width);
        state.lines.push(line);
        if state.continuing {
            state.width -= 6;
            state.continuing = false;
        }
    }
    let indent = match first {
        true => start_column + 4,
        false => start_column.saturating_sub(2),
    };
    let separator = format!("\"\n{}+ \"", " ".repeat(indent));
    format!("\"{}\"", state.lines.join(&separator))
}

#[cfg(test)]
mod tests {
    use super::{Folded, folded, link, literal, operands};
    use crate::parser::compilation_unit::Item;
    use crate::parser::declarations::{Initializer, Member};
    use crate::parser::operators::Operation;

    #[test]
    fn when_literal_with_an_operand_then_returns_a_string_or_text_block_not_under_a_member_select()
    {
        let cases = [
            ("\"a\"", Some(("\"a\"", 0))),
            (
                "\"\"\"\n    a\n    \"\"\"",
                Some(("\"\"\"\n    a\n    \"\"\"", 0)),
            ),
            ("\"a\"::length", Some(("\"a\"", 1))),
            ("\"a\"[0]", Some(("\"a\"", 1))),
            ("\"a\".new B()", Some(("\"a\"", 1))),
            ("\"a\"[0].b", Some(("\"a\"", 2))),
            ("'a'", None),
            ("1", None),
            ("\"a\".length()", None),
            ("\"a\".b", None),
            ("\"a\".super()", None),
            ("a", None),
            ("-a", None),
        ];
        for (expression, expected) in cases {
            let source = format!("Object x = {expression};");
            let unit = crate::parser::parse(&source).expect("the source parses");
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{expression}");
            };
            let Member::Field(field) = member.as_ref() else {
                panic!("{expression}");
            };
            let Some((_, Initializer::Expression(assigned))) = &field.declarators.first.initializer
            else {
                panic!("{expression}");
            };
            let Operation::Operand(operand) = &assigned.target.condition else {
                panic!("{expression}");
            };

            let found = literal(operand)
                .map(|(lexeme, rest)| (&source[lexeme.token.start..lexeme.token.end], rest.len()));

            assert_eq!(found, expected, "{expression}");
        }
    }

    #[test]
    fn when_operands_with_an_operation_then_returns_the_leaves_of_its_sums_in_order() {
        let cases = [
            ("a + b + c", vec!["operand", "operand", "operand"]),
            ("a * b + c", vec!["binary", "operand"]),
            ("a + b * c", vec!["operand", "binary"]),
            ("a - b + c", vec!["binary", "operand"]),
            ("a - b", vec!["binary"]),
            ("a + (b + c)", vec!["operand", "operand"]),
            ("a", vec!["operand"]),
        ];
        for (expression, expected) in cases {
            let source = format!("Object x = {expression};");
            let unit = crate::parser::parse(&source).expect("the source parses");
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{expression}");
            };
            let Member::Field(field) = member.as_ref() else {
                panic!("{expression}");
            };
            let Some((_, Initializer::Expression(assigned))) = &field.declarators.first.initializer
            else {
                panic!("{expression}");
            };

            let leaves: Vec<&str> = operands(&assigned.target.condition, Vec::new())
                .into_iter()
                .map(|leaf| match leaf {
                    Operation::Operand(_) => "operand",
                    Operation::Binary(..) => "binary",
                    Operation::TypeTest(..) => "test",
                })
                .collect();

            assert_eq!(leaves, expected, "{expression}");
        }
    }

    #[test]
    fn when_link_with_a_leaf_then_returns_a_literal_without_selectors() {
        let cases = [
            ("\"a\"", Some("\"a\"")),
            ("\"a\"::length", None),
            ("a", None),
            ("a + \"b\"", None),
            ("a instanceof B", None),
        ];
        for (expression, expected) in cases {
            let source = format!("Object x = {expression};");
            let unit = crate::parser::parse(&source).expect("the source parses");
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{expression}");
            };
            let Member::Field(field) = member.as_ref() else {
                panic!("{expression}");
            };
            let Some((_, Initializer::Expression(assigned))) = &field.declarators.first.initializer
            else {
                panic!("{expression}");
            };

            let found = link(&assigned.target.condition)
                .map(|lexeme| &source[lexeme.token.start..lexeme.token.end]);

            assert_eq!(found, expected, "{expression}");
        }
    }

    #[test]
    fn when_folded_with_sums_of_literals_then_returns_the_tokens_with_the_literals_javac_folds_joined()
     {
        let cases = [
            (
                "\"a\" + \"b\" + c + \"d\" /* e */ + \"e\"",
                vec!["\"ab\"", "+", "c", "+", "\"de\""],
            ),
            ("\"a\" + b", vec!["\"a\"", "+", "b"]),
            ("\"a\"+\"b\"+c", vec!["\"ab\"", "+", "c"]),
            ("a == \"b\" + \"c\"", vec!["a", "==", "\"b\"", "+", "\"c\""]),
            (
                "f(\"a\" + \"b\") == c",
                vec!["f", "(", "\"ab\"", ")", "==", "c"],
            ),
            (
                "f(\"a\" + \"b\") instanceof C",
                vec!["f", "(", "\"ab\"", ")", "instanceof", "C"],
            ),
            (
                "a instanceof @A(\"b\" + \"c\") B",
                vec!["a", "instanceof", "@", "A", "(", "\"bc\"", ")", "B"],
            ),
            (
                "a instanceof B<T>[]::m + \"b\" + \"c\"",
                vec![
                    "a",
                    "instanceof",
                    "B",
                    "<",
                    "T",
                    ">",
                    "[",
                    "]",
                    "::",
                    "m",
                    "+",
                    "\"bc\"",
                ],
            ),
            (
                "a instanceof B<T>[]::m + \"b\" + \"c\" == d",
                vec![
                    "a",
                    "instanceof",
                    "B",
                    "<",
                    "T",
                    ">",
                    "[",
                    "]",
                    "::",
                    "m",
                    "+",
                    "\"b\"",
                    "+",
                    "\"c\"",
                    "==",
                    "d",
                ],
            ),
            (
                "a instanceof B<T>[]::m == d + \"b\" + \"c\"",
                vec![
                    "a",
                    "instanceof",
                    "B",
                    "<",
                    "T",
                    ">",
                    "[",
                    "]",
                    "::",
                    "m",
                    "==",
                    "d",
                    "+",
                    "\"b\"",
                    "+",
                    "\"c\"",
                ],
            ),
            (
                "a instanceof B<T>[]::m == f(\"b\" + \"c\")",
                vec![
                    "a",
                    "instanceof",
                    "B",
                    "<",
                    "T",
                    ">",
                    "[",
                    "]",
                    "::",
                    "m",
                    "==",
                    "f",
                    "(",
                    "\"bc\"",
                    ")",
                ],
            ),
            (
                "a instanceof B<T>[]::m + c instanceof @A(\"b\" + \"c\") D",
                vec![
                    "a",
                    "instanceof",
                    "B",
                    "<",
                    "T",
                    ">",
                    "[",
                    "]",
                    "::",
                    "m",
                    "+",
                    "c",
                    "instanceof",
                    "@",
                    "A",
                    "(",
                    "\"bc\"",
                    ")",
                    "D",
                ],
            ),
        ];
        for (expression, expected) in cases {
            let source = format!("Object x = {expression};");
            let unit = crate::parser::parse(&source).expect("the source parses");
            let expected: Vec<Folded> = ["Object", "x", "="]
                .into_iter()
                .chain(expected)
                .chain([";"])
                .map(|word| match word.strip_prefix('"') {
                    Some(text) => Folded::Text(text.trim_end_matches('"').encode_utf16().collect()),
                    None => Folded::Token(word),
                })
                .collect();

            let tokens = folded(&source, &unit);

            assert_eq!(tokens, expected, "{expression}");
        }
    }

    #[test]
    fn when_folded_with_literals_then_returns_their_values_with_each_surrogate_as_a_replacement_character()
     {
        let cases: [(&str, &[u16]); 14] = [
            (r#""a""#, &[0x61]),
            (r#""""#, &[]),
            (r#""\n\101""#, &[0x0a, 0x41]),
            (r#""\1" + "2""#, &[0x01, 0x32]),
            (r#""\12""#, &[0x0a]),
            (r#"\u0022a\uu0022 + "b""#, &[0x61, 0x62]),
            (r#""u0022a""#, &[0x75, 0x30, 0x30, 0x32, 0x32, 0x61]),
            (
                "\"\"\"\n  a\n   b\"\"\" + \"c\"",
                &[0x61, 0x0a, 0x20, 0x62, 0x63],
            ),
            ("\\u0022\"\"\n  a\"\"\"", &[0x61]),
            (r#""\uD83D" + "\uDE00""#, &[0xfffd, 0xfffd]),
            (r#""\uD83D\uDE00""#, &[0xfffd, 0xfffd]),
            ("\"\u{1f600}\"", &[0xfffd, 0xfffd]),
            ("\"\u{d7ff}\u{e000}\"", &[0xd7ff, 0xe000]),
            ("\"\u{10000}\u{10ffff}\"", &[0xfffd, 0xfffd, 0xfffd, 0xfffd]),
        ];
        for (expression, expected) in cases {
            let source = format!("Object x = {expression};");
            let unit = crate::parser::parse(&source).expect("the source parses");

            let tokens = folded(&source, &unit);

            assert_eq!(
                tokens,
                [
                    Folded::Token("Object"),
                    Folded::Token("x"),
                    Folded::Token("="),
                    Folded::Text(expected.to_vec()),
                    Folded::Token(";"),
                ],
                "{expression}"
            );
        }
    }

    #[test]
    fn when_apply_with_sorted_replacements_then_returns_the_text_with_each_range_replaced() {
        let cases: [(&str, Vec<super::Replacement>, &str); 3] = [
            ("abcdef", vec![], "abcdef"),
            (
                "abcdef",
                vec![((1, 3), "X".to_owned()), ((4, 4), "Y".to_owned())],
                "aXdYef",
            ),
            ("abc", vec![((0, 3), String::new())], ""),
        ];
        for (input, replacements, expected) in cases {
            let applied = super::apply(input, &replacements);

            assert_eq!(applied, expected, "{input:?} {replacements:?}");
        }
    }
}
