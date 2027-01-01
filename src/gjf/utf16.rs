use std::cell::RefCell;

use super::Refused;
use crate::pipeline::{Located, Position, Rejection, Text, View};

#[derive(Default)]
pub struct Utf16<'a> {
    pub view: Option<&'a View>,
    pub claimed: RefCell<Option<Vec<char>>>,
}

impl Utf16<'_> {
    pub fn read(&self, string: &str) -> Text {
        match self.view {
            None => Text::from(string),
            Some(view) => view.back()(string),
        }
    }

    pub fn shown(&self, text: &Text) -> String {
        let shown = match (self.view, text) {
            (None, Text::Paired(paired)) => Some(paired.clone()),
            (None, Text::Unpaired(_)) => None,
            (Some(view), _) => {
                Some(view.string()(text)).filter(|string| view.back()(string) == *text)
            }
        };
        match shown {
            Some(string) => string,
            None => {
                let code_points = text.decoded(|_unpaired| None).chars().collect();
                self.claimed.replace(Some(code_points));
                text.to_string()
            }
        }
    }

    pub(super) fn located(&self, Refused { text, error }: Refused) -> Located {
        let Rejection { position, message } = Rejection::from(error);
        let at = match position {
            Position::Offset(offset) => text.get(offset..).and_then(|rest| rest.chars().next()),
            Position::Placed(_) => None,
        };
        let message = match at {
            Some(c) => {
                let at = c.to_string();
                let [written, read] = [Text::from(at.as_str()), self.read(&at)].map(|text| {
                    text.units()
                        .iter()
                        .map(|unit| format!("\\u{unit:04x}"))
                        .collect::<String>()
                });
                message.replace(&written, &read)
            }
            None => message,
        };
        Located::at(&text, Rejection { position, message })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gjf::Parsed;
    use crate::pipeline::LineColumn;

    #[test]
    fn when_read_with_a_string_then_returns_its_text_with_the_surrogates_the_view_placed() {
        let lone = Text::from(vec![0x61, 0xDE00]);
        let view = View::avoiding(&lone, &[]).ok();
        let cases = [
            (None, Text::from("a\u{E600}")),
            (view.as_ref(), Text::from(vec![0x61, 0xDE00])),
        ];
        for (view, expected) in cases {
            let utf16 = Utf16 {
                view,
                ..Utf16::default()
            };

            let read = utf16.read("a\u{E600}");

            assert_eq!(read, expected);
        }
    }

    #[test]
    fn when_shown_with_a_text_then_returns_its_string_or_claims_its_code_points() {
        let lone = Text::from(vec![0x61, 0xDE00]);
        let view = View::avoiding(&lone, &[]).ok();
        let cases = [
            (None, Text::from("ab"), "ab", None),
            (None, Text::from(vec![0x61, 0xDE00]), "a?", Some(vec!['a'])),
            (
                view.as_ref(),
                Text::from(vec![0x61, 0xDE00]),
                "a\u{E600}",
                None,
            ),
            (
                view.as_ref(),
                Text::from("a\u{E000}"),
                "a\u{E000}",
                Some(vec!['a', '\u{E000}']),
            ),
            (
                view.as_ref(),
                Text::from(vec![0xDE00, 0xE000]),
                "?\u{E000}",
                Some(vec!['\u{E000}']),
            ),
        ];
        for (view, text, expected, claimed) in cases {
            let utf16 = Utf16 {
                view,
                ..Utf16::default()
            };

            let shown = utf16.shown(&text);

            assert_eq!(
                (shown.as_str(), utf16.claimed.into_inner()),
                (expected, claimed),
                "{text:?}"
            );
        }
    }

    #[test]
    fn when_located_with_a_refused_text_then_returns_its_error_naming_the_surrogate_read_at_its_place()
     {
        let lone = Text::from(vec![0xDE00]);
        let first = View::avoiding(&lone, &[]).ok();
        let low: Vec<char> = ('\u{E000}'..'\u{F800}').step_by(0x800).collect();
        let supplementary = View::avoiding(&lone, &low).ok();
        let cases = [
            (
                None,
                "\u{E600}",
                Some((1, 1)),
                r"illegal character: '\ue600'",
            ),
            (
                first.as_ref(),
                "class A {\n  \u{E600} }",
                Some((2, 3)),
                r"illegal character: '\ude00'",
            ),
            (
                first.as_ref(),
                "\u{E03D}\u{E600}",
                Some((1, 1)),
                r"illegal character: '\ud83d'",
            ),
            (
                supplementary.as_ref(),
                "\u{F0600}",
                Some((1, 1)),
                r"illegal character: '\ude00'",
            ),
            (
                supplementary.as_ref(),
                "\u{E600}\u{F0600}",
                Some((1, 1)),
                r"illegal character: '\ue600'",
            ),
            (
                first.as_ref(),
                r"/* */ \ue600",
                Some((1, 7)),
                r"illegal character: '\ue600'",
            ),
            (
                first.as_ref(),
                "/* \u{E600} */ #",
                Some((1, 9)),
                "illegal character: '#'",
            ),
            (
                first.as_ref(),
                "class A { // \u{E600}",
                Some((1, 10)),
                "reached end of file while parsing",
            ),
            (
                first.as_ref(),
                "void f(int @X((int a) -> 1) ... c) { record R(enum a) { } }",
                None,
                "record components cannot have modifiers",
            ),
        ];
        for (view, text, place, message) in cases {
            let utf16 = Utf16 {
                view,
                ..Utf16::default()
            };
            let refused = Parsed::try_from(text.to_owned()).err();

            let located = refused.map(|refused| utf16.located(refused));

            assert_eq!(
                located,
                Some(Located {
                    line_column: place.map(|(line, column)| LineColumn { line, column }),
                    message: message.to_owned(),
                }),
                "{text:?}"
            );
        }
    }
}
