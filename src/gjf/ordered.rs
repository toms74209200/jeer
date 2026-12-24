use std::ops::Deref;
use std::rc::Rc;

use super::input::Tok;
use super::{Parse, Parsed, Stepped, imports, unused_imports};
use crate::pipeline::Located;

#[derive(Clone)]
pub(super) struct Ordered(Rc<Parsed>);

impl Deref for Ordered {
    type Target = Parsed;

    fn deref(&self) -> &Parsed {
        &self.0
    }
}

pub(super) fn order_imports<'s>(
    parsed: &'s Rc<Parsed>,
    toks: impl FnOnce() -> Vec<Tok<'s>>,
) -> Result<Stepped, Located> {
    let kept = unused_imports::kept(&parsed.text, &parsed.unit, &parsed.tokens)
        .map_err(|rejection| Located::at(&parsed.text, rejection))?;
    let ordered = match kept == parsed.text {
        true => imports::ordered(&parsed.text, &toks())
            .map_err(|rejection| Located::at(&parsed.text, rejection))?,
        false => imports::reorder(&kept).map_err(|rejection| Located::at(&kept, rejection))?,
    };
    match ordered == parsed.text {
        true => Ok(Stepped::Parsed(Parse::ImportsOrdered(Ordered(Rc::clone(
            parsed,
        ))))),
        false => Ok(Stepped::Unparsed(ordered)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gjf::input;
    use crate::parser;
    use crate::pipeline::LineColumn;

    #[test]
    fn when_order_imports_with_a_parsed_text_then_returns_it_with_its_used_imports_in_order() {
        let cases = [
            (
                "import a.A;\nimport b.B;\n\nclass C {\n  A<A<B>> a;\n}\n",
                true,
                "import a.A;\nimport b.B;\n\nclass C {\n  A<A<B>> a;\n}\n",
            ),
            (
                "import b.B;\nimport a.A;\n\nclass C {\n  A<A<B>> a;\n}\n",
                false,
                "import a.A;\nimport b.B;\n\nclass C {\n  A<A<B>> a;\n}\n",
            ),
            (
                "import b.B;\nimport c.C;\nimport a.A;\n\nclass D {\n  A<A<B>> a;\n}\n",
                false,
                "import a.A;\nimport b.B;\n\nclass D {\n  A<A<B>> a;\n}\n",
            ),
        ];
        for (input, is_the_parse_with_its_imports_ordered, expected) in cases {
            let parsed = Parsed::try_from(input.to_owned()).ok().map(Rc::new);

            let ordered = parsed.as_ref().map(|parsed| {
                order_imports(parsed, || {
                    let (toks, _, _) = input::toks(&parsed.text, &parsed.tokens);
                    toks
                })
                .map(|ordered| match ordered {
                    Stepped::Parsed(Parse::ImportsOrdered(kept)) => (true, kept.text.clone()),
                    Stepped::Parsed(Parse::ImportsUnread(unread)) => (false, unread.text.clone()),
                    Stepped::Unparsed(text) => (false, text),
                })
            });

            assert_eq!(
                ordered,
                Some(Ok((
                    is_the_parse_with_its_imports_ordered,
                    expected.to_owned()
                ))),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_order_imports_with_a_text_a_step_rejects_then_returns_its_place_in_the_text_it_read() {
        let place = |line, column| Some(LineColumn { line, column });
        let cases = [
            (
                "import a.A;\n/* c */\nimport b.B;\n\nclass C {\n  A<B> a;\n}\n",
                place(1, 1),
                "Imports not contiguous (perhaps a comment separates them?)",
            ),
            (
                "import a.A;\nimport c.C;\n/* c */\nimport b.B;\n\nclass D {\n  A<B> a;\n}\n",
                place(1, 1),
                "Imports not contiguous (perhaps a comment separates them?)",
            ),
            (
                "import a.B;\n\n/// -\ta\nclass A {}\n",
                None,
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
        ];
        for (input, line_column, message) in cases {
            let parsed = Parsed::try_from(input.to_owned()).ok().map(Rc::new);

            let ordered = parsed.as_ref().map(|parsed| {
                order_imports(parsed, || {
                    let (toks, _, _) = input::toks(&parsed.text, &parsed.tokens);
                    toks
                })
                .err()
            });

            assert_eq!(
                ordered,
                Some(Some(Located {
                    line_column,
                    message: message.to_owned(),
                })),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_order_imports_with_any_parsed_imports_then_returns_text_that_parses() {
        let seeds = std::iter::successors(Some(0x9e37_79b9_7f4a_7c15u64), |s| {
            Some(
                s.wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407),
            )
        });
        let cases = seeds.take(64).map(|seed| {
            let letters: String = (0..seed % 8 + 1)
                .map(|i| char::from(b'a' + (seed >> (i * 5) & 0x0f) as u8))
                .collect();
            let trailing = match seed >> 50 & 1 {
                0 => String::new(),
                _ => format!(" // {letters}"),
            };
            let imports = [
                format!("import q.U{letters};{trailing}\n"),
                format!("import static q.S.m{letters};\n"),
                format!("import p.V{letters};\n"),
            ];
            let rotated: String = imports
                .iter()
                .cycle()
                .skip((seed >> 40) as usize % 3)
                .take(3)
                .map(String::as_str)
                .collect();
            format!(
                "package p;\n\n{rotated}\nclass A {{\n  U{letters} f;\n  String s = \"{}\";\n}}\n",
                "x".repeat(100)
            )
        });
        for source in cases {
            let parsed = Parsed::try_from(source.clone()).ok().map(Rc::new);

            let ordered = parsed.as_ref().map(|parsed| {
                order_imports(parsed, || {
                    let (toks, _, _) = input::toks(&parsed.text, &parsed.tokens);
                    toks
                })
            });

            let rejected = ordered.map(|ordered| {
                ordered.map(|ordered| match ordered {
                    Stepped::Parsed(parse) => parser::parse(&parse.text).err(),
                    Stepped::Unparsed(text) => parser::parse(&text).err(),
                })
            });
            assert_eq!(rejected, Some(Ok(None)), "{source:?}");
        }
    }
}
