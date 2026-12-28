use std::borrow::Cow;

use super::Scanned;
use crate::lexer::identifier::{self, CharClass};
use crate::lexer::token::Token;
use crate::lexer::unicode_escapes::Translated;

#[derive(Clone, Copy)]
pub(super) struct Spelling<'a>(pub(super) Token, pub(super) &'a Scanned);

impl<'a> From<Spelling<'a>> for Cow<'a, str> {
    fn from(Spelling(token, scanned): Spelling<'a>) -> Self {
        let written = &scanned.source[token.start..token.end];
        let plain = |byte| matches!(byte, b'!'..=b'[' | b']'..=b'~');
        match written.bytes().all(plain) {
            true => Cow::Borrowed(written),
            false => Cow::Owned(name(token.start, token.end, &scanned.text)),
        }
    }
}

impl PartialEq<&str> for Spelling<'_> {
    #[inline(always)]
    fn eq(&self, held: &&str) -> bool {
        let Spelling(token, scanned) = *self;
        let written = &scanned.source[token.start..token.end];
        let differing = written
            .bytes()
            .zip(held.bytes())
            .find(|(written, held)| written != held);
        let next = match differing {
            Some((written, _)) => Some(written),
            None => written.as_bytes().get(held.len()).copied(),
        };
        match next {
            None => written.len() == held.len(),
            Some(b'!'..=b'[' | b']'..=b'~') => false,
            Some(_) => names(token.start, token.end, &scanned.text, held),
        }
    }
}

#[inline(never)]
fn names(start: usize, end: usize, text: &Translated, held: &str) -> bool {
    let name = name(start, end, text);
    name == held
}

pub(super) fn name(start: usize, end: usize, text: &Translated) -> String {
    let mut name = text.decoded(start, end);
    name.retain(|c| identifier::class(c) != CharClass::Ignorable);
    name
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::token::TokenKind;
    use crate::lexer::unicode_escapes::translate;

    const NAMES: [(&str, usize, &str); 14] = [
        ("var", 0, "var"),
        ("a var", 2, "var"),
        ("A$_9z", 0, "A$_9z"),
        ("va\u{ad}r", 0, "var"),
        ("var\u{1a}", 0, "var"),
        ("var\u{ad}\u{feff}", 0, "var"),
        ("x \\u0076ar", 2, "var"),
        ("va\\uu0072", 0, "var"),
        ("var\\u00ad", 0, "var"),
        ("va\u{301}r", 0, "va\u{301}r"),
        ("v\u{e1}r", 0, "v\u{e1}r"),
        ("v\\u00e1r", 0, "v\u{e1}r"),
        ("varr\u{ad}", 0, "varr"),
        ("", 0, ""),
    ];

    #[test]
    fn when_name_with_each_spelling_then_returns_it_decoded_without_the_characters_javac_drops() {
        for (source, start, held) in NAMES {
            let translated = translate(source);

            let name = translated.map(|text| name(start, source.len(), &text));

            assert_eq!(name.as_deref(), Ok(held), "{source:?}");
        }
    }

    #[test]
    fn when_from_with_each_spelling_then_returns_the_name_borrowed_if_it_is_written_so() {
        let cases = [
            ("A$_9z", Cow::Borrowed("A$_9z")),
            ("E\u{ad}", Cow::Owned("E".to_owned())),
            ("\\u0045", Cow::Owned("E".to_owned())),
            ("\u{e9}", Cow::Owned("\u{e9}".to_owned())),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let token = Token {
                kind: TokenKind::Identifier,
                start: 0,
                end: source.len(),
            };
            let spelling = Spelling(token, &scanned);

            let held = Cow::from(spelling);

            assert_eq!(
                (&*held, matches!(held, Cow::Borrowed(_))),
                (&*expected, matches!(expected, Cow::Borrowed(_))),
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_eq_with_a_word_then_returns_whether_javac_s_name_is_that_word() {
        let words = [
            "var",
            "va",
            "vars",
            "varr",
            "var\u{ad}",
            "yield",
            "A$_9z",
            "v\u{e1}r",
            "va\u{301}r",
            "",
        ];
        for (source, start, held) in NAMES {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let token = Token {
                kind: TokenKind::Identifier,
                start,
                end: source.len(),
            };
            let spelling = Spelling(token, &scanned);

            let equal: Vec<&str> = words.into_iter().filter(|word| spelling == *word).collect();

            assert_eq!(equal, [held], "{source:?}");
        }
    }
}
