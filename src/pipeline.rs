use std::borrow::Cow;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashSet;

use crate::gjf;
use crate::lexer;
use crate::parser;
use crate::steps;

mod text;

pub use text::Text;

#[derive(Debug, PartialEq, Eq)]
pub struct LineColumn {
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Position {
    Offset(usize),
    Placed(Option<LineColumn>),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Rejection {
    pub position: Position,
    pub message: String,
}

pub type Step = Box<dyn Fn(&str) -> Result<String, Rejection>>;

#[derive(Debug, PartialEq, Eq)]
pub struct Located {
    pub line_column: Option<LineColumn>,
    pub message: String,
}

const TAB_INC: usize = 8;

impl Located {
    pub fn at(text: &str, rejection: Rejection) -> Located {
        match rejection.position {
            Position::Placed(line_column) => Located {
                line_column,
                message: rejection.message,
            },
            Position::Offset(offset) => {
                let before = &text[..offset.min(text.len())];
                let breaks = before.matches(['\n', '\r']).count() - before.matches("\r\n").count();
                let line_start = before.rfind(['\n', '\r']).map_or(0, |n| n + 1);
                let column = before[line_start..].chars().fold(0, |column, c| match c {
                    '\t' => column / TAB_INC * TAB_INC + TAB_INC,
                    _ => column + c.len_utf16(),
                });
                Located {
                    line_column: Some(LineColumn {
                        line: breaks + 1,
                        column: column + 1,
                    }),
                    message: rejection.message,
                }
            }
        }
    }
}

impl std::fmt::Display for Located {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.line_column {
            Some(LineColumn { line, column }) => write!(f, "{line}:{column}: {}", self.message),
            None => write!(f, "{}", self.message),
        }
    }
}

impl From<Located> for Rejection {
    fn from(located: Located) -> Self {
        Rejection {
            position: Position::Placed(located.line_column),
            message: located.message,
        }
    }
}

pub fn compose(steps: Vec<Step>) -> impl Fn(&str) -> Result<String, Located> {
    move |source| {
        steps.iter().try_fold(source.to_owned(), |text, step| {
            step(&text).map_err(|rejection| Located::at(&text, rejection))
        })
    }
}

const BLOCK: usize = 0x800;

pub struct View {
    block: Box<[char; BLOCK]>,
}

impl View {
    pub fn avoiding(text: &Text, avoided: &[char]) -> Result<View, Located> {
        let taken: HashSet<u32> = text
            .decoded(|_unpaired| None)
            .chars()
            .chain(avoided.iter().copied())
            .map(|c| u32::from(c) & !(BLOCK as u32 - 1))
            .collect();
        ('\u{E000}'..'\u{F800}')
            .step_by(BLOCK)
            .chain(('\u{F0000}'..'\u{FF800}').step_by(BLOCK))
            .chain(('\u{100000}'..'\u{10F800}').step_by(BLOCK))
            .find(|start| !taken.contains(&u32::from(*start)))
            .map(|start| {
                let mut block = Box::new([start; BLOCK]);
                for (slot, c) in block.iter_mut().zip(start..) {
                    *slot = c;
                }
                View { block }
            })
            .ok_or_else(|| Located {
                line_column: None,
                message: "no private-use block is free for the lone surrogates".to_owned(),
            })
    }

    pub fn string(&self) -> impl Fn(&Text) -> String + '_ {
        move |text| {
            text.decoded(|unpaired| Some(self.block[usize::from(unpaired) & (BLOCK - 1)]))
                .into_owned()
        }
    }

    fn surrogate(&self, c: char) -> Option<u16> {
        match u32::from(c).wrapping_sub(u32::from(self.block[0])) as usize {
            offset @ 0..BLOCK => Some(0xD800 | offset as u16),
            _ => None,
        }
    }

    pub fn back(&self) -> impl Fn(&str) -> Text + '_ {
        move |string| {
            Text::from(string.chars().fold(Vec::new(), |mut units, c| {
                match self.surrogate(c) {
                    Some(unit) => units.push(unit),
                    None => units.extend_from_slice(c.encode_utf16(&mut [0; 2])),
                }
                units
            }))
        }
    }
}

enum Lens {
    Identity,
    Placeholders(View),
}

impl Lens {
    fn of(text: &Text) -> Result<(Lens, Cow<'_, str>), Located> {
        match text {
            Text::Paired(paired) => Ok((Lens::Identity, Cow::Borrowed(paired))),
            Text::Unpaired(_) => {
                let view = View::avoiding(text, &[])?;
                let string = view.string()(text);
                Ok((Lens::Placeholders(view), Cow::Owned(string)))
            }
        }
    }

    fn back(&self, string: String) -> Text {
        match self {
            Lens::Identity => Text::Paired(string),
            Lens::Placeholders(view) => view.back()(&string),
        }
    }

    fn show(&self, text: &Text) -> Option<String> {
        match (self, text) {
            (Lens::Identity, Text::Paired(paired)) => Some(paired.clone()),
            (Lens::Identity, Text::Unpaired(_)) => None,
            (Lens::Placeholders(view), _) => match text
                .decoded(|_unpaired| None)
                .chars()
                .find_map(|c| view.surrogate(c))
            {
                Some(_claimed) => None,
                None => Some(view.string()(text)),
            },
        }
    }
}

pub trait TextStep {
    fn apply(&self, text: &Text) -> Result<Text, Located>;
}

impl<F> TextStep for F
where
    F: Fn(&str) -> Result<String, Rejection>,
{
    fn apply(&self, text: &Text) -> Result<Text, Located> {
        let (lens, string) = Lens::of(text)?;
        self(&string)
            .map(|formatted| lens.back(formatted))
            .map_err(|rejection| Located::at(&string, rejection))
    }
}

