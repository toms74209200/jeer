use std::cell::RefCell;

use crate::pipeline::{Text, View};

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
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
