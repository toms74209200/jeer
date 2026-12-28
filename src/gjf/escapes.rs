use std::borrow::Cow;

use crate::lexer::identifier::{self, CharClass};
use crate::lexer::unicode_escapes::Translated;

pub fn decoded<'s>(text: &'s str, position: usize, translated: &Translated) -> Cow<'s, str> {
    match text.as_bytes().contains(&b'\\') {
        true => Cow::Owned(translated.decoded(position, position + text.len())),
        false => Cow::Borrowed(text),
    }
}

pub fn name<'s>(text: &'s str, position: usize, translated: &Translated) -> Cow<'s, str> {
    match text
        .bytes()
        .all(|byte| matches!(byte, b'_'..=b'z' | b'$'..=b'Z'))
    {
        true => Cow::Borrowed(text),
        false => {
            Cow::Owned(visible(&translated.decoded(position, position + text.len())).into_owned())
        }
    }
}

pub fn visible(decoded: &str) -> Cow<'_, str> {
    let ignorable = |c: char| identifier::class(c) == CharClass::Ignorable;
    match decoded.chars().any(ignorable) {
        true => Cow::Owned(decoded.replace(ignorable, "")),
        false => Cow::Borrowed(decoded),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::unicode_escapes::translate;

    #[test]
    fn when_decoded_with_a_token_text_then_returns_it_borrowed_unless_it_has_a_backslash() {
        let cases = [
            ("int class;", 4, 9, Cow::Borrowed("class")),
            ("int cl\\u0061ss;", 4, 14, Cow::Owned("class".to_owned())),
            ("a \\u003b", 2, 8, Cow::Owned(";".to_owned())),
            ("x = \"\\n\";", 4, 8, Cow::Owned("\"\\n\"".to_owned())),
            (
                "\u{e9}\\u00e9 \u{e9}t\u{e9}",
                9,
                14,
                Cow::Borrowed("\u{e9}t\u{e9}"),
            ),
        ];
        for (source, start, end, expected) in cases {
            let translated = translate(source);

            let decoded = translated
                .as_ref()
                .map(|translated| decoded(&source[start..end], start, translated));

            assert_eq!(
                decoded
                    .as_ref()
                    .map(|decoded| (&**decoded, matches!(decoded, Cow::Borrowed(_)))),
                Ok((&*expected, matches!(expected, Cow::Borrowed(_)))),
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_name_with_a_word_then_returns_it_decoded_without_its_ignorable_characters() {
        let cases = [
            ("int class;", 4, 9, Cow::Borrowed("class")),
            ("a$Z_z09 x", 0, 7, Cow::Borrowed("a$Z_z09")),
            ("int cl\\u0061ss;", 4, 14, Cow::Owned("class".to_owned())),
            ("int cl\\u00adass;", 4, 15, Cow::Owned("class".to_owned())),
            ("int cl\u{ad}ass;", 4, 11, Cow::Owned("class".to_owned())),
            (
                "int \\u0061\u{1a}\\ufeffb\u{200b};",
                4,
                21,
                Cow::Owned("ab".to_owned()),
            ),
            ("x1\u{ad}2;", 0, 5, Cow::Owned("x12".to_owned())),
            (
                "\u{540d}\u{ad}\u{524d} x",
                0,
                8,
                Cow::Owned("\u{540d}\u{524d}".to_owned()),
            ),
        ];
        for (source, start, end, expected) in cases {
            let translated = translate(source);

            let name = translated
                .as_ref()
                .map(|translated| name(&source[start..end], start, translated));

            assert_eq!(
                name.as_ref()
                    .map(|name| (&**name, matches!(name, Cow::Borrowed(_)))),
                Ok((&*expected, matches!(expected, Cow::Borrowed(_)))),
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_visible_with_a_decoded_name_then_returns_it_borrowed_unless_it_has_ignorable_characters()
     {
        let cases = [
            ("Bc", Cow::Borrowed("Bc")),
            ("\u{540d}\u{301}9", Cow::Borrowed("\u{540d}\u{301}9")),
            ("B\u{e0001}", Cow::Borrowed("B\u{e0001}")),
            ("B\u{ad}", Cow::Owned("B".to_owned())),
            ("B\u{1a}c\u{feff}\0", Cow::Owned("Bc".to_owned())),
        ];
        for (decoded, expected) in cases {
            let visible = visible(decoded);

            assert_eq!(
                (&*visible, matches!(visible, Cow::Borrowed(_))),
                (&*expected, matches!(expected, Cow::Borrowed(_))),
                "{decoded:?}"
            );
        }
    }
}
