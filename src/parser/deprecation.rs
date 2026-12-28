use super::grammar::Input;
use crate::lexer::token::{TokenClass, TokenKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Deprecation {
    Deprecated,
    Undeprecated,
}

const BLANK: [char; 3] = [' ', '\t', '\u{c}'];

impl From<&str> for Deprecation {
    fn from(comment: &str) -> Self {
        let tagged = comment
            .trim_matches('/')
            .trim_matches('*')
            .split(['\r', '\n'])
            .filter_map(|line| {
                line.trim_start_matches(BLANK)
                    .trim_start_matches('*')
                    .trim_start_matches(BLANK)
                    .strip_prefix("@deprecated")
            })
            .any(|rest| {
                rest.chars()
                    .next()
                    .is_none_or(|next| BLANK.contains(&next) || next == '\u{1a}')
            });
        match tagged {
            true => Deprecation::Deprecated,
            false => Deprecation::Undeprecated,
        }
    }
}

impl From<&Input<'_>> for Deprecation {
    fn from(input: &Input<'_>) -> Self {
        let scanned = input.scan.scanned;
        let end = scanned
            .significant
            .get(input.pos)
            .map_or(scanned.tokens.len(), |&at| at);
        scanned.tokens[..end]
            .iter()
            .rev()
            .take_while(|token| matches!(token.kind.class(), TokenClass::Trivia))
            .filter(|token| token.kind == TokenKind::JavadocComment)
            .map(|token| Deprecation::from(scanned.text.decoded(token.start, token.end).as_str()))
            .find(|deprecation| *deprecation == Deprecation::Deprecated)
            .unwrap_or(Deprecation::Undeprecated)
    }
}

#[cfg(test)]
mod tests {
    use super::Deprecation;
    use crate::parser::grammar::Input;
    use crate::parser::literals::Overflow;
    use crate::parser::{Parser, Scanned};

    #[test]
    fn when_from_with_each_comment_then_returns_deprecated_if_a_line_starts_with_the_tag() {
        let cases = [
            ("/** @deprecated */", Deprecation::Deprecated),
            ("/**@deprecated*/", Deprecation::Deprecated),
            ("/** @deprecated**/", Deprecation::Deprecated),
            ("/** @deprecated a */", Deprecation::Deprecated),
            ("/** @deprecated\ta */", Deprecation::Deprecated),
            ("/** @deprecated\u{c}a */", Deprecation::Deprecated),
            ("/** @deprecated\u{1a}a */", Deprecation::Deprecated),
            ("/** @deprecated\na */", Deprecation::Deprecated),
            ("/** @deprecated\ra */", Deprecation::Deprecated),
            ("/**\t@deprecated */", Deprecation::Deprecated),
            ("/**\u{c}@deprecated */", Deprecation::Deprecated),
            ("/**\n * @deprecated\n */", Deprecation::Deprecated),
            ("/**\r * @deprecated\r */", Deprecation::Deprecated),
            ("/**\n@deprecated */", Deprecation::Deprecated),
            ("/**\n * a\n ** @deprecated a\n */", Deprecation::Deprecated),
            ("/** * @deprecated */", Deprecation::Deprecated),
            ("/** *\t@deprecated */", Deprecation::Deprecated),
            ("/** *\u{c}@deprecated */", Deprecation::Deprecated),
            ("/*** @deprecated */", Deprecation::Deprecated),
            ("/*** * @deprecated */", Deprecation::Deprecated),
            ("/** *@deprecated */", Deprecation::Deprecated),
            ("/** {@code\n @deprecated } */", Deprecation::Deprecated),
            ("/***/", Deprecation::Undeprecated),
            ("/** */", Deprecation::Undeprecated),
            ("/****/", Deprecation::Undeprecated),
            ("/** a @deprecated */", Deprecation::Undeprecated),
            ("/** @deprecatedX */", Deprecation::Undeprecated),
            ("/** @Deprecated */", Deprecation::Undeprecated),
            ("/** @deprecated. */", Deprecation::Undeprecated),
            ("/** @deprecated\u{b}a */", Deprecation::Undeprecated),
            ("/** @deprecated\u{a0}a */", Deprecation::Undeprecated),
            ("/**\u{b}@deprecated */", Deprecation::Undeprecated),
            ("/**\n * a @deprecated\n */", Deprecation::Undeprecated),
            ("/** * * @deprecated */", Deprecation::Undeprecated),
            ("/** @deprecated* */", Deprecation::Undeprecated),
            ("/** {@code @deprecated} */", Deprecation::Undeprecated),
            ("/** / @deprecated */", Deprecation::Undeprecated),
            ("/** @deprecated/ */", Deprecation::Undeprecated),
        ];
        for (comment, expected) in cases {
            assert_eq!(Deprecation::from(comment), expected, "{comment:?}");
        }
    }

    #[test]
    fn when_from_with_each_token_then_returns_deprecated_if_a_doc_comment_in_front_of_it_is() {
        let cases = [
            ("a /** @deprecated */ b", 1, Deprecation::Deprecated),
            ("a /** @deprecated */ b", 0, Deprecation::Undeprecated),
            ("a /** @deprecated */ b c", 2, Deprecation::Undeprecated),
            ("/** @deprecated */ a", 0, Deprecation::Deprecated),
            ("a /** @deprecated */", 1, Deprecation::Deprecated),
            (
                "a /** @deprecated */ /** d */ b",
                1,
                Deprecation::Deprecated,
            ),
            (
                "a /** d */ /** @deprecated */ b",
                1,
                Deprecation::Deprecated,
            ),
            (
                "a /** @deprecated */ /* c */ // c\n b",
                1,
                Deprecation::Deprecated,
            ),
            ("a /* @deprecated */ b", 1, Deprecation::Undeprecated),
            ("a /* * @deprecated */ b", 1, Deprecation::Undeprecated),
            ("a // @deprecated\n b", 1, Deprecation::Undeprecated),
            ("a /// @deprecated\n b", 1, Deprecation::Undeprecated),
            ("a /** d */ b", 1, Deprecation::Undeprecated),
            ("a b", 1, Deprecation::Undeprecated),
            ("a /** \\u0040deprecated */ b", 1, Deprecation::Deprecated),
            ("a /** d\\u000a@deprecated */ b", 1, Deprecation::Deprecated),
        ];
        for (source, pos, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let input = Input {
                scan: Parser::from(&scanned).scan,
                pos,
                severed: None,
                overflow: Overflow::Failing,
            };

            assert_eq!(Deprecation::from(&input), expected, "{source:?} {pos}");
        }
    }
}
