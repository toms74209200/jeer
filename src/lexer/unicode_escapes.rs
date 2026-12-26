#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translated {
    pub(super) text: String,
    escapes: Vec<Escape>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Escape {
    source_start: usize,
    source_end: usize,
    decoded_end: usize,
}

impl Translated {
    pub fn decoded(&self, start: usize, end: usize) -> String {
        let [from, to] = [start, end].map(|offset| {
            let later = self
                .escapes
                .partition_point(|escape| escape.source_end <= offset);
            let earlier = later
                .checked_sub(1)
                .and_then(|index| self.escapes.get(index));
            match (earlier, self.escapes.get(later)) {
                (_, Some(inside)) if inside.source_start < offset => inside.decoded_end,
                (Some(escape), _) => escape.decoded_end + (offset - escape.source_end),
                (None, _) => offset,
            }
        });
        self.text.get(from..to).unwrap_or_default().to_owned()
    }

    pub(super) fn offset(&self, decoded: usize) -> usize {
        match self
            .escapes
            .partition_point(|escape| escape.decoded_end <= decoded)
            .checked_sub(1)
            .and_then(|index| self.escapes.get(index))
        {
            Some(escape) => escape.source_end + (decoded - escape.decoded_end),
            None => decoded,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Malformed {
    pub(super) before: Translated,
    pub(super) offset: usize,
}

enum Backslash {
    Raw,
    Malformed(usize),
    Unit(u32, usize),
}

fn backslash(source: &str, position: usize) -> Backslash {
    let us = source
        .bytes()
        .skip(position + 1)
        .take_while(|&b| b == b'u')
        .count();
    let digits = position + 1 + us;
    let unit = source
        .get(digits..digits + 4)
        .filter(|d| d.bytes().all(|b| b.is_ascii_hexdigit()))
        .and_then(|d| u32::from_str_radix(d, 16).ok());
    match (us, unit) {
        (0, _) => Backslash::Raw,
        (_, None) => Backslash::Malformed(
            digits
                + source
                    .bytes()
                    .skip(digits)
                    .take_while(u8::is_ascii_hexdigit)
                    .count(),
        ),
        (_, Some(unit)) => Backslash::Unit(unit, digits + 4),
    }
}

struct Unescaping {
    text: String,
    escapes: Vec<Escape>,
    copied: usize,
    resume: usize,
    unpaired: Option<usize>,
}

pub fn translate(source: &str) -> Result<Translated, Malformed> {
    let start = Unescaping {
        text: String::with_capacity(source.len()),
        escapes: Vec::new(),
        copied: 0,
        resume: 0,
        unpaired: None,
    };
    let unescaped = source
        .match_indices('\\')
        .try_fold(start, |unescaping, (position, _)| {
            match (position >= unescaping.resume).then(|| backslash(source, position)) {
                None => Ok(unescaping),
                Some(Backslash::Raw) => Ok(Unescaping {
                    resume: match unescaping.unpaired {
                        Some(second) if second == position => position + 1,
                        Some(_) | None => position + 2,
                    },
                    ..unescaping
                }),
                Some(Backslash::Malformed(offset)) => Err(Malformed {
                    before: Translated {
                        text: unescaping.text + &source[unescaping.copied..position],
                        escapes: unescaping.escapes,
                    },
                    offset,
                }),
                Some(Backslash::Unit(unit, end)) => {
                    let low = source[end..]
                        .starts_with('\\')
                        .then(|| backslash(source, end));
                    let (scalar, end) = match (unit, low) {
                        (0xD800..=0xDBFF, Some(Backslash::Unit(low @ 0xDC00..=0xDFFF, end))) => {
                            (0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00), end)
                        }
                        _ => (unit, end),
                    };
                    let c = char::from_u32(scalar).unwrap_or('\u{fffd}');
                    let text = unescaping.text
                        + &source[unescaping.copied..position]
                        + c.encode_utf8(&mut [0; 4]);
                    let mut escapes = unescaping.escapes;
                    escapes.push(Escape {
                        source_start: position,
                        source_end: end,
                        decoded_end: text.len(),
                    });
                    Ok(Unescaping {
                        text,
                        escapes,
                        copied: end,
                        resume: end,
                        unpaired: (unit == 0x5c && unescaping.unpaired != Some(position))
                            .then_some(end),
                    })
                }
            }
        })?;
    Ok(Translated {
        text: unescaped.text + &source[unescaped.copied..],
        escapes: unescaped.escapes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_translate_with_unicode_escapes_then_returns_the_chars_with_their_source_offsets() {
        let cases: [(&str, &str, &[usize]); 26] = [
            ("ab", "ab", &[0, 1, 2]),
            ("\\u0041b", "Ab", &[0, 6, 7]),
            (
                "\\u0041\\\\u0041",
                "A\\\\u0041",
                &[0, 6, 7, 8, 9, 10, 11, 12, 13],
            ),
            ("\\uuu0041", "A", &[0, 8]),
            ("\\\\u0041", "\\\\u0041", &[0, 1, 2, 3, 4, 5, 6, 7]),
            ("\\\\\\u0041", "\\\\A", &[0, 1, 2, 8]),
            ("\\u005c\\u0041", "\\A", &[0, 6, 12]),
            ("\\uD83D\\uDE00x", "\u{1F600}x", &[0, 12, 13]),
            ("\\uD83D\\uuDE00", "\u{1F600}", &[0, 13]),
            ("\\uD83D\\u0041", "\u{fffd}A", &[0, 6, 12]),
            ("\\uD83Dx\\uDE00", "\u{fffd}x\u{fffd}", &[0, 6, 7, 13]),
            ("\\uDE00\\uD83D", "\u{fffd}\u{fffd}", &[0, 6, 12]),
            ("\\uD83D\\n", "\u{fffd}\\n", &[0, 6, 7, 8]),
            ("\\uD7FF\\uDC00", "\u{d7ff}\u{fffd}", &[0, 6, 12]),
            ("\\uDBFF\\uDFFF", "\u{10ffff}", &[0, 12]),
            ("\\uD800\\uDC00", "\u{10000}", &[0, 12]),
            ("\\uD83D\\uE000", "\u{fffd}\u{e000}", &[0, 6, 12]),
            ("\\uD83D\\uDBFF", "\u{fffd}\u{fffd}", &[0, 6, 12]),
            ("a\\", "a\\", &[0, 1, 2]),
            ("\\u005c\\\\u0041", "\\\\A", &[0, 6, 7, 13]),
            ("\\u005c\\u005c\\u0041", "\\\\A", &[0, 6, 12, 18]),
            (
                "\\u005c\\u005c\\\\u0041",
                "\\\\\\\\u0041",
                &[0, 6, 12, 13, 14, 15, 16, 17, 18, 19],
            ),
            (
                "\\u005c\\\\\\u0041",
                "\\\\\\\\u0041",
                &[0, 6, 7, 8, 9, 10, 11, 12, 13, 14],
            ),
            (
                "\\u005ca\\\\u0041",
                "\\a\\\\u0041",
                &[0, 6, 7, 8, 9, 10, 11, 12, 13, 14],
            ),
            (
                "\\\\\\\\u0041",
                "\\\\\\\\u0041",
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
            ),
            ("é\\u00e9é\\u0041b", "éééAb", &[0, 2, 8, 10, 16, 17]),
        ];
        for (source, chars, offsets) in cases {
            let translated = translate(source).map(|t| {
                let offsets = t
                    .text
                    .char_indices()
                    .map(|(index, _)| index)
                    .chain([t.text.len()])
                    .map(|index| t.offset(index))
                    .collect::<Vec<usize>>();
                (t.text, offsets)
            });

            assert_eq!(
                translated,
                Ok((chars.to_owned(), offsets.to_vec())),
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_decoded_with_source_offsets_then_returns_the_text_they_span() {
        let source = "é\\u0041b\\u003e\\u003ec";
        let cases = [
            (0, 2, "é"),
            (0, 8, "éA"),
            (2, 8, "A"),
            (2, 9, "Ab"),
            (8, 9, "b"),
            (9, 15, ">"),
            (9, 10, ">"),
            (10, 21, ">"),
            (10, 11, ""),
            (15, 21, ">"),
            (15, 22, ">c"),
            (21, 22, "c"),
            (0, 22, "éAb>>c"),
            (22, 22, ""),
            (9, 8, ""),
            (22, 23, ""),
        ];
        for (start, end, expected) in cases {
            let decoded = translate(source).map(|t| t.decoded(start, end));

            assert_eq!(decoded, Ok(expected.to_owned()), "{start}..{end}");
        }
    }

    #[test]
    fn when_decoded_with_no_escape_then_returns_the_source_between_the_offsets() {
        let source = "int é = 1;";
        let cases = [(0, 3, "int"), (4, 6, "é"), (4, 11, "é = 1;"), (6, 4, "")];
        for (start, end, expected) in cases {
            let decoded = translate(source).map(|t| t.decoded(start, end));

            assert_eq!(decoded, Ok(expected.to_owned()), "{start}..{end}");
        }
    }

    #[test]
    fn when_translate_with_non_ascii_text_then_returns_byte_offsets() {
        let source = "é\\u00e9";

        let translated = translate(source).map(|t| {
            let offsets = [0, 2, 4].map(|index| t.offset(index));
            (t.text, offsets)
        });

        assert_eq!(translated, Ok(("éé".to_owned(), [0, 2, 8])));
    }

    #[test]
    fn when_translate_with_a_lone_surrogate_then_returns_a_replacement_char() {
        let source = "\\uD800a";

        let translated = translate(source).map(|t| t.text);

        assert_eq!(translated, Ok("\u{fffd}a".to_owned()));
    }

    #[test]
    fn when_translate_with_a_malformed_escape_then_returns_the_text_before_it_with_the_offset_after_its_digits()
     {
        let cases = [
            ("a\\u12", "a", 5),
            ("\\uXYZW", "", 2),
            ("\\uu12g4", "", 5),
            ("\\u+123", "", 2),
            ("\\u00é", "", 4),
            ("\\u123g", "", 5),
            ("\\u", "", 2),
            ("\\uD83D\\uDE0", "\u{fffd}", 11),
            ("\\\\\\u", "\\\\", 4),
            ("é\\u0041b\\u1", "éAb", 12),
        ];
        for (source, before, offset) in cases {
            let malformed = translate(source)
                .err()
                .map(|malformed| (malformed.before.text, malformed.offset));

            assert_eq!(malformed, Some((before.to_owned(), offset)), "{source:?}");
        }
    }
}