fn compose_text(steps: Vec<Box<dyn TextStep>>) -> impl Fn(&Text) -> Result<Text, Located> {
    move |source| {
        steps
            .iter()
            .try_fold(source.clone(), |text, step| step.apply(&text))
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Pass {
    text: Text,
    last_rejecting: Option<usize>,
}

fn passing_over(steps: &[Box<dyn TextStep>]) -> impl Fn(&Text) -> Pass + '_ {
    move |source| {
        let unchanged = Pass {
            text: source.clone(),
            last_rejecting: None,
        };
        steps
            .iter()
            .enumerate()
            .fold(unchanged, |pass, (index, step)| {
                match step.apply(&pass.text) {
                    Ok(text) => Pass { text, ..pass },
                    Err(_run_again_on_the_settled_text) => Pass {
                        last_rejecting: Some(index),
                        ..pass
                    },
                }
            })
    }
}

struct Fenced<F>(F);

impl<F> Fenced<F>
where
    F: Fn(&Text) -> Result<Text, Located>,
{
    fn run(&self, text: &Text, (lens, source): (Lens, Cow<'_, str>)) -> Result<Text, Located> {
        let claimed = RefCell::new(None);
        let preserved = steps::toggle::preserving(|part: &str| {
            let formatted = self.0(&lens.back(part.to_owned())).map_err(Rejection::from)?;
            match lens.show(&formatted) {
                Some(string) => Ok(string),
                None => {
                    claimed.replace(Some(
                        formatted
                            .decoded(|_unpaired| None)
                            .chars()
                            .collect::<Vec<char>>(),
                    ));
                    Ok(part.to_owned())
                }
            }
        })(&source)
        .map_err(|rejection| Located::at(&source, rejection));
        match claimed.into_inner() {
            Some(code_points) => {
                let view = View::avoiding(text, &code_points)?;
                let string = view.string()(text);
                self.run(text, (Lens::Placeholders(view), Cow::Owned(string)))
            }
            None => preserved.map(|string| lens.back(string)),
        }
    }
}

impl<F> TextStep for Fenced<F>
where
    F: Fn(&Text) -> Result<Text, Located>,
{
    fn apply(&self, text: &Text) -> Result<Text, Located> {
        self.run(text, Lens::of(text)?)
    }
}

const MAX_CYCLE: usize = 10;

fn settle<F>(format: &F, source: &Text, applied: Vec<Text>, last_rejecting: Option<usize>) -> Pass
where
    F: Fn(&Text) -> Pass,
{
    let last = &applied[applied.len() - 1];
    if (applied.len() == 1 && last == source) || applied.len() == MAX_CYCLE {
        return Pass {
            text: source.clone(),
            last_rejecting,
        };
    }
    let next = format(last);
    if next.text == *last {
        return next;
    }
    match applied.iter().position(|text| *text == next.text) {
        Some(start) => Pass {
            text: applied[start + 1..]
                .iter()
                .fold(applied[start].clone(), |least, text| {
                    let (units, least_units) = (text.units(), least.units());
                    match units
                        .len()
                        .cmp(&least_units.len())
                        .then_with(|| units.cmp(&least_units))
                    {
                        Ordering::Less => text.clone(),
                        Ordering::Equal | Ordering::Greater => least,
                    }
                }),
            last_rejecting: next.last_rejecting,
        },
        None => settle(
            format,
            source,
            applied.into_iter().chain([next.text]).collect(),
            next.last_rejecting,
        ),
    }
}

fn padded_cell<F>(format: F) -> impl Fn(&Text) -> Pass
where
    F: Fn(&Text) -> Pass,
{
    move |source| {
        let once = format(source);
        settle(&format, source, vec![once.text], once.last_rejecting)
    }
}

pub type Pipeline = Box<dyn Fn(&str) -> Result<String, Located>>;

fn converging(steps: Vec<Box<dyn TextStep>>) -> impl Fn(&str) -> Result<String, Located> {
    move |source| {
        let settled = padded_cell(passing_over(&steps))(&Text::from(source));
        let written = settled.text.to_string();
        match settled.last_rejecting {
            None => Ok(written),
            Some(last) => {
                let line_endings = steps::line_endings::apply;
                let unix = line_endings.apply(&Text::from(written.as_str()))?;
                steps
                    .iter()
                    .take(last + 1)
                    .find_map(|step| step.apply(&unix).err())
                    .map_or(Ok(written), Err)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Profile {
    Whitespace,
    ImportOrder,
    ImportOrderNewline,
    UnusedImports,
    Toggle,
    LexerRoundtrip,
    CstRoundtrip,
    Gjf,
    GjfReflow,
    GjfTrim,
}

impl std::str::FromStr for Profile {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "whitespace" => Ok(Profile::Whitespace),
            "import-order" => Ok(Profile::ImportOrder),
            "import-order-newline" => Ok(Profile::ImportOrderNewline),
            "unused-imports" => Ok(Profile::UnusedImports),
            "toggle" => Ok(Profile::Toggle),
            "lexer-roundtrip" => Ok(Profile::LexerRoundtrip),
            "cst-roundtrip" => Ok(Profile::CstRoundtrip),
            "gjf" => Ok(Profile::Gjf),
            "gjf-reflow" => Ok(Profile::GjfReflow),
            "gjf-trim" => Ok(Profile::GjfTrim),
            other => Err(format!("unknown profile: {other}")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpotlessStep {
    TrimTrailingWhitespace,
    EndWithNewline,
    ImportOrder,
    RemoveUnusedImports,
    GoogleJavaFormat { reflow_long_strings: bool },
}

impl SpotlessStep {
    fn step(self) -> Box<dyn TextStep> {
        match self {
            SpotlessStep::TrimTrailingWhitespace => {
                Box::new(steps::trim_trailing_whitespace::apply)
            }
            SpotlessStep::EndWithNewline => Box::new(steps::end_with_newline::apply),
            SpotlessStep::ImportOrder => Box::new(steps::import_order::apply),
            SpotlessStep::RemoveUnusedImports => Box::new(steps::unused_imports::apply),
            SpotlessStep::GoogleJavaFormat {
                reflow_long_strings,
            } => Box::new(gjf::step(gjf::Options {
                reflow_long_strings,
            })),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fence {
    Unfenced,
    ToggleOffOn,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spotless {
    pub fence: Fence,
    pub steps: Vec<SpotlessStep>,
}

impl Spotless {
    pub fn pipeline(self) -> Pipeline {
        let selected = self.steps.into_iter().map(SpotlessStep::step);
        let line_endings: Box<dyn TextStep> = Box::new(steps::line_endings::apply);
        Box::new(converging(match self.fence {
            Fence::Unfenced => std::iter::once(line_endings).chain(selected).collect(),
            Fence::ToggleOffOn => vec![
                line_endings,
                Box::new(Fenced(compose_text(selected.collect()))),
            ],
        }))
    }
}

impl Profile {
    pub fn pipeline(self) -> Pipeline {
        match self {
            Profile::Whitespace => Spotless {
                fence: Fence::Unfenced,
                steps: vec![
                    SpotlessStep::TrimTrailingWhitespace,
                    SpotlessStep::EndWithNewline,
                ],
            }
            .pipeline(),
            Profile::ImportOrder => Spotless {
                fence: Fence::Unfenced,
                steps: vec![SpotlessStep::ImportOrder],
            }
            .pipeline(),
            Profile::ImportOrderNewline => Spotless {
                fence: Fence::Unfenced,
                steps: vec![SpotlessStep::ImportOrder, SpotlessStep::EndWithNewline],
            }
            .pipeline(),
            Profile::UnusedImports => Spotless {
                fence: Fence::Unfenced,
                steps: vec![SpotlessStep::RemoveUnusedImports],
            }
            .pipeline(),
            Profile::Toggle => Spotless {
                fence: Fence::ToggleOffOn,
                steps: vec![SpotlessStep::TrimTrailingWhitespace],
            }
            .pipeline(),
            Profile::LexerRoundtrip => Box::new(compose(vec![Box::new(
                |source: &str| -> Result<String, Rejection> {
                    lexer::scan(source)
                        .map(|lexed| {
                            lexed
                                .tokens
                                .iter()
                                .map(|t| &source[t.start..t.end])
                                .collect()
                        })
                        .map_err(|e| Rejection {
                            position: Position::Offset(e.offset),
                            message: e.kind.to_string(),
                        })
                },
            )])),
            Profile::CstRoundtrip => Box::new(compose(vec![Box::new(
                |source: &str| -> Result<String, Rejection> {
                    parser::parse(source)
                        .map(|unit| {
                            parser::syntax::Node::from(&unit)
                                .tokens()
                                .iter()
                                .map(|t| &source[t.start..t.end])
                                .collect()
                        })
                        .map_err(Rejection::from)
                },
            )])),
            Profile::Gjf => Spotless {
                fence: Fence::Unfenced,
                steps: vec![SpotlessStep::GoogleJavaFormat {
                    reflow_long_strings: false,
                }],
            }
            .pipeline(),
            Profile::GjfReflow => Spotless {
                fence: Fence::Unfenced,
                steps: vec![SpotlessStep::GoogleJavaFormat {
                    reflow_long_strings: true,
                }],
            }
            .pipeline(),
            Profile::GjfTrim => Spotless {
                fence: Fence::Unfenced,
                steps: vec![
                    SpotlessStep::GoogleJavaFormat {
                        reflow_long_strings: false,
                    },
                    SpotlessStep::TrimTrailingWhitespace,
                ],
            }
            .pipeline(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_located_at_with_an_offset_then_returns_its_line_and_column_clamped_to_the_text() {
        let cases = [
            ("ab\ncd", 0, (1, 1)),
            ("ab\ncd", 4, (2, 2)),
            ("ab\ncd", 5, (2, 3)),
            ("ab\ncd", 9, (2, 3)),
            ("\tab", 0, (1, 1)),
            ("\tab", 1, (1, 9)),
            ("\tab", 3, (1, 11)),
            ("a\tb", 2, (1, 9)),
            ("abcdefg\ti", 8, (1, 9)),
            ("abcdefgh\tj", 9, (1, 17)),
            ("\t\tb", 2, (1, 17)),
            ("\ta\tb", 3, (1, 17)),
            ("\t\na", 3, (2, 2)),
            ("\u{3042}b", 3, (1, 2)),
            ("\u{1f600}b", 4, (1, 3)),
            ("\u{1f600}\tb", 5, (1, 9)),
            ("abcdef\u{1f600}\tb", 11, (1, 17)),
            ("a\rb", 1, (1, 2)),
            ("a\rb", 2, (2, 1)),
            ("a\rb", 3, (2, 2)),
            ("a\r\nb", 2, (2, 1)),
            ("a\r\nb", 3, (2, 1)),
            ("a\r\nb", 4, (2, 2)),
            ("a\r\rb", 3, (3, 1)),
            ("a\n\rb", 3, (3, 1)),
            ("a\n\nb", 3, (3, 1)),
            ("a\u{c}b", 2, (1, 3)),
            ("a\u{b}\u{85}\u{2028}b", 7, (1, 5)),
        ];
        for (text, offset, expected) in cases {
            let message = format!("{text:?} {offset}");

            let located = Located::at(
                text,
                Rejection {
                    position: Position::Offset(offset),
                    message: message.clone(),
                },
            );

            assert_eq!(
                located,
                Located {
                    line_column: Some(LineColumn {
                        line: expected.0,
                        column: expected.1,
                    }),
                    message,
                },
            );
        }
    }

    #[test]
    fn when_format_with_a_rejection_after_a_tab_a_surrogate_pair_or_a_lone_cr_then_returns_its_line_and_column()
     {
        let cases = [
            (
                Profile::Gjf,
                "class A {\n\tint 1;\n}",
                (2, 12, "<identifier> expected"),
            ),
            (
                Profile::Gjf,
                "class A {\n  \tint 1;\n}",
                (2, 12, "<identifier> expected"),
            ),
            (
                Profile::Gjf,
                "class A {\n       \tint 1;\n}",
                (2, 12, "<identifier> expected"),
            ),
            (
                Profile::Gjf,
                "class A {\n        \tint 1;\n}",
                (2, 20, "<identifier> expected"),
            ),
            (
                Profile::Gjf,
                "class A {\n\tvoid f() {\n\t\ta;\n\t}\n}",
                (3, 17, "not a statement"),
            ),
            (
                Profile::Gjf,
                "class A {\n\tvoid f() {\n\t\tint\tx y;\n\t}\n}",
                (3, 26, "';' expected"),
            ),
            (
                Profile::Gjf,
                "class A {\n\tvoid f() {\n\t\t(a) @A() .g();\n\t}\n}",
                (3, 18, "expected token: '@'; generated . instead"),
            ),
            (
                Profile::Gjf,
                "class A {\n\tString s = \"a;\n}",
                (2, 20, "unclosed string literal"),
            ),
            (
                Profile::Gjf,
                "class A {\n\t/* a",
                (2, 9, "unclosed comment"),
            ),
            (
                Profile::Gjf,
                "class A {\n  String s = \"\u{1f600}\" 1;\n}",
                (2, 18, "';' expected"),
            ),
            (
                Profile::Gjf,
                "class A {\n    /* \u{1f600} \t */ int 1;\n}",
                (2, 24, "<identifier> expected"),
            ),
            (
                Profile::Gjf,
                "class A {\n  void f() {\n    /* \u{1f600} */ (a) @A() .g();\n  }\n}",
                (3, 15, "expected token: '@'; generated . instead"),
            ),
            (
                Profile::CstRoundtrip,
                "class A {\r\tint 1;\r}",
                (2, 12, "<identifier> expected"),
            ),
            (
                Profile::CstRoundtrip,
                "class A {\n  /* a\rb */ int 1;\n}",
                (3, 9, "<identifier> expected"),
            ),
        ];
        for (profile, source, (line, column, message)) in cases {
            let formatted = profile.pipeline()(source);

            assert_eq!(
                formatted,
                Err(Located {
                    line_column: Some(LineColumn { line, column }),
                    message: message.to_owned(),
                }),
                "{source:?}",
            );
        }
    }

    #[test]
    fn when_to_string_with_any_located_rejection_then_returns_its_line_column_and_message() {
        let seeds = std::iter::successors(Some(0x9e37_79b9_7f4a_7c15u64), |s| {
            Some(
                s.wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407),
            )
        });
        let cases = seeds.take(64).map(|seed| {
            let line = (seed >> 48) as usize + 1;
            let column = (seed >> 32 & 0xffff) as usize + 1;
            let message: String = (0..seed % 24)
                .filter_map(|i| char::from_u32((seed >> (i % 40) & 0x7ff) as u32 + 0x20))
                .collect();
            (line, column, message)
        });
        for (line, column, message) in cases {
            let located = Located {
                line_column: Some(LineColumn { line, column }),
                message: message.clone(),
            };

            let displayed = located.to_string();

            assert_eq!(displayed, format!("{line}:{column}: {message}"));
        }
    }

    #[test]
    fn when_to_string_with_any_line_less_located_rejection_then_returns_its_message_alone() {
        let seeds = std::iter::successors(Some(0x9e37_79b9_7f4a_7c15u64), |s| {
            Some(
                s.wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407),
            )
        });
        let messages = seeds.take(64).map(|seed| {
            (0..seed % 24)
                .filter_map(|i| char::from_u32((seed >> (i % 40) & 0x7ff) as u32 + 0x20))
                .collect::<String>()
        });
        for message in messages {
            let located = Located {
                line_column: None,
                message: message.clone(),
            };

            let displayed = located.to_string();

            assert_eq!(displayed, message);
        }
    }

    #[test]
    fn when_located_at_with_any_placed_rejection_then_returns_its_place_and_message() {
        let seeds = std::iter::successors(Some(0x9e37_79b9_7f4a_7c15u64), |s| {
            Some(
                s.wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407),
            )
        });
        let cases = seeds.take(64).map(|seed| {
            let text: String = (0..seed % 32)
                .filter_map(|i| char::from_u32((seed >> (i % 40) & 0x7f) as u32 % 0x60 + 0x0a))
                .collect();
            let place = (seed % 3 != 0).then_some((
                (seed >> 48) as usize + 1,
                (seed >> 32 & 0xffff) as usize + 1,
            ));
            let message = format!("{seed:x}");
            (text, place, message)
        });
        for (text, place, message) in cases {
            let rejection = Rejection {
                position: Position::Placed(place.map(|(line, column)| LineColumn { line, column })),
                message: message.clone(),
            };

            let located = Located::at(&text, rejection);

            assert_eq!(
                located,
                Located {
                    line_column: place.map(|(line, column)| LineColumn { line, column }),
                    message,
                },
                "{text:?}",
            );
        }
    }

    #[test]
    fn when_compose_with_a_step_rejecting_at_a_placed_position_then_returns_the_place_unchanged() {
        let cases = [Some((7, 3)), None];
        for place in cases {
            let steps: Vec<Step> = vec![
                Box::new(|text: &str| Ok(format!("{text}\n\n"))),
                Box::new(move |_: &str| {
                    Err(Rejection {
                        position: Position::Placed(
                            place.map(|(line, column)| LineColumn { line, column }),
                        ),
                        message: "bad".to_owned(),
                    })
                }),
            ];

            let composed = compose(steps)("a");

            assert_eq!(
                composed,
                Err(Located {
                    line_column: place.map(|(line, column)| LineColumn { line, column }),
                    message: "bad".to_owned(),
                }),
                "{place:?}",
            );
        }
    }

    #[test]
    fn when_rejection_from_with_any_located_rejection_then_returns_its_placed_position_with_its_message()
     {
        let seeds = std::iter::successors(Some(0x9e37_79b9_7f4a_7c15u64), |s| {
            Some(
                s.wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407),
            )
        });
        let cases = seeds.take(64).map(|seed| {
            let line_column = (seed % 3 != 0).then(|| LineColumn {
                line: (seed >> 48) as usize + 1,
                column: (seed >> 32 & 0xffff) as usize + 1,
            });
            let message: String = (0..seed % 24)
                .filter_map(|i| char::from_u32((seed >> (i % 40) & 0x7ff) as u32 + 0x20))
                .collect();
            (line_column, message)
        });
        for (line_column, message) in cases {
            let expected = Rejection {
                position: Position::Placed(line_column.as_ref().map(|at| LineColumn {
                    line: at.line,
                    column: at.column,
                })),
                message: message.clone(),
            };
            let located = Located {
                line_column,
                message,
            };

            let rejection = Rejection::from(located);

            assert_eq!(rejection, expected);
        }
    }

    #[test]
    fn when_format_with_whitespace_then_returns_unix_text_trimmed_with_one_final_newline() {
        let cases = [
            ("class A {  \r\n}\r\n\r\n", "class A {\n}\n"),
            ("", "\n"),
            ("a\t\n \n", "a\n"),
            ("a\r\nb\rc", "a\nbc\n"),
            ("a\rb\r", "a\nb\n"),
        ];
        for (source, expected) in cases {
            let formatted = Profile::Whitespace.pipeline()(source);

            assert_eq!(formatted, Ok(expected.to_owned()), "{source:?}");
        }
    }

    #[test]
    fn when_format_with_lexer_roundtrip_then_returns_the_source_or_the_lexical_error() {
        let cases = [
            (
                "class A {\r\n  int x = 0x1F; // c\r\n}",
                Ok("class A {\r\n  int x = 0x1F; // c\r\n}".to_owned()),
            ),
            (
                "class A { /* open",
                Err(Located {
                    line_column: Some(LineColumn {
                        line: 1,
                        column: 11,
                    }),
                    message: "unclosed comment".to_owned(),
                }),
            ),
        ];
        for (source, expected) in cases {
            let formatted = Profile::LexerRoundtrip.pipeline()(source);

            assert_eq!(formatted, expected, "{source:?}");
        }
    }

    #[test]
    fn when_format_with_cst_roundtrip_then_returns_the_source_or_the_syntax_error() {
        let cases = [
            (
                "class A {\r\n  int x; // c\r\n}",
                Ok("class A {\r\n  int x; // c\r\n}".to_owned()),
            ),
            ("@A", Ok("@A".to_owned())),
            ("@A\n", Ok("@A\n".to_owned())),
            ("@A(b = 1)", Ok("@A(b = 1)".to_owned())),
            ("@A @B", Ok("@A @B".to_owned())),
            ("@A public", Ok("@A public".to_owned())),
            ("@sealed", Ok("@sealed".to_owned())),
            ("@X(new B() { })", Ok("@X(new B() { })".to_owned())),
            (
                "@X(new B() { void f() { } })",
                Ok("@X(new B() { void f() { } })".to_owned()),
            ),
            (
                "@X(new B() { int x; })",
                Ok("@X(new B() { int x; })".to_owned()),
            ),
            (
                "@X(new B() { void f() { int x; } })",
                Ok("@X(new B() { void f() { int x; } })".to_owned()),
            ),
            (
                "// c\r\n@A /* d */\n",
                Ok("// c\r\n@A /* d */\n".to_owned()),
            ),
            (
                "class A { default { } }",
                Ok("class A { default { } }".to_owned()),
            ),
            (
                "class A { default static { } }",
                Ok("class A { default static { } }".to_owned()),
            ),
            (
                "class A { static /* a */ default { } }",
                Ok("class A { static /* a */ default { } }".to_owned()),
            ),
            (
                "class A { sealed non-sealed static default { } { } }",
                Ok("class A { sealed non-sealed static default { } { } }".to_owned()),
            ),
            ("class A { int x = 1 }", Err(Some((1, 20)))),
        ];
        for (source, expected) in cases {
            let formatted = Profile::CstRoundtrip.pipeline()(source)
                .map_err(|r| r.line_column.map(|at| (at.line, at.column)));

            assert_eq!(formatted, expected, "{source:?}");
        }
    }

    #[test]
    fn when_format_with_gjf_then_returns_formatted_or_kept_text_or_the_rejection() {
        let cases = [
            ("class A {}\r\n", Ok("class A {}\n".to_owned())),
            (
                "class A{int x;}\n",
                Ok("class A {\n  int x;\n}\n".to_owned()),
            ),
            (
                "import a.B;\r\nclass A{B b;}\r\n",
                Ok("import a.B;\n\nclass A {\n  B b;\n}\n".to_owned()),
            ),
            ("class A { int \\u0061b; }\n", Err(Some((1, 11)))),
            (
                "class A {\n  @Deprecated\n  void\n      \\u006d() {}\n}\n",
                Err(Some((3, 3))),
            ),
            (
                "class A {\n  int x;\n  st\\u0061tic {}\n}\n",
                Err(Some((3, 3))),
            ),
            (
                "class A {\n  @Deprecated\n  @Ov\\u0065rride\n  void m() {}\n}\n",
                Err(Some((3, 4))),
            ),
            (
                "import a.B;\nimport \\u0063.D;\n\nclass A {\n  B b;\n  D d;\n}\n",
                Err(Some((2, 1))),
            ),
            (
                "class A {\n  @S(x = 1,\n      \\u0079 = 2)\n  int a;\n}\n",
                Err(Some((3, 7))),
            ),
            ("class A<T,\n    \\u0055> {}\n", Err(Some((2, 5)))),
            (
                "class A {\n  void m(int a,\n      fin\\u0061l int b) {}\n}\n",
                Err(Some((3, 18))),
            ),
            ("class A {}\r", Ok("class A {}\n".to_owned())),
            ("class A {", Err(Some((1, 10)))),
            ("class A {\r\nvoid é;\r\n}\r\n", Err(Some((2, 7)))),
            ("class A {\r\n\r\n\r\n  int x = 1 }", Err(Some((4, 12)))),
        ];
        for (source, expected) in cases {
            let formatted = Profile::Gjf.pipeline()(source)
                .map_err(|r| r.line_column.map(|at| (at.line, at.column)));

            assert_eq!(formatted, expected, "{source:?}");
        }
    }

    #[test]
    fn when_format_with_a_step_profile_then_returns_the_step_output_or_the_rejection() {
        let cases = [
            (
                Profile::ImportOrder,
                "import b.B;\r\nimport a.A;\r\nclass A {}\r\n",
                Ok("import a.A;\nimport b.B;\nclass A {}\n".to_owned()),
            ),
            (Profile::ImportOrder, "  ", Err(None)),
            (Profile::ImportOrderNewline, "  ", Ok("\n".to_owned())),
            (
                Profile::ImportOrderNewline,
                "import b.B;\nimport a.A;",
                Ok("import a.A;\nimport b.B;\n".to_owned()),
            ),
            (
                Profile::GjfTrim,
                include_str!("../tests/fixtures/gjf-trim/line-continuation-before-trailing-spaces/input.java"),
                Ok(include_str!("../tests/fixtures/gjf-trim/line-continuation-before-trailing-spaces/expected.java").to_owned()),
            ),
            (Profile::GjfTrim, "class A {  \n", Err(Some((1, 10)))),
            (
                Profile::UnusedImports,
                "import a.B;\r\nclass A {}\r\n",
                Ok("class A {}\n".to_owned()),
            ),
            (
                Profile::UnusedImports,
                "import a.B;\nclass A {",
                Err(Some((2, 10))),
            ),
            (
                Profile::Toggle,
                "a  \n// spotless:off\nb  \n// spotless:on\n",
                Ok("a\n// spotless:off\nb  \n// spotless:on\n".to_owned()),
            ),
            (
                Profile::GjfReflow,
                include_str!("../tests/fixtures/gjf-reflow/reflow-argument/input.java"),
                Ok(
                    include_str!("../tests/fixtures/gjf-reflow/reflow-argument/expected.java")
                        .to_owned(),
                ),
            ),
            (Profile::GjfReflow, "class A {", Err(Some((1, 10)))),
            (
                Profile::Gjf,
                include_str!("../tests/fixtures/gjf/expr-tabular-array-creation-rows/input.java"),
                Ok(include_str!(
                    "../tests/fixtures/gjf/expr-tabular-array-creation-rows/expected.java"
                )
                .to_owned()),
            ),
            (
                Profile::Gjf,
                include_str!(
                    "../tests/fixtures/gjf/javadoc-markdown-fence-info-backslash-lone-surrogate/input.java"
                ),
                Ok(include_str!(
                    "../tests/fixtures/gjf/javadoc-markdown-fence-info-backslash-lone-surrogate/expected.java"
                )
                .to_owned()),
            ),
        ];
        for (profile, source, expected) in cases {
            let formatted = profile.pipeline()(source)
                .map_err(|r| r.line_column.map(|at| (at.line, at.column)));

            assert_eq!(formatted, expected, "{source:?}");
        }
    }

    #[test]
    fn when_spotless_with_one_step_then_returns_the_oracle_output_of_that_step() {
        let cases = [
            (
                SpotlessStep::TrimTrailingWhitespace,
                "a  \r\n// spotless:off\r\nb  \r\n// spotless:on\r\nc  ",
                "a\n// spotless:off\nb\n// spotless:on\nc",
            ),
            (SpotlessStep::EndWithNewline, "a", "a\n"),
            (
                SpotlessStep::ImportOrder,
                "import b.B;\r\nimport a.A;\r\nclass A {}\r\n",
                "import a.A;\nimport b.B;\nclass A {}\n",
            ),
            (
                SpotlessStep::RemoveUnusedImports,
                "import a.B;\r\nclass A {}\r\n",
                "class A {}\n",
            ),
            (
                SpotlessStep::GoogleJavaFormat {
                    reflow_long_strings: false,
                },
                "class A{int x;}\r\n",
                "class A {\n  int x;\n}\n",
            ),
            (
                SpotlessStep::GoogleJavaFormat {
                    reflow_long_strings: false,
                },
                include_str!("../tests/fixtures/gjf-reflow/reflow-argument/input.java"),
                "class A {\n  void f() {\n    log(\n        \"This message is long enough that it does not fit on one line together with the call around it.\");\n  }\n}\n",
            ),
            (
                SpotlessStep::GoogleJavaFormat {
                    reflow_long_strings: true,
                },
                include_str!("../tests/fixtures/gjf-reflow/reflow-argument/input.java"),
                include_str!("../tests/fixtures/gjf-reflow/reflow-argument/expected.java"),
            ),
        ];
        for (step, source, expected) in cases {
            let spotless = Spotless {
                fence: Fence::Unfenced,
                steps: vec![step],
            };

            let formatted = spotless.pipeline()(source);

            assert_eq!(formatted, Ok(expected.to_owned()), "{source:?}");
        }
    }

    #[test]
    fn when_spotless_with_toggle_off_on_then_returns_fenced_text_kept_from_every_step() {
        let source = "a  \r\n// spotless:off\r\nb  \r\n// spotless:on\r\nc  ";
        let cases = [
            (
                vec![SpotlessStep::TrimTrailingWhitespace],
                "a\n// spotless:off\nb  \n// spotless:on\nc",
            ),
            (
                vec![
                    SpotlessStep::EndWithNewline,
                    SpotlessStep::TrimTrailingWhitespace,
                ],
                "a\n// spotless:off\nb  \n// spotless:on\nc\n",
            ),
        ];
        for (steps, expected) in cases {
            let spotless = Spotless {
                fence: Fence::ToggleOffOn,
                steps,
            };

            let formatted = spotless.pipeline()(source);

            assert_eq!(formatted, Ok(expected.to_owned()));
        }
    }

    #[test]
    fn when_spotless_with_steps_in_an_order_then_returns_their_output_applied_in_that_order() {
        let cases = [
            (
                vec![SpotlessStep::EndWithNewline, SpotlessStep::ImportOrder],
                "",
            ),
            (
                vec![SpotlessStep::ImportOrder, SpotlessStep::EndWithNewline],
                "\n",
            ),
        ];
        for (steps, expected) in cases {
            let spotless = Spotless {
                fence: Fence::Unfenced,
                steps,
            };

            let formatted = spotless.pipeline()("\n");

            assert_eq!(formatted, Ok(expected.to_owned()));
        }
    }

    #[test]
    fn when_spotless_with_a_rejecting_step_then_returns_the_settled_text_or_its_first_rejection() {
        let cases = [
            (
                Fence::Unfenced,
                vec![SpotlessStep::ImportOrder, SpotlessStep::EndWithNewline],
                "  ",
                Ok("\n"),
            ),
            (
                Fence::Unfenced,
                vec![SpotlessStep::EndWithNewline, SpotlessStep::ImportOrder],
                "  ",
                Ok(""),
            ),
            (
                Fence::ToggleOffOn,
                vec![SpotlessStep::ImportOrder, SpotlessStep::EndWithNewline],
                "  ",
                Err((None, "String index out of range: -1 (...)")),
            ),
            (
                Fence::Unfenced,
                vec![
                    SpotlessStep::GoogleJavaFormat {
                        reflow_long_strings: false,
                    },
                    SpotlessStep::TrimTrailingWhitespace,
                ],
                "class A {  \n",
                Err((
                    Some(LineColumn {
                        line: 1,
                        column: 10,
                    }),
                    "reached end of file while parsing",
                )),
            ),
            (
                Fence::Unfenced,
                vec![
                    SpotlessStep::ImportOrder,
                    SpotlessStep::RemoveUnusedImports,
                    SpotlessStep::GoogleJavaFormat {
                        reflow_long_strings: false,
                    },
                ],
                "import b.B;\n\n\nimport a.A;\nclass A {",
                Err((
                    Some(LineColumn {
                        line: 3,
                        column: 10,
                    }),
                    "reached end of file while parsing",
                )),
            ),
        ];
        for (fence, steps, source, expected) in cases {
            let message = format!("{fence:?} {steps:?}");

            let formatted = Spotless { fence, steps }.pipeline()(source);

            assert_eq!(
                formatted,
                expected
                    .map(str::to_owned)
                    .map_err(|(line_column, message)| Located {
                        line_column,
                        message: message.to_owned(),
                    }),
                "{message}",
            );
        }
    }

    #[test]
    fn when_format_with_a_blank_file_in_import_order_then_returns_what_the_oracle_does() {
        let refused = Err("String index out of range: -1 (...)");
        let cases = [
            (" ", refused),
            ("  ", refused),
            ("\t", refused),
            (" \n ", refused),
            ("\n\n\t", refused),
            ("\u{3000}", refused),
            ("\u{1c}", refused),
            (" \u{2028}", refused),
            ("\r ", refused),
            (" \u{85}", refused),
            (" \n", Ok("")),
            ("\u{85}", Ok("")),
            ("\r", Ok("")),
            (" \r", Ok("")),
        ];
        for (source, expected) in cases {
            let sorted = Profile::ImportOrder.pipeline()(source);
            let ended = Profile::ImportOrderNewline.pipeline()(source);

            assert_eq!(
                sorted,
                expected.map(str::to_owned).map_err(|message| Located {
                    line_column: None,
                    message: message.to_owned(),
                }),
                "{source:?}",
            );
            assert_eq!(ended, Ok("\n".to_owned()), "{source:?}");
        }
    }

    #[test]
    fn when_format_with_the_end_character_in_front_of_a_token_then_returns_what_the_oracle_does() {
        let ended = "reached end of file while parsing";
        let missed = "did not generate token \"\u{1a}\"";
        let gjf = [
            ("class A { }\n\u{1a}", Ok("class A {}\n\u{1a}\n")),
            ("class A { }\n\u{1a}\n", Ok("class A {}\n\u{1a}\n")),
            ("class A { }\r\n\u{1a}\r\n", Ok("class A {}\n\u{1a}\n")),
            ("class A { } \u{1a} class B { }", Ok("class A {}\n")),
            ("class A { } \u{1a} #", Ok("class A {}\n")),
            ("class A { } \u{1a}", Ok("class A {}\n")),
            ("class A { } \\u001a", Ok("class A {}\n")),
            ("class A { } \u{1a} \\u12", Ok("class A {}\n")),
            (
                "class A { }\n\n  \u{1a} x  \n\n y\n",
                Ok("class A {}\n  \u{1a} x\n y\n"),
            ),
            (
                "class A { } \u{1a}\nclass B { }\n",
                Ok("class A {}\n\nclass B {}\n"),
            ),
            ("class A { \u{1a} }", Err((1, 10, ended))),
            ("class A { int x = 1\u{1a}; }", Err((1, 20, ended))),
            ("class A { }\u{1a}", Err((1, 13, missed))),
            ("class A { }\u{1a} class B { }", Err((1, 25, missed))),
            ("class A { } /* c */\u{1a}", Err((1, 21, missed))),
            ("\u{1a}class A { }", Err((1, 13, missed))),
            (" \u{1a}", Ok(" \u{1a} \u{1a}\n")),
            ("\n\u{1a}", Ok("\n\u{1a}\n")),
        ];
        let unused_imports = [
            ("class A { }\n\u{1a}\n", Ok("class A { }\n\u{1a}\n")),
            (
                "class A { } \u{1a} class B { }",
                Ok("class A { } \u{1a} class B { }"),
            ),
            ("class A { } \u{1a} #", Ok("class A { } \u{1a} #")),
            (
                "class A { }\u{1a} class B { }",
                Ok("class A { }\u{1a} class B { }"),
            ),
            ("\u{1a}class A { }", Ok("\u{1a}class A { }")),
            (
                "import a.B;\nclass A { }\n\u{1a} B b;",
                Ok("class A { }\n\u{1a} B b;"),
            ),
            ("class A { \u{1a} }", Err((1, 10, ended))),
            ("class A { int x = 1\u{1a}; }", Err((1, 20, ended))),
        ];
        let cases = gjf
            .map(|case| (Profile::Gjf, case))
            .into_iter()
            .chain(unused_imports.map(|case| (Profile::UnusedImports, case)));
        for (profile, (source, expected)) in cases {
            let message = format!("{profile:?} {source:?}");

            let formatted = profile.pipeline()(source);

            assert_eq!(
                formatted,
                expected
                    .map(str::to_owned)
                    .map_err(|(line, column, message)| Located {
                        line_column: Some(LineColumn { line, column }),
                        message: message.to_owned(),
                    }),
                "{message}",
            );
        }
    }

    #[test]
    fn when_from_str_with_a_name_then_returns_its_profile_or_an_error() {
        let cases = [
            ("whitespace", Ok(Profile::Whitespace)),
            ("lexer-roundtrip", Ok(Profile::LexerRoundtrip)),
            ("cst-roundtrip", Ok(Profile::CstRoundtrip)),
            ("gjf", Ok(Profile::Gjf)),
            ("gjf-reflow", Ok(Profile::GjfReflow)),
            ("import-order", Ok(Profile::ImportOrder)),
            ("import-order-newline", Ok(Profile::ImportOrderNewline)),
            ("gjf-trim", Ok(Profile::GjfTrim)),
            ("unused-imports", Ok(Profile::UnusedImports)),
            ("toggle", Ok(Profile::Toggle)),
            ("palantir", Err("unknown profile: palantir".to_owned())),
        ];
        for (name, expected) in cases {
            let profile = name.parse::<Profile>();

            assert_eq!(profile, expected, "{name}");
        }
    }

    #[test]
    fn when_padded_cell_with_each_kind_of_sequence_then_returns_its_canonical_form_and_last_rejecting_step()
     {
        let sequences: [(&str, &[&str], &str, usize); 5] = [
            ("a", &["a"], "a", 0),
            ("a", &["b", "b"], "b", 1),
            ("a", &["b", "c", "d", "d"], "d", 3),
            ("a", &["bbb", "cc", "dddd", "cc"], "cc", 3),
            (
                "a",
                &["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11"],
                "a",
                9,
            ),
        ];
        for (source, outputs, expected, last_run) in sequences {
            let calls = std::cell::Cell::new(0);
            let format = |_: &Text| {
                let run = calls.get();
                calls.set(run + 1);
                Pass {
                    text: Text::from(outputs[run.min(outputs.len() - 1)]),
                    last_rejecting: Some(run),
                }
            };

            let canonical = padded_cell(format)(&Text::from(source));

            assert_eq!(
                canonical,
                Pass {
                    text: Text::from(expected),
                    last_rejecting: Some(last_run),
                },
                "{outputs:?}",
            );
        }
    }

    #[test]
    fn when_passing_over_with_rejecting_steps_then_returns_the_text_of_the_others_and_the_last_one()
    {
        type Replacement = (&'static str, Option<&'static str>);
        let cases: [(&[Replacement], &str, Option<usize>); 5] = [
            (&[], "ab", None),
            (&[("a", Some("c")), ("b", Some("d"))], "cd", None),
            (&[("a", None), ("b", Some("d"))], "ad", Some(0)),
            (
                &[("a", None), ("b", Some("d")), ("d", None), ("a", Some("c"))],
                "cd",
                Some(2),
            ),
            (&[("a", Some("c")), ("a", None), ("c", None)], "cb", Some(2)),
        ];
        for (replacements, expected, last_rejecting) in cases {
            let steps: Vec<Box<dyn TextStep>> = replacements
                .iter()
                .map(|&(from, to)| -> Box<dyn TextStep> {
                    Box::new(move |text: &str| match (text.find(from), to) {
                        (Some(offset), None) => Err(Rejection {
                            position: Position::Offset(offset),
                            message: from.to_owned(),
                        }),
                        (Some(_), Some(to)) => Ok(text.replace(from, to)),
                        (None, _) => Ok(text.to_owned()),
                    })
                })
                .collect();

            let pass = passing_over(&steps)(&Text::from("ab"));

            assert_eq!(
                pass,
                Pass {
                    text: Text::from(expected),
                    last_rejecting,
                },
                "{replacements:?}",
            );
        }
    }

    #[test]
    fn when_converging_with_rejecting_steps_then_returns_the_text_or_the_first_rejection_of_it() {
        type Replacement = (&'static str, Option<&'static str>);
        type Rejected = (usize, usize, &'static str);
        type Case = (
            &'static str,
            &'static [Replacement],
            &'static str,
            Result<&'static str, Rejected>,
        );
        let cases: [Case; 11] = [
            (
                "a rejection goes away",
                &[(" ", None), (" ", Some(""))],
                " a",
                Ok("a"),
            ),
            (
                "a rejection stays, at its place in the settled text",
                &[("a", None), (" ", Some(""))],
                " a",
                Err((1, 1, "a")),
            ),
            (
                "a later run rejects",
                &[("a", Some("b")), ("b", None)],
                "a",
                Err((1, 1, "b")),
            ),
            (
                "two rejections stay",
                &[("b", None), ("a", None), (" ", Some(""))],
                " ab",
                Err((1, 2, "b")),
            ),
            (
                "the first of two rejections goes away",
                &[(" ", None), ("a", None), (" ", Some(""))],
                " a",
                Err((1, 1, "a")),
            ),
            (
                "only a text between two steps is rejected",
                &[("a", Some("b")), ("b", None), ("b", Some("a"))],
                "a",
                Ok("a"),
            ),
            (
                "a step before the last rejecting one rejects only the settled text",
                &[("a", Some("b")), ("a", None), ("b", None), ("b", Some("a"))],
                "a",
                Err((1, 1, "a")),
            ),
            (
                "a step after the last rejecting one rejects only the settled text",
                &[("a", Some("b")), ("b", None), ("a", None), ("b", Some("a"))],
                "a",
                Ok("a"),
            ),
            (
                "a text that never settles is rejected, but not its source",
                &[("a", None), (".", Some(".a"))],
                ".\r\n",
                Ok(".\r\n"),
            ),
            (
                "a text that never settles is rejected, as is its source",
                &[(".", None), (".", Some(".a"))],
                "\r.\r",
                Err((2, 1, ".")),
            ),
            (
                "a rejection of a carriage return",
                &[("\r", None), ("a", None), (".", Some(".a"))],
                ".\r\n",
                Ok(".\r\n"),
            ),
        ];
        for (name, replacements, source, expected) in cases {
            let line_endings: Box<dyn TextStep> = Box::new(steps::line_endings::apply);
            let steps = std::iter::once(line_endings)
                .chain(replacements.iter().map(|&(from, to)| -> Box<dyn TextStep> {
                    Box::new(move |text: &str| match (text.find(from), to) {
                        (Some(offset), None) => Err(Rejection {
                            position: Position::Offset(offset),
                            message: from.to_owned(),
                        }),
                        (Some(_), Some(to)) => Ok(text.replace(from, to)),
                        (None, _) => Ok(text.to_owned()),
                    })
                }))
                .collect();

            let formatted = converging(steps)(source);

            assert_eq!(
                formatted,
                expected
                    .map(str::to_owned)
                    .map_err(|(line, column, message)| Located {
                        line_column: Some(LineColumn { line, column }),
                        message: message.to_owned(),
                    }),
                "{name}",
            );
        }
    }

    #[test]
    fn when_converging_with_a_step_rejecting_a_lone_surrogate_then_returns_it_as_a_question_mark() {
        let yielding = Fenced(|text: &Text| {
            Ok(Text::from(
                text.units()
                    .iter()
                    .map(|&unit| match unit {
                        0x78 => 0xD800,
                        other => other,
                    })
                    .collect::<Vec<u16>>(),
            ))
        });
        let rejecting = Fenced(|text: &Text| match text.units().contains(&0xD800) {
            true => Err(Located {
                line_column: None,
                message: "a lone surrogate".to_owned(),
            }),
            false => Ok(text.clone()),
        });

        let formatted = converging(vec![Box::new(yielding), Box::new(rejecting)])("x");

        assert_eq!(formatted, Ok("?".to_owned()));
    }

    #[test]
    fn when_converging_with_a_str_step_cycling_then_returns_the_least_text_in_utf16_units() {
        let cycling = |text: &str| -> Result<String, Rejection> {
            Ok(match text {
                "\u{10000}" => "\u{E000}a".to_owned(),
                _ => "\u{10000}".to_owned(),
            })
        };

        let formatted = converging(vec![Box::new(cycling)])("x");

        assert_eq!(formatted, Ok("\u{10000}".to_owned()));
    }

    #[test]
    fn when_padded_cell_with_texts_holding_lone_surrogates_then_returns_them_kept_or_least_in_utf16_units()
     {
        let cases: [(Vec<Vec<u16>>, Vec<u16>); 8] = [
            (
                vec![vec![0xD800, 0x62], vec![0xD800, 0x62]],
                vec![0xD800, 0x62],
            ),
            (
                vec![vec![0xDC00, 0x61], vec![0xD800, 0x62], vec![0xDC00, 0x61]],
                vec![0xD800, 0x62],
            ),
            (
                vec![
                    "\u{10000}".encode_utf16().collect(),
                    "ab".encode_utf16().collect(),
                    "\u{10000}".encode_utf16().collect(),
                ],
                "ab".encode_utf16().collect(),
            ),
            (
                vec![
                    "\u{E000}a".encode_utf16().collect(),
                    "\u{10000}".encode_utf16().collect(),
                    "\u{E000}a".encode_utf16().collect(),
                ],
                "\u{10000}".encode_utf16().collect(),
            ),
            (
                vec![
                    "aaa".encode_utf16().collect(),
                    "\u{E000}\u{E000}".encode_utf16().collect(),
                    "aaa".encode_utf16().collect(),
                ],
                "\u{E000}\u{E000}".encode_utf16().collect(),
            ),
            (
                vec![
                    "\u{10000}\u{10000}".encode_utf16().collect(),
                    "aaa".encode_utf16().collect(),
                    "\u{10000}\u{10000}".encode_utf16().collect(),
                ],
                "aaa".encode_utf16().collect(),
            ),
            (
                vec![
                    "\u{E000}".encode_utf16().collect(),
                    vec![0xD800],
                    "\u{E000}".encode_utf16().collect(),
                ],
                vec![0xD800],
            ),
            (
                vec![
                    vec![0xD800, 0x62],
                    "ab".encode_utf16().collect(),
                    vec![0xD800, 0x62],
                ],
                "ab".encode_utf16().collect(),
            ),
        ];
        for (outputs, expected) in cases {
            let calls = std::cell::Cell::new(0);
            let format = |_: &Text| {
                let output = outputs[calls.get().min(outputs.len() - 1)].clone();
                calls.set(calls.get() + 1);
                Pass {
                    text: Text::from(output),
                    last_rejecting: None,
                }
            };

            let canonical = padded_cell(format)(&Text::from("a"));

            assert_eq!(canonical.text, Text::from(expected), "{outputs:?}");
        }
    }

    #[test]
    fn when_view_with_lone_surrogates_then_returns_a_string_mapping_back_to_the_same_text() {
        let text = Text::from(vec![0x61, 0xDFFF, 0xD800, 0x62]);

        let view = View::avoiding(&text, &[]).map_err(|located| located.message);
        let string = view.as_ref().map(|view| view.string()(&text));
        let back = view
            .as_ref()
            .map(|view| string.as_ref().map(|string| view.back()(string)));

        assert_eq!(string, Ok("a\u{E7FF}\u{E000}b".to_owned()));
        assert_eq!(back, Ok(Ok(text.clone())));
    }

    #[test]
    fn when_view_string_with_a_surrogate_absent_from_the_text_then_returns_its_place_in_the_block()
    {
        let text = Text::from(vec![0xD800]);
        let absent = Text::from(vec![0x61, 0xDABC]);

        let view = View::avoiding(&text, &[]).map_err(|located| located.message);
        let string = view.as_ref().map(|view| view.string()(&absent));
        let back = view.as_ref().map(|view| view.back()("a\u{E2BC}"));

        assert_eq!(string, Ok("a\u{E2BC}".to_owned()));
        assert_eq!(back, Ok(absent));
    }

    #[test]
    fn when_view_avoiding_with_taken_blocks_then_returns_the_first_free_private_use_block() {
        let blocks: Vec<u32> = [0xE000, 0xE800, 0xF000]
            .into_iter()
            .chain((0..31).map(|k| 0xF_0000 + k * 0x800))
            .chain((0..31).map(|k| 0x10_0000 + k * 0x800))
            .collect();
        let cases: [(usize, &[char], Result<char, &str>); 10] = [
            (0, &[], Ok('\u{E000}')),
            (0, &['\u{E7FF}'], Ok('\u{E800}')),
            (1, &[], Ok('\u{E800}')),
            (2, &[], Ok('\u{F000}')),
            (3, &[], Ok('\u{F0000}')),
            (33, &[], Ok('\u{FF000}')),
            (34, &[], Ok('\u{100000}')),
            (64, &[], Ok('\u{10F000}')),
            (
                64,
                &['\u{10F000}'],
                Err("no private-use block is free for the lone surrogates"),
            ),
            (
                65,
                &[],
                Err("no private-use block is free for the lone surrogates"),
            ),
        ];
        for (taken, avoided, expected) in cases {
            let text = Text::from(
                blocks[..taken]
                    .iter()
                    .filter_map(|start| char::from_u32(start + 0x7FF))
                    .collect::<String>()
                    .encode_utf16()
                    .chain([0xD800])
                    .collect::<Vec<u16>>(),
            );

            let view = View::avoiding(&text, avoided);

            assert_eq!(
                view.map(|view| view.string()(&Text::from(vec![0xD800])))
                    .map_err(|located| (located.line_column, located.message)),
                expected
                    .map(String::from)
                    .map_err(|message| (None, message.to_owned())),
                "{taken} {avoided:?}",
            );
        }
    }

    #[test]
    fn when_apply_with_a_str_step_then_returns_its_output_around_the_lone_surrogates_or_its_place()
    {
        let uppercase: fn(&str) -> Result<String, Rejection> = |text| Ok(text.to_uppercase());
        let decode: fn(&str) -> Result<String, Rejection> =
            |text| Ok(text.replace("&#xE000;", "\u{E000}"));
        let reject_last: fn(&str) -> Result<String, Rejection> = |text| {
            Err(Rejection {
                position: Position::Offset(text.len() - 1),
                message: "bad".to_owned(),
            })
        };
        type Case = (
            fn(&str) -> Result<String, Rejection>,
            Vec<u16>,
            Result<Vec<u16>, Option<(usize, usize)>>,
        );
        let cases: [Case; 7] = [
            (
                uppercase,
                vec![0x61, 0xD800, 0x62],
                Ok(vec![0x41, 0xD800, 0x42]),
            ),
            (
                uppercase,
                "ab".encode_utf16().collect(),
                Ok("AB".encode_utf16().collect()),
            ),
            (
                decode,
                "&#xE000;".encode_utf16().collect(),
                Ok("\u{E000}".encode_utf16().collect()),
            ),
            (reject_last, vec![0xD800, 0x61], Err(Some((1, 2)))),
            (
                reject_last,
                "a\nb".encode_utf16().collect(),
                Err(Some((2, 1))),
            ),
            (
                uppercase,
                [0xE000, 0xE800, 0xF000]
                    .into_iter()
                    .chain((0..31).map(|k| 0xF_0000 + k * 0x800))
                    .chain((0..31).map(|k| 0x10_0000 + k * 0x800))
                    .filter_map(char::from_u32)
                    .collect::<String>()
                    .encode_utf16()
                    .chain([0xD800])
                    .collect(),
                Err(None),
            ),
            (
                uppercase,
                [0xE000, 0xE800, 0xF000]
                    .into_iter()
                    .chain((0..31).map(|k| 0xF_0000 + k * 0x800))
                    .chain((0..31).map(|k| 0x10_0000 + k * 0x800))
                    .filter_map(char::from_u32)
                    .chain(['a'])
                    .collect::<String>()
                    .encode_utf16()
                    .collect(),
                Ok([0xE000, 0xE800, 0xF000]
                    .into_iter()
                    .chain((0..31).map(|k| 0xF_0000 + k * 0x800))
                    .chain((0..31).map(|k| 0x10_0000 + k * 0x800))
                    .filter_map(char::from_u32)
                    .chain(['A'])
                    .collect::<String>()
                    .encode_utf16()
                    .collect()),
            ),
        ];
        for (step, units, expected) in cases {
            let text = Text::from(units);

            let applied = step.apply(&text);

            assert_eq!(
                applied
                    .map(|text| text.units().into_owned())
                    .map_err(|located| located.line_column.map(|at| (at.line, at.column))),
                expected,
                "{text:?}",
            );
        }
    }

    #[test]
    fn when_fenced_with_a_text_step_yielding_lone_surrogates_then_returns_them_outside_and_inside_the_fence()
     {
        let source = Text::from(
            "a\n// spotless:off\nb "
                .encode_utf16()
                .chain([0xD800])
                .chain("\n// spotless:on\nb\n".encode_utf16())
                .collect::<Vec<u16>>(),
        );
        let fenced = Fenced(|text: &Text| {
            Ok(Text::from(
                text.units()
                    .iter()
                    .map(|&unit| match unit {
                        0x62 => 0xDC00,
                        other => other,
                    })
                    .collect::<Vec<u16>>(),
            ))
        });
        let steps: Vec<Box<dyn TextStep>> =
            vec![Box::new(steps::line_endings::apply), Box::new(fenced)];

        let formatted = padded_cell(passing_over(&steps))(&source);

        assert_eq!(formatted.last_rejecting, None);
        assert_eq!(
            formatted.text.units().into_owned(),
            "a\n// spotless:off\nb "
                .encode_utf16()
                .chain([0xD800])
                .chain("\n// spotless:on\n".encode_utf16())
                .chain([0xDC00, 0x0A])
                .collect::<Vec<u16>>(),
        );
        assert_eq!(
            formatted.text.to_string(),
            "a\n// spotless:off\nb ?\n// spotless:on\n?\n",
        );
    }

    #[test]
    fn when_padded_cell_with_a_text_step_yielding_u_e000_then_returns_it_kept_with_only_the_lone_surrogate_as_a_question_mark()
     {
        type Case = (&'static [u16], &'static [u16], &'static [u16], &'static str);
        let cases: [Case; 3] = [
            (
                &[0xE000, 0xD800],
                &[0x78, 0x0A],
                &[0xE000, 0xD800, 0x0A],
                "\u{E000}?\n",
            ),
            (&[0xE000], &[0x78, 0x0A], &[0xE000, 0x0A], "\u{E000}\n"),
            (
                &[0xE000],
                &[0x78, 0xD800, 0x0A],
                &[0xE000, 0xD800, 0x0A],
                "\u{E000}?\n",
            ),
        ];
        for (yielded, source, units, expected) in cases {
            let step = move |text: &Text| {
                Ok(Text::from(
                    text.units()
                        .iter()
                        .flat_map(|&unit| match unit {
                            0x78 => yielded.to_vec(),
                            other => vec![other],
                        })
                        .collect::<Vec<u16>>(),
                ))
            };
            let line_endings = steps::line_endings::apply;
            let unfenced = |text: &Text| match step(text).and_then(|text| line_endings.apply(&text))
            {
                Ok(text) => Pass {
                    text,
                    last_rejecting: None,
                },
                Err(_rejected) => Pass {
                    text: text.clone(),
                    last_rejecting: Some(0),
                },
            };
            let steps: Vec<Box<dyn TextStep>> =
                vec![Box::new(line_endings), Box::new(Fenced(step))];

            let through_the_way_back = padded_cell(unfenced)(&Text::from(source.to_vec()));
            let through_the_fence = padded_cell(passing_over(&steps))(&Text::from(source.to_vec()));

            assert_eq!(
                (
                    through_the_way_back.text.to_string(),
                    through_the_way_back.text.units().into_owned(),
                    through_the_way_back.last_rejecting,
                ),
                (expected.to_owned(), units.to_vec(), None),
                "{yielded:?}",
            );
            assert_eq!(
                (
                    through_the_fence.text.to_string(),
                    through_the_fence.text.units().into_owned(),
                    through_the_fence.last_rejecting,
                ),
                (expected.to_owned(), units.to_vec(), None),
                "{yielded:?}",
            );
        }
    }

    #[test]
    fn when_fenced_with_a_rejection_or_no_free_block_then_returns_it_located_or_the_text() {
        let every_block: Vec<u16> = [0xE000, 0xE800, 0xF000]
            .into_iter()
            .chain((0..31).map(|k| 0xF_0000 + k * 0x800))
            .chain((0..31).map(|k| 0x10_0000 + k * 0x800))
            .filter_map(char::from_u32)
            .collect::<String>()
            .encode_utf16()
            .collect();
        type Case = (
            Vec<u16>,
            Result<Text, Located>,
            Result<Vec<u16>, Option<(usize, usize)>>,
        );
        let cases: [Case; 5] = [
            (vec![0x62, 0xD800], Ok(Text::from("a")), Ok(vec![0x61])),
            (
                "a\n// spotless:off\nb\n// spotless:on\n"
                    .encode_utf16()
                    .collect(),
                Err(Located {
                    line_column: Some(LineColumn { line: 7, column: 3 }),
                    message: "bad".to_owned(),
                }),
                Err(Some((7, 3))),
            ),
            (
                "a\n// spotless:off\nb\n// spotless:on\n"
                    .encode_utf16()
                    .collect(),
                Ok(Text::from("a\n")),
                Err(Some((1, 1))),
            ),
            (every_block.clone(), Ok(Text::from("a")), Ok(vec![0x61])),
            (
                every_block.into_iter().chain([0xD800]).collect(),
                Ok(Text::from("a")),
                Err(None),
            ),
        ];
        for (units, within, expected) in cases {
            let fenced = Fenced(|_: &Text| match &within {
                Ok(text) => Ok(text.clone()),
                Err(located) => Err(Located {
                    line_column: located.line_column.as_ref().map(|at| LineColumn {
                        line: at.line,
                        column: at.column,
                    }),
                    message: located.message.clone(),
                }),
            });

            let applied = fenced.apply(&Text::from(units));

            assert_eq!(
                applied
                    .map(|text| text.units().into_owned())
                    .map_err(|located| located.line_column.map(|at| (at.line, at.column))),
                expected,
            );
        }
    }
}
