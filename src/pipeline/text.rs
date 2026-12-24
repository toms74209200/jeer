use std::borrow::Cow;
use std::char::DecodeUtf16Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Units(Vec<u16>);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Text {
    Paired(String),
    Unpaired(Units),
}

impl From<&str> for Text {
    fn from(text: &str) -> Self {
        Text::Paired(text.to_owned())
    }
}

impl From<Vec<u16>> for Text {
    fn from(units: Vec<u16>) -> Self {
        match String::from_utf16(&units) {
            Ok(paired) => Text::Paired(paired),
            Err(_unpaired) => Text::Unpaired(Units(units)),
        }
    }
}

impl Text {
    pub fn units(&self) -> Cow<'_, [u16]> {
        match self {
            Text::Paired(paired) => Cow::Owned(paired.encode_utf16().collect()),
            Text::Unpaired(Units(units)) => Cow::Borrowed(units),
        }
    }

    pub fn decoded<F>(&self, shown: F) -> Cow<'_, str>
    where
        F: FnMut(Result<char, DecodeUtf16Error>) -> Option<char>,
    {
        match self {
            Text::Paired(paired) => Cow::Borrowed(paired),
            Text::Unpaired(Units(units)) => Cow::Owned(
                char::decode_utf16(units.iter().copied())
                    .filter_map(shown)
                    .collect(),
            ),
        }
    }
}

impl std::fmt::Display for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.decoded(|decoded| Some(decoded.unwrap_or('?'))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_from_with_units_then_returns_a_string_or_the_units_holding_a_lone_surrogate() {
        let cases: [(Vec<u16>, Text); 6] = [
            (vec![], Text::Paired(String::new())),
            (
                vec![0x61, 0xD800, 0xDC00, 0xE000],
                Text::Paired("a\u{10000}\u{E000}".to_owned()),
            ),
            (
                vec![0x61, 0xD800],
                Text::Unpaired(Units(vec![0x61, 0xD800])),
            ),
            (
                vec![0xDC00, 0x61],
                Text::Unpaired(Units(vec![0xDC00, 0x61])),
            ),
            (
                vec![0xDC00, 0xD800],
                Text::Unpaired(Units(vec![0xDC00, 0xD800])),
            ),
            (
                vec![0xD800, 0xDC00, 0xD800],
                Text::Unpaired(Units(vec![0xD800, 0xDC00, 0xD800])),
            ),
        ];
        for (units, expected) in cases {
            let text = Text::from(units);

            assert_eq!(text, expected);
        }
    }

    #[test]
    fn when_from_with_a_str_then_returns_it_as_a_string() {
        let text = Text::from("a\u{10000}\r\n");

        assert_eq!(text, Text::Paired("a\u{10000}\r\n".to_owned()));
    }

    #[test]
    fn when_units_with_a_text_then_returns_its_utf16_units() {
        let cases: [(Text, &[u16]); 3] = [
            (Text::from(""), &[]),
            (
                Text::from("a\u{10000}\u{E000}"),
                &[0x61, 0xD800, 0xDC00, 0xE000],
            ),
            (
                Text::from(vec![0xDC00, 0x61, 0xD800, 0xDC00]),
                &[0xDC00, 0x61, 0xD800, 0xDC00],
            ),
        ];
        for (text, expected) in cases {
            let units = text.units();

            assert_eq!(&*units, expected);
        }
    }

    #[test]
    fn when_decoded_with_a_text_then_returns_its_characters_with_each_lone_surrogate_as_shown() {
        type Shown = fn(Result<char, DecodeUtf16Error>) -> Option<char>;
        let kept: Shown = Result::ok;
        let none: Shown = |_| None;
        let marked: Shown = |decoded| {
            Some(
                decoded.unwrap_or_else(|unpaired| match unpaired.unpaired_surrogate() {
                    0xD800 => '<',
                    _ => '>',
                }),
            )
        };
        let cases: [(Text, Shown, &str); 4] = [
            (Text::from("a\u{10000}"), none, "a\u{10000}"),
            (
                Text::from(vec![0x61, 0xDC00, 0xD800, 0xDC00, 0xD800]),
                kept,
                "a\u{10000}",
            ),
            (
                Text::from(vec![0x61, 0xDC00, 0xD800, 0xDC00, 0xD800]),
                marked,
                "a>\u{10000}<",
            ),
            (Text::from(vec![0x61, 0xDC00]), none, ""),
        ];
        for (text, shown, expected) in cases {
            let decoded = text.decoded(shown);

            assert_eq!(decoded, expected);
        }
    }

    #[test]
    fn when_to_string_with_a_text_then_returns_each_unpaired_surrogate_as_a_question_mark() {
        let cases: [(Vec<u16>, &str); 4] = [
            ("a\u{E000}".encode_utf16().collect(), "a\u{E000}"),
            (vec![0x61, 0xD800, 0x62], "a?b"),
            (vec![0xDC00, 0xD800], "??"),
            ("\u{10000}".encode_utf16().collect(), "\u{10000}"),
        ];
        for (units, expected) in cases {
            let text = Text::from(units);

            let written = text.to_string();

            assert_eq!(written, expected);
        }
    }
}
