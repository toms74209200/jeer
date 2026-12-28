use super::identifier_table;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharClass {
    Start,
    Part,
    Ignorable,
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
        '0'..='9' => CharClass::Part,
        '\0'..='\u{8}' | '\u{e}'..='\u{1b}' | '\u{7f}' => CharClass::Ignorable,
        '\0'..='\u{7f}' => CharClass::Other,
        _ if within(identifier_table::START) => CharClass::Start,
        _ if within(identifier_table::IGNORABLE) => CharClass::Ignorable,
        _ if within(identifier_table::PART) => CharClass::Part,
        _ => CharClass::Other,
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
            ('\u{0}', CharClass::Ignorable),
            (' ', CharClass::Other),
            ('(', CharClass::Other),
            ('z', CharClass::Start),
            ('A', CharClass::Start),
            ('Z', CharClass::Start),
            ('0', CharClass::Part),
            ('9', CharClass::Part),
            ('\u{8}', CharClass::Ignorable),
            ('\u{9}', CharClass::Other),
            ('\u{d}', CharClass::Other),
            ('\u{e}', CharClass::Ignorable),
            ('\u{1b}', CharClass::Ignorable),
            ('\u{1c}', CharClass::Other),
            ('/', CharClass::Other),
            (':', CharClass::Other),
            ('@', CharClass::Other),
            ('[', CharClass::Other),
            ('`', CharClass::Other),
            ('{', CharClass::Other),
            ('\u{7e}', CharClass::Other),
            ('\u{7f}', CharClass::Ignorable),
            ('\u{80}', CharClass::Ignorable),
            ('\u{9f}', CharClass::Ignorable),
            ('\u{ad}', CharClass::Ignorable),
            ('\u{600}', CharClass::Ignorable),
            ('\u{605}', CharClass::Ignorable),
            ('\u{61c}', CharClass::Ignorable),
            ('\u{6dd}', CharClass::Ignorable),
            ('\u{70f}', CharClass::Ignorable),
            ('\u{890}', CharClass::Ignorable),
            ('\u{891}', CharClass::Ignorable),
            ('\u{8e2}', CharClass::Ignorable),
            ('\u{180e}', CharClass::Ignorable),
            ('\u{200b}', CharClass::Ignorable),
            ('\u{200f}', CharClass::Ignorable),
            ('\u{202a}', CharClass::Ignorable),
            ('\u{202e}', CharClass::Ignorable),
            ('\u{2060}', CharClass::Ignorable),
            ('\u{2064}', CharClass::Ignorable),
            ('\u{2066}', CharClass::Ignorable),
            ('\u{206f}', CharClass::Ignorable),
            ('\u{feff}', CharClass::Ignorable),
            ('\u{fff9}', CharClass::Ignorable),
            ('\u{fffb}', CharClass::Ignorable),
            ('\u{660}', CharClass::Part),
            ('\u{301}', CharClass::Part),
            ('\u{2065}', CharClass::Other),
            ('\u{e0001}', CharClass::Part),
            ('\u{1d173}', CharClass::Part),
            ('\u{110bd}', CharClass::Part),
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
