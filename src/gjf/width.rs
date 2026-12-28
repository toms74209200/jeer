#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extent {
    Line(usize),
    Lines { first: usize, last: usize },
}

pub fn extent(text: &str) -> Extent {
    let bytes = text.as_bytes();
    let line_break = |byte: &u8| matches!(byte, b'\n' | b'\r');
    let units = |line: &str| -> usize { line.chars().map(char::len_utf16).sum() };
    if bytes.iter().all(|byte| matches!(byte, b' '..=b'~')) {
        return Extent::Line(text.len());
    }
    match bytes.iter().position(line_break) {
        None => Extent::Line(units(text)),
        Some(index) => {
            let first_break = match bytes[index..].starts_with(b"\r\n") {
                true => 2,
                false => 1,
            };
            let last_line = bytes.iter().rev().take_while(|byte| !line_break(byte));
            Extent::Lines {
                first: units(&text[..index]) + first_break,
                last: units(&text[text.len() - last_line.count()..]),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_extent_with_a_text_then_returns_the_utf16_widths_of_its_first_and_last_lines() {
        let line = Extent::Line;
        let lines = |first, last| Extent::Lines { first, last };
        let cases = [
            ("", line(0)),
            ("ab", line(2)),
            ("\u{7f}\u{80}\u{7ff}\u{800}\u{ffff}", line(5)),
            ("\u{10000}", line(2)),
            ("a\u{10ffff}\u{e9}", line(4)),
            ("\n", lines(1, 0)),
            ("\r", lines(1, 0)),
            ("\r\n", lines(2, 0)),
            ("a\nb", lines(2, 1)),
            ("a\rb", lines(2, 1)),
            ("a\r\nb", lines(3, 1)),
            ("a\n\rb", lines(2, 1)),
            ("\r\r\n", lines(1, 0)),
            ("ab\r", lines(3, 0)),
            ("ab\r\n", lines(4, 0)),
            ("\ncd", lines(1, 2)),
            ("a\rbc\ndef\r\nghij", lines(2, 4)),
            ("\u{1f600}\r\n\u{e9}", lines(4, 1)),
            ("\u{e9}\n\u{1f600}\u{1f600}", lines(2, 4)),
            ("\u{3042}\u{ffff}\r\u{3042}\u{10000}\r", lines(3, 0)),
            ("\u{85}\u{2028}x", line(3)),
        ];
        for (text, expected) in cases {
            let extent = extent(text);

            assert_eq!(extent, expected, "{text:?}");
        }
    }

    #[test]
    fn when_extent_with_any_text_of_one_line_then_returns_the_count_of_its_utf16_encoding() {
        let alphabet = [
            'a',
            ' ',
            '\u{7f}',
            '\u{80}',
            '\u{e9}',
            '\u{3042}',
            '\u{ffff}',
            '\u{10000}',
            '\u{1f600}',
        ];
        let texts = (0..500u64).map(|seed| {
            let step = |state: &u64| {
                Some(
                    state
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407),
                )
            };
            std::iter::successors(Some(seed), step)
                .skip(1)
                .take(usize::try_from(seed % 9).unwrap_or_default())
                .map(|state| {
                    alphabet[usize::try_from(state >> 33).unwrap_or_default() % alphabet.len()]
                })
                .collect::<String>()
        });
        for text in texts {
            let extent = extent(&text);

            assert_eq!(
                extent,
                Extent::Line(text.encode_utf16().count()),
                "{text:?}"
            );
        }
    }
}
