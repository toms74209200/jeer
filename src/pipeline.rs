use std::cmp::Ordering;

use crate::gjf;
use crate::lexer;
use crate::parser;
use crate::steps;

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

impl Located {
    pub fn at(text: &str, rejection: Rejection) -> Located {
        match rejection.position {
            Position::Placed(line_column) => Located {
                line_column,
                message: rejection.message,
            },
            Position::Offset(offset) => {
                let before = &text[..offset.min(text.len())];
                let line = before.matches('\n').count() + 1;
                let column = before
                    .rfind('\n')
                    .map_or(before.chars().count(), |n| before[n + 1..].chars().count())
                    + 1;
                Located {
                    line_column: Some(LineColumn { line, column }),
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

const MAX_CYCLE: usize = 10;

fn settle<F>(format: &F, source: &str, applied: Vec<String>) -> Result<String, Located>
where
    F: Fn(&str) -> Result<String, Located>,
{
    let last = &applied[applied.len() - 1];
    if (applied.len() == 1 && last == source) || applied.len() == MAX_CYCLE {
        return Ok(source.to_owned());
    }
    let next = format(last)?;
    if next == *last {
        return Ok(next);
    }
    match applied.iter().position(|text| *text == next) {
        Some(start) => {
            Ok(applied[start + 1..]
                .iter()
                .fold(applied[start].clone(), |least, text| {
                    match text
                        .encode_utf16()
                        .count()
                        .cmp(&least.encode_utf16().count())
                        .then_with(|| text.encode_utf16().cmp(least.encode_utf16()))
                    {
                        Ordering::Less => text.clone(),
                        Ordering::Equal | Ordering::Greater => least,
                    }
                }))
        }
        None => settle(format, source, applied.into_iter().chain([next]).collect()),
    }
}

pub fn padded_cell<F>(format: F) -> impl Fn(&str) -> Result<String, Located>
where
    F: Fn(&str) -> Result<String, Located>,
{
    move |source| {
        let once = format(source)?;
        settle(&format, source, vec![once])
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Profile {
    Whitespace,
    ImportOrder,
    UnusedImports,
    Toggle,
    LexerRoundtrip,
    CstRoundtrip,
    Gjf,
    GjfReflow,
}

impl std::str::FromStr for Profile {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "whitespace" => Ok(Profile::Whitespace),
            "import-order" => Ok(Profile::ImportOrder),
            "unused-imports" => Ok(Profile::UnusedImports),
            "toggle" => Ok(Profile::Toggle),
            "lexer-roundtrip" => Ok(Profile::LexerRoundtrip),
            "cst-roundtrip" => Ok(Profile::CstRoundtrip),
            "gjf" => Ok(Profile::Gjf),
            "gjf-reflow" => Ok(Profile::GjfReflow),
            other => Err(format!("unknown profile: {other}")),
        }
    }
}

enum SpotlessStep {
    TrimTrailingWhitespace,
    EndWithNewline,
    ImportOrder,
    RemoveUnusedImports,
    GoogleJavaFormat(gjf::Options),
}

impl SpotlessStep {
    fn step(self) -> Step {
        match self {
            SpotlessStep::TrimTrailingWhitespace => {
                Box::new(steps::trim_trailing_whitespace::apply)
            }
            SpotlessStep::EndWithNewline => Box::new(steps::end_with_newline::apply),
            SpotlessStep::ImportOrder => Box::new(steps::import_order::apply),
            SpotlessStep::RemoveUnusedImports => Box::new(steps::unused_imports::apply),
            SpotlessStep::GoogleJavaFormat(options) => Box::new(gjf::step(options)),
        }
    }
}

enum Fence {
    Unfenced,
    ToggleOffOn,
}

struct Spotless {
    fence: Fence,
    steps: Vec<SpotlessStep>,
}

impl Spotless {
    fn steps(self) -> Vec<Step> {
        let selected = self.steps.into_iter().map(SpotlessStep::step);
        let line_endings: Step = Box::new(steps::line_endings::apply);
        match self.fence {
            Fence::Unfenced => std::iter::once(line_endings).chain(selected).collect(),
            Fence::ToggleOffOn => {
                let within = compose(selected.collect());
                vec![
                    line_endings,
                    Box::new(steps::toggle::preserving(move |text: &str| {
                        within(text).map_err(Rejection::from)
                    })),
                ]
            }
        }
    }
}

impl Profile {
    fn steps(self) -> Vec<Step> {
        match self {
            Profile::Whitespace => Spotless {
                fence: Fence::Unfenced,
                steps: vec![
                    SpotlessStep::TrimTrailingWhitespace,
                    SpotlessStep::EndWithNewline,
                ],
            }
            .steps(),
            Profile::ImportOrder => Spotless {
                fence: Fence::Unfenced,
                steps: vec![SpotlessStep::ImportOrder],
            }
            .steps(),
            Profile::UnusedImports => Spotless {
                fence: Fence::Unfenced,
                steps: vec![SpotlessStep::RemoveUnusedImports],
            }
            .steps(),
            Profile::Toggle => Spotless {
                fence: Fence::ToggleOffOn,
                steps: vec![SpotlessStep::TrimTrailingWhitespace],
            }
            .steps(),
            Profile::LexerRoundtrip => vec![Box::new(|source: &str| {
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
            })],
            Profile::CstRoundtrip => vec![Box::new(|source: &str| {
                parser::parse(source)
                    .map(|unit| {
                        parser::syntax::Node::from(&unit)
                            .tokens()
                            .iter()
                            .map(|t| &source[t.start..t.end])
                            .collect()
                    })
                    .map_err(Rejection::from)
            })],
            Profile::Gjf => Spotless {
                fence: Fence::Unfenced,
                steps: vec![SpotlessStep::GoogleJavaFormat(gjf::Options::default())],
            }
            .steps(),
            Profile::GjfReflow => Spotless {
                fence: Fence::Unfenced,
                steps: vec![SpotlessStep::GoogleJavaFormat(gjf::Options {
                    reflow_long_strings: true,
                })],
            }
            .steps(),
        }
    }
}

impl Profile {
    pub fn pipeline(self) -> impl Fn(&str) -> Result<String, Located> {
        padded_cell(compose(self.steps()))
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
                Err(Some((3, 3))),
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
                Err(Some((3, 7))),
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
            (Profile::ImportOrder, "  ", Err(Some((1, 1)))),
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
                SpotlessStep::GoogleJavaFormat(gjf::Options::default()),
                "class A{int x;}\r\n",
                "class A {\n  int x;\n}\n",
            ),
            (
                SpotlessStep::GoogleJavaFormat(gjf::Options::default()),
                include_str!("../tests/fixtures/gjf-reflow/reflow-argument/input.java"),
                "class A {\n  void f() {\n    log(\n        \"This message is long enough that it does not fit on one line together with the call around it.\");\n  }\n}\n",
            ),
            (
                SpotlessStep::GoogleJavaFormat(gjf::Options {
                    reflow_long_strings: true,
                }),
                include_str!("../tests/fixtures/gjf-reflow/reflow-argument/input.java"),
                include_str!("../tests/fixtures/gjf-reflow/reflow-argument/expected.java"),
            ),
        ];
        for (step, source, expected) in cases {
            let spotless = Spotless {
                fence: Fence::Unfenced,
                steps: vec![step],
            };

            let formatted = padded_cell(compose(spotless.steps()))(source);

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

            let formatted = padded_cell(compose(spotless.steps()))(source);

            assert_eq!(formatted, Ok(expected.to_owned()));
        }
    }

    #[test]
    fn when_spotless_with_steps_in_an_order_then_returns_their_output_applied_in_that_order() {
        let spotless = Spotless {
            fence: Fence::Unfenced,
            steps: vec![SpotlessStep::EndWithNewline, SpotlessStep::ImportOrder],
        };

        let formatted = padded_cell(compose(spotless.steps()))("  ");

        assert_eq!(formatted, Ok(String::new()));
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
    fn when_padded_cell_with_each_kind_of_sequence_then_returns_its_canonical_form() {
        let sequences: [(&str, &[&str], &str); 5] = [
            ("a", &["a"], "a"),
            ("a", &["b", "b"], "b"),
            ("a", &["b", "c", "d", "d"], "d"),
            ("a", &["bbb", "cc", "dddd", "cc"], "cc"),
            (
                "a",
                &["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11"],
                "a",
            ),
        ];
        for (source, outputs, expected) in sequences {
            let calls = std::cell::Cell::new(0);
            let format = |_: &str| {
                let output = outputs[calls.get().min(outputs.len() - 1)];
                calls.set(calls.get() + 1);
                Ok(output.to_owned())
            };

            let canonical = padded_cell(format)(source);

            assert_eq!(canonical, Ok(expected.to_owned()), "{outputs:?}");
        }
    }

    #[test]
    fn when_padded_cell_with_a_rejecting_pass_then_returns_the_rejection() {
        let cases = [Some((1, 1)), None];
        for place in cases {
            let rejected = Located {
                line_column: place.map(|(line, column)| LineColumn { line, column }),
                message: "bad".to_owned(),
            };
            let format = |text: &str| match text {
                "a" => Ok("b".to_owned()),
                _ => Err(Located {
                    line_column: place.map(|(line, column)| LineColumn { line, column }),
                    message: "bad".to_owned(),
                }),
            };

            let canonical = padded_cell(format)("a");

            assert_eq!(canonical, Err(rejected), "{place:?}");
        }
    }
}
