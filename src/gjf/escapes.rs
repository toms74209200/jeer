use std::borrow::Cow;

use crate::lexer::unicode_escapes::Translated;

pub fn decoded<'s>(text: &'s str, position: usize, translated: &Translated) -> Cow<'s, str> {
    match text.as_bytes().contains(&b'\\') {
        true => Cow::Owned(translated.decoded(position, position + text.len())),
        false => Cow::Borrowed(text),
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
}
