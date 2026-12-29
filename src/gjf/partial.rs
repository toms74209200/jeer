use super::builder::Region;
use super::input::{Input, Token};
use super::output::Lines;
use super::reflow::Replacement;
use crate::pipeline::Located;

pub struct Formatted<'s> {
    pub input: Input<'s>,
    pub lines: Lines,
    pub regions: Vec<Region>,
}

impl Formatted<'_> {
    pub fn replacements(
        &self,
        text: &str,
        ranges: impl Iterator<Item = (usize, usize)>,
    ) -> Result<Vec<Replacement>, Located> {
        let tokens = || self.input.tokens.iter().chain([&self.input.eof]);
        let region = |k: usize| {
            self.regions
                .iter()
                .find(|(first, last)| (*first..=*last).contains(&k))
        };
        let breakable = ranges.filter_map(|(start, end)| {
            let enclosed: Vec<&Token> = tokens()
                .filter(|token| {
                    let (_, first) = token.first();
                    let (_, last) = token.last();
                    first.position < end && last.position + last.text.len() > start
                })
                .collect();
            let last = match text[end..].chars().all(char::is_whitespace) {
                true => &self.input.eof,
                false => *enclosed.last()?,
            };
            let first = enclosed.first().copied().unwrap_or(last);
            let (low, _) = region(first.index)?;
            let (_, high) = region(last.index)?;
            Some((*low, *high + 1))
        });
        let merged = breakable.fold(Vec::<Region>::new(), |mut merged, (low, high)| {
            match merged.last_mut() {
                Some((_, previous)) if low <= *previous => *previous = high.max(*previous),
                Some(_) | None => merged.push((low, high)),
            }
            merged
        });
        let lines = &self.lines;
        let no_line = |endpoint: &str| Located {
            line_column: None,
            message: format!(
                r#"Cannot invoke "com.google.common.collect.Range.{endpoint}()" because the return value of "java.util.Map.get(Object)" is null (...)"#
            ),
        };
        let token_of = |k: usize| {
            tokens().find(|token| {
                let (first, _) = token.first();
                let (last, _) = token.last();
                first <= k && k <= last
            })
        };
        merged
            .into_iter()
            .filter_map(|(low, high)| {
                let (start_index, start) = token_of(low)?.first();
                let (end_index, end) = token_of(high - 1)?.last();
                let replace_from = text[..start.position]
                    .trim_end_matches(char::is_whitespace)
                    .len();
                let (first_line, last_line) = match (
                    self.lines.holding(start_index),
                    self.lines.holding(end_index),
                ) {
                    (Some((first, _)), Some((_, last))) => (first, last),
                    (None, _) => return Some(Err(no_line("lowerEndpoint"))),
                    (Some(_), None) => return Some(Err(no_line("upperEndpoint"))),
                };
                let blank_before = lines.text[..lines.start(first_line)]
                    .rsplit_terminator('\n')
                    .take_while(|line| line.is_empty())
                    .count();
                let to = lines.start(last_line).saturating_sub(1);
                let from = lines.start(first_line - blank_before).saturating_sub(1);
                let written = &lines.text[from.min(to)..to];
                let ended = match end_index + 1 == self.input.eof.index {
                    true => text.len(),
                    false => end.position + end.text.len(),
                };
                let rest = &text[ended..];
                let spaces = rest.len() - rest.trim_start_matches(char::is_whitespace).len();
                let newline = rest[..spaces].rfind('\n');
                let blank_after = lines.text[lines.start(last_line)..]
                    .split_terminator('\n')
                    .take_while(|line| line.chars().all(char::is_whitespace))
                    .count();
                let separator = match newline {
                    Some(_) => "",
                    None => "\n",
                };
                Some(Ok((
                    (replace_from, ended + newline.unwrap_or(spaces)),
                    [written, separator, &"\n".repeat(blank_after)].concat(),
                )))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::Located;
    use crate::gjf::utf16::Utf16;
    use crate::gjf::{Parsed, format_cleaned, input};

    #[test]
    fn when_replacements_with_character_ranges_then_returns_what_gjf_replaces_on_its_regions() {
        let cases = [
            (
                "package p;\n\nimport a.B;\n\nclass A {\n  int a;\n\n  int b;\n}\n",
                vec![(8, 9)],
                vec![((0, 11), "package p;\n")],
            ),
            (
                "package p;\n\nimport a.B;\n\nclass A {\n  int a;\n\n  int b;\n}\n",
                vec![(19, 22)],
                vec![((10, 24), "\n\nimport a.B;\n")],
            ),
            (
                "package p;\n\nimport a.B;\n\nclass A {\n  int a;\n\n  int b;\n}\n",
                vec![(31, 32)],
                vec![((23, 34), "\n\nclass A {")],
            ),
            (
                "package p;\n\nimport a.B;\n\nclass A {\n  int a;\n\n  int b;\n}\n",
                vec![(41, 42)],
                vec![((34, 44), "\n  int a;\n")],
            ),
            (
                "package p;\n\nimport a.B;\n\nclass A {\n  int a;\n\n  int b;\n}\n",
                vec![(51, 52)],
                vec![((43, 53), "\n\n  int b;")],
            ),
            (
                "package p;\n\nimport a.B;\n\nclass A {\n  int a;\n\n  int b;\n}\n",
                vec![(47, 50), (51, 52)],
                vec![((43, 53), "\n\n  int b;")],
            ),
            (
                "package p;\n\nimport a.B;\n\nclass A {\n  int a;\n\n  int b;\n}\n",
                vec![(41, 42), (51, 52)],
                vec![((34, 53), "\n  int a;\n\n  int b;")],
            ),
            (
                "package p;\n\nimport a.B;\n\nclass A {\n  int a;\n\n  int b;\n}\n",
                vec![(8, 9), (51, 52)],
                vec![((0, 11), "package p;\n"), ((43, 53), "\n\n  int b;")],
            ),
            (
                "package p;\n\nimport a.B;\n\nclass A {\n  int a;\n\n  int b;\n}\n",
                vec![(54, 55)],
                vec![((53, 56), "\n}\n")],
            ),
            (
                "class A {}\n// end\n",
                vec![(6, 7)],
                vec![((0, 10), "class A {}")],
            ),
            (
                "class A {}\n// end\n",
                vec![(11, 17)],
                vec![((10, 18), "\n// end\n")],
            ),
            (
                "enum E {\n  X,\n  Y\n}\n",
                vec![(11, 12)],
                vec![((8, 13), "\n  X,")],
            ),
            (
                "enum E {\n  X,\n  Y\n}\n",
                vec![(16, 17)],
                vec![((13, 17), "\n  Y")],
            ),
            (
                "@A\nmodule a.b {\n  requires c;\n\n  exports d;\n}\n",
                vec![(1, 2)],
                vec![((0, 15), "@A\nmodule a.b {")],
            ),
            (
                "@A\nmodule a.b {\n  requires c;\n\n  exports d;\n}\n",
                vec![(27, 28)],
                vec![((15, 30), "\n  requires c;\n")],
            ),
            (
                "@A\nmodule a.b {\n  requires c;\n\n  exports d;\n}\n",
                vec![(41, 42)],
                vec![((29, 43), "\n\n  exports d;")],
            ),
        ];
        for (source, ranges, expected) in cases {
            let parsed = Parsed::try_from(source.to_owned()).ok();
            let formatted = parsed.as_ref().and_then(|parsed| {
                format_cleaned(
                    parsed,
                    input::build(&parsed.text, &parsed.tokens),
                    &Utf16::default(),
                )
                .ok()
            });

            let replacements =
                formatted.map(|formatted| formatted.replacements(source, ranges.iter().copied()));

            let expected = expected
                .into_iter()
                .map(|(range, text)| (range, text.to_owned()))
                .collect();
            assert_eq!(replacements, Some(Ok(expected)), "{source:?} {ranges:?}");
        }
    }

    #[test]
    fn when_replacements_with_ranges_inside_members_then_returns_what_gjf_replaces_on_its_inner_regions()
     {
        let cases = [
            (
                "class A {\n  void f() {\n    int a;\n\n    if (b) {\n      g();\n    }\n  }\n}\n",
                vec![(31, 32)],
                vec![((22, 34), "\n    int a;\n")],
            ),
            (
                "class A {\n  void f() {\n    int a;\n\n    if (b) {\n      g();\n    }\n  }\n}\n",
                vec![(39, 41)],
                vec![((33, 47), "\n\n    if (b) {")],
            ),
            (
                "class A {\n  void f() {\n    int a;\n\n    if (b) {\n      g();\n    }\n  }\n}\n",
                vec![(54, 55)],
                vec![((47, 58), "\n      g();")],
            ),
            (
                "class A {\n  void f() {\n    int a;\n\n    if (b) {\n      g();\n    }\n  }\n}\n",
                vec![(63, 64)],
                vec![((58, 64), "\n    }")],
            ),
            (
                "class A {\n  void f() {\n    int a;\n\n    if (b) {\n      g();\n    }\n  }\n}\n",
                vec![(67, 68)],
                vec![((64, 68), "\n  }")],
            ),
            (
                "class A {\n  void f() {\n    switch (a) {\n      case 1:\n        g();\n      default:\n    }\n    switch (b) {\n    }\n  }\n}\n",
                vec![(46, 50)],
                vec![((39, 53), "\n      case 1:")],
            ),
            (
                "class A {\n  void f() {\n    switch (a) {\n      case 1:\n        g();\n      default:\n    }\n    switch (b) {\n    }\n  }\n}\n",
                vec![(73, 80)],
                vec![((66, 81), "\n      default:")],
            ),
            (
                "class A {\n  void f() {\n    switch (a) {\n      case 1:\n        g();\n      default:\n    }\n    switch (b) {\n    }\n  }\n}\n",
                vec![(86, 87)],
                vec![((81, 87), "\n    }")],
            ),
            (
                "class A {\n  void f() {\n    switch (a) {\n      case 1:\n        g();\n      default:\n    }\n    switch (b) {\n    }\n  }\n}\n",
                vec![(109, 110)],
                vec![((87, 110), "\n    switch (b) {\n    }")],
            ),
            (
                "class A {\n  {\n    g();\n  }\n}\n\nrecord R(int a) {\n  R {\n    g();\n  }\n}\n",
                vec![(18, 19)],
                vec![((13, 22), "\n    g();")],
            ),
            (
                "class A {\n  {\n    g();\n  }\n}\n\nrecord R(int a) {\n  R {\n    g();\n  }\n}\n",
                vec![(25, 26)],
                vec![((22, 26), "\n  }")],
            ),
            (
                "class A {\n  {\n    g();\n  }\n}\n\nrecord R(int a) {\n  R {\n    g();\n  }\n}\n",
                vec![(65, 66)],
                vec![((62, 66), "\n  }")],
            ),
            (
                "class A {\n  Object o =\n      new Object() {\n        int a;\n\n        int b;\n      };\n  int c;\n}\n",
                vec![(72, 73)],
                vec![(
                    (9, 83),
                    "\n  Object o =\n      new Object() {\n        int a;\n\n        int b;\n      };",
                )],
            ),
            (
                "class A {\n  Object o =\n      new Object() {\n        int a;\n\n        int b;\n      };\n  int c;\n}\n",
                vec![(90, 91)],
                vec![((83, 92), "\n  int c;")],
            ),
            (
                "class A {\n  Runnable r =\n      () -> {\n        g();\n      };\n  int c;\n}\n",
                vec![(47, 48)],
                vec![(
                    (9, 60),
                    "\n  Runnable r =\n      () -> {\n        g();\n      };",
                )],
            ),
            (
                "class A {\n  Runnable r =\n      () -> {\n        g();\n      };\n  int c;\n}\n",
                vec![(67, 68)],
                vec![((60, 69), "\n  int c;")],
            ),
            (
                "class A {\n  int a =\n      switch (b) {\n        case 1 -> 2;\n        default -> 3;\n      };\n  int c;\n}\n",
                vec![(68, 75)],
                vec![(
                    (9, 90),
                    "\n  int a =\n      switch (b) {\n        case 1 -> 2;\n        default -> 3;\n      };",
                )],
            ),
            (
                "class A {\n  int a =\n      switch (b) {\n        case 1 -> 2;\n        default -> 3;\n      };\n  int c;\n}\n",
                vec![(97, 98)],
                vec![((90, 99), "\n  int c;")],
            ),
            (
                "class A {\n  Object o =\n      new Object() {\n        enum E {\n          X {\n            int a;\n          }\n        }\n      };\n}\n",
                vec![(91, 92)],
                vec![(
                    (9, 124),
                    "\n  Object o =\n      new Object() {\n        enum E {\n          X {\n            int a;\n          }\n        }\n      };",
                )],
            ),
        ];
        for (source, ranges, expected) in cases {
            let parsed = Parsed::try_from(source.to_owned()).ok();
            let formatted = parsed.as_ref().and_then(|parsed| {
                format_cleaned(
                    parsed,
                    input::build(&parsed.text, &parsed.tokens),
                    &Utf16::default(),
                )
                .ok()
            });

            let replacements =
                formatted.map(|formatted| formatted.replacements(source, ranges.iter().copied()));

            let expected = expected
                .into_iter()
                .map(|(range, text)| (range, text.to_owned()))
                .collect();
            assert_eq!(replacements, Some(Ok(expected)), "{source:?} {ranges:?}");
        }
    }

    #[test]
    fn when_replacements_with_ranges_up_to_the_end_then_returns_what_gjf_replaces_up_to_the_eof() {
        let cases = [
            ("", (0, 0), ((0, 0), "\n")),
            ("  ", (0, 2), ((0, 2), "\n")),
            ("\n\n", (0, 2), ((0, 2), "\n")),
            ("\u{c}", (0, 1), ((0, 1), "\n")),
            ("\u{c}\n\u{c}// x\n", (0, 8), ((0, 8), "\n\u{c}// x\n")),
            ("class A {}\n\n", (0, 12), ((0, 12), "class A {}\n")),
            ("class A {}\n\n", (11, 12), ((10, 12), "\n")),
        ];
        for (source, range, (replaced, text)) in cases {
            let parsed = Parsed::try_from(source.to_owned()).ok();
            let formatted = parsed.as_ref().and_then(|parsed| {
                format_cleaned(
                    parsed,
                    input::build(&parsed.text, &parsed.tokens),
                    &Utf16::default(),
                )
                .ok()
            });

            let replacements =
                formatted.map(|formatted| formatted.replacements(source, std::iter::once(range)));

            assert_eq!(
                replacements,
                Some(Ok(vec![(replaced, text.to_owned())])),
                "{source:?} {range:?}"
            );
        }
    }

    #[test]
    fn when_replacements_with_an_eof_past_the_last_line_then_returns_gjf_rejection() {
        let cases = [
            ("\u{c}\n", "lowerEndpoint"),
            ("\n\u{c}", "lowerEndpoint"),
            ("class A {}\n\u{c}\n", "upperEndpoint"),
            ("// x\n\u{c}", "upperEndpoint"),
        ];
        for (source, endpoint) in cases {
            let parsed = Parsed::try_from(source.to_owned()).ok();
            let formatted = parsed.as_ref().and_then(|parsed| {
                format_cleaned(
                    parsed,
                    input::build(&parsed.text, &parsed.tokens),
                    &Utf16::default(),
                )
                .ok()
            });

            let replacements = formatted.map(|formatted| {
                formatted.replacements(source, std::iter::once((0, source.len())))
            });

            assert_eq!(
                replacements,
                Some(Err(Located {
                    line_column: None,
                    message: format!(
                        r#"Cannot invoke "com.google.common.collect.Range.{endpoint}()" because the return value of "java.util.Map.get(Object)" is null (...)"#
                    ),
                })),
                "{source:?}"
            );
        }
    }
}
