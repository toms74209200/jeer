use super::scan;

pub fn string_value(literal: &[char]) -> String {
    let raw: Vec<char> = match literal {
        ['"', '"', '"', body @ .., '"', '"', '"'] => {
            let normalized: String = body
                .iter()
                .enumerate()
                .filter_map(|(index, &c)| match (c, body.get(index + 1)) {
                    ('\r', Some('\n')) => None,
                    ('\r', _) => Some('\n'),
                    (c, _) => Some(c),
                })
                .collect();
            let content: String = normalized
                .chars()
                .skip_while(|&c| c != '\n')
                .skip(1)
                .collect();
            strip_indent(&content).chars().collect()
        }
        [_, body @ .., _] => body.to_vec(),
        _ => Vec::new(),
    };
    std::iter::successors(Some((None, 0)), |&(_, index)| {
        raw.get(index).map(|&c| match c {
            '\\' => scan::escape_value(&raw, index),
            c => (Some(c), index + 1),
        })
    })
    .filter_map(|(c, _)| c)
    .collect()
}

fn strip_indent(text: &str) -> String {
    let is_whitespace = |c: &char| {
        matches!(
            c,
            '\t'..='\r'
                | '\u{1c}'..='\u{1f}'
                | ' '
                | '\u{1680}'
                | '\u{2000}'..='\u{2006}'
                | '\u{2008}'..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{205f}'
                | '\u{3000}'
        )
    };
    let lines: Vec<Vec<char>> = text
        .split_terminator('\n')
        .map(|line| line.chars().collect())
        .collect();
    let leading = |line: &[char]| line.iter().take_while(|c| is_whitespace(c)).count();
    let (outdent, terminator) = match text.ends_with('\n') {
        true => (0, "\n"),
        false => (
            lines
                .iter()
                .filter(|line| leading(line) != line.len())
                .map(|line| leading(line))
                .chain(
                    lines
                        .last()
                        .filter(|line| leading(line) == line.len())
                        .map(Vec::len),
                )
                .min()
                .unwrap_or(0),
            "",
        ),
    };
    let stripped: Vec<String> = lines
        .iter()
        .map(|line| {
            let first = leading(line);
            let last = line.len() - line.iter().rev().take_while(|c| is_whitespace(c)).count();
            match first > last {
                true => String::new(),
                false => line[outdent.min(first)..last].iter().collect(),
            }
        })
        .collect();
    stripped.join("\n") + terminator
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_string_value_with_escapes_then_returns_the_decoded_value() {
        let cases = [
            (r#""a""#, "a"),
            (r#""\45d""#, "%d"),
            (r#""\101\7\377x""#, "A\u{7}\u{ff}x"),
            (r#""\b\s\t\n\f\r\"\'\\""#, "\u{8} \t\n\u{c}\r\"'\\"),
            ("\"\\\"", "\\"),
        ];
        for (literal, expected) in cases {
            let chars: Vec<char> = literal.chars().collect();

            let value = string_value(&chars);

            assert_eq!(value, expected, "{literal}");
        }
    }

    #[test]
    fn when_string_value_with_fewer_than_two_characters_then_returns_an_empty_value() {
        let chars = ['"'];

        let value = string_value(&chars);

        assert_eq!(value, "");
    }

    #[test]
    fn when_string_value_with_a_text_block_then_returns_its_stripped_and_translated_value() {
        let cases = [
            ("\"\"\"\n    a\n      b\n    \"\"\"", "a\n  b\n"),
            ("\"\"\"\n    a\n  \"\"\"", "  a\n"),
            ("\"\"\"\n    a\n    b\"\"\"", "a\nb"),
            ("\"\"\"\n    a\n\"\"\"", "    a\n"),
            ("\"\"\"  \n  a\"\"\"", "a"),
            ("\"\"\"\n\"\"\"", ""),
            ("\"\"\"\n  a   \n  \"\"\"", "a\n"),
            ("\"\"\"\n  a\n     \n  b\"\"\"", "a\n\nb"),
            ("\"\"\"\r\n  a\r\n  b\r\n  \"\"\"", "a\nb\n"),
            ("\"\"\"\r  a\r  \"\"\"", "a\n"),
            ("\"\"\"\n  a \\\n  b\"\"\"", "a b"),
            ("\"\"\"\r\n  a\\\r\n  b\"\"\"", "ab"),
            ("\"\"\"\r  a\\\r  b\"\"\"", "ab"),
            ("\"\"\"\n  a\\s  \n  \"\"\"", "a \n"),
            ("\"\"\"\n  \\45d\n  \"\"\"", "%d\n"),
            ("\"\"\"\n  a\\n  b\n  \"\"\"", "a\n  b\n"),
            ("\"\"\"\n\u{3000}a\n\u{3000}b\"\"\"", "a\nb"),
            ("\"\"\"\n\u{1c}a\n\u{1c}b\"\"\"", "a\nb"),
            ("\"\"\"\n\u{a0}a\n  b\"\"\"", "\u{a0}a\n  b"),
            ("\"\"\"\n\u{2007}a\n  b\"\"\"", "\u{2007}a\n  b"),
        ];
        for (literal, expected) in cases {
            let chars: Vec<char> = literal.chars().collect();

            let value = string_value(&chars);

            assert_eq!(value, expected, "{literal:?}");
        }
    }
}
