use super::identifier_table;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharClass {
    Start,
    Part,
    Other,
}

pub fn class(c: char) -> CharClass {
    let within = |table: &[(u32, u32)]| {
        table
            .binary_search_by(
                |&(low, high)| match (high < u32::from(c), low > u32::from(c)) {
                    (true, _) => std::cmp::Ordering::Less,
                    (false, true) => std::cmp::Ordering::Greater,
                    (false, false) => std::cmp::Ordering::Equal,
                },
            )
            .is_ok()
    };
    match c {
        'a'..='z' | 'A'..='Z' | '_' | '$' => CharClass::Start,
        '0'..='9' | '\0'..='\u{8}' | '\u{e}'..='\u{1b}' | '\u{7f}' => CharClass::Part,
        '\0'..='\u{7f}' => CharClass::Other,
        _ => match (
            within(identifier_table::START),
            within(identifier_table::PART),
        ) {
            (true, _) => CharClass::Start,
            (false, true) => CharClass::Part,
            (false, false) => CharClass::Other,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_class_with_characters_then_returns_their_java_identifier_class() {
        let cases = [
            ('a', CharClass::Start),
            ('$', CharClass::Start),
            ('_', CharClass::Start),
            ('7', CharClass::Part),
            ('\u{0}', CharClass::Part),
            (' ', CharClass::Other),
            ('(', CharClass::Other),
            ('a', CharClass::Start),
            ('z', CharClass::Start),
            ('A', CharClass::Start),
            ('Z', CharClass::Start),
            ('0', CharClass::Part),
            ('9', CharClass::Part),
            ('\u{8}', CharClass::Part),
            ('\u{9}', CharClass::Other),
            ('\u{d}', CharClass::Other),
            ('\u{e}', CharClass::Part),
            ('\u{1b}', CharClass::Part),
            ('\u{1c}', CharClass::Other),
            ('/', CharClass::Other),
            (':', CharClass::Other),
            ('@', CharClass::Other),
            ('[', CharClass::Other),
            ('`', CharClass::Other),
            ('{', CharClass::Other),
            ('\u{7e}', CharClass::Other),
            ('\u{7f}', CharClass::Part),
            ('\u{80}', CharClass::Part),
            ('\u{a0}', CharClass::Other),
            ('\u{aa}', CharClass::Start),
            ('\u{1d465}', CharClass::Start),
        ];
        for (c, expected) in cases {
            let classified = class(c);

            assert_eq!(classified, expected, "{c:?}");
        }
    }
}
