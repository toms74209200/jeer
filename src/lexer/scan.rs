use super::identifier::{self, CharClass};
use super::token::{LexErrorKind, Punct, TokenKind};

type Scanned = Result<(TokenKind, usize), Fault>;

pub struct Fault {
    pub kind: LexErrorKind,
    pub at: usize,
    pub read: usize,
}

pub fn next_token(text: &str, start: usize, first: char) -> Scanned {
    let bytes = text.as_bytes();
    let at = |i: usize| bytes.get(i).copied();
    match first {
        ' ' | '\t' | '\u{c}' => {
            let end = (start..bytes.len())
                .find(|&i| !matches!(bytes[i], b' ' | b'\t' | b'\x0c'))
                .unwrap_or(bytes.len());
            Ok((TokenKind::Whitespace, end))
        }
        '\n' => Ok((TokenKind::Newline, start + 1)),
        '\r' if at(start + 1) == Some(b'\n') => Ok((TokenKind::Newline, start + 2)),
        '\r' => Ok((TokenKind::Newline, start + 1)),
        '\u{1a}' if start + 1 == bytes.len() => Ok((TokenKind::Whitespace, start + 1)),
        '/' if at(start + 1) == Some(b'/') => {
            let end = (start..bytes.len())
                .find(|&i| matches!(bytes[i], b'\n' | b'\r'))
                .unwrap_or(bytes.len());
            Ok((TokenKind::LineComment, end))
        }
        '/' if at(start + 1) == Some(b'*') => {
            let close = text[start + 2..]
                .match_indices('*')
                .map(|(index, _)| start + 2 + index)
                .find(|&star| at(star + 1) == Some(b'/'))
                .ok_or(Fault {
                    kind: LexErrorKind::UnterminatedComment,
                    at: start,
                    read: bytes.len(),
                })?;
            let javadoc = at(start + 2) == Some(b'*') && close > start + 2;
            let kind = if javadoc {
                TokenKind::JavadocComment
            } else {
                TokenKind::BlockComment
            };
            Ok((kind, close + 2))
        }
        '"' if at(start + 1) == Some(b'"') && at(start + 2) == Some(b'"') => {
            text_block(bytes, start)
        }
        '"' => string(bytes, start),
        '\'' => {
            let content = start + 1;
            let fault = |kind, read| Fault {
                kind,
                at: start,
                read,
            };
            let content_end = match text[content..].chars().next() {
                Some('\'') => Err(fault(LexErrorKind::EmptyChar, content + 1)),
                Some('\n' | '\r') => Err(fault(LexErrorKind::LineEndInChar, content)),
                Some('\\') => escape(bytes, content),
                Some(c) if c.len_utf16() == 2 => {
                    Err(fault(LexErrorKind::SurrogatePairInChar, content))
                }
                Some(c) => Ok(content + c.len_utf8()),
                None => Ok(content),
            }?;
            match at(content_end) {
                Some(b'\'') => Ok((TokenKind::CharLiteral, content_end + 1)),
                _ => Err(fault(LexErrorKind::UnterminatedChar, content_end)),
            }
        }
        '0'..='9' => number(bytes, start),
        '.' if at(start + 1).is_some_and(|b| b.is_ascii_digit()) => number(bytes, start),
        c if identifier::class(c) == CharClass::Start => {
            let rest = &text[start..];
            let interrupted = rest
                .char_indices()
                .map(|(index, c)| (index, identifier::class(c)))
                .find(|(_, class)| matches!(class, CharClass::Ignorable | CharClass::Other));
            match interrupted {
                Some((index, CharClass::Ignorable)) => {
                    let length = rest[index..]
                        .char_indices()
                        .find(|&(_, c)| identifier::class(c) == CharClass::Other)
                        .map_or(rest.len(), |(behind, _)| index + behind);
                    let name: String = rest[..length]
                        .chars()
                        .filter(|&c| identifier::class(c) != CharClass::Ignorable)
                        .collect();
                    Ok((TokenKind::word(&name), start + length))
                }
                Some((length, _)) => Ok((TokenKind::word(&rest[..length]), start + length)),
                None => Ok((TokenKind::word(rest), text.len())),
            }
        }
        illegal => Punct::leading(&bytes[start..])
            .map(|(punct, length)| (TokenKind::Punct(punct), start + length))
            .ok_or(Fault {
                kind: LexErrorKind::IllegalCharacter(illegal),
                at: start,
                read: start,
            }),
    }
}

pub fn escape_value<U: Copy + Into<char>>(units: &[U], backslash: usize) -> (Option<char>, usize) {
    let at = |i: usize| units.get(i).map(|&unit| unit.into());
    match at(backslash + 1) {
        Some('b') => (Some('\u{8}'), backslash + 2),
        Some('s') => (Some(' '), backslash + 2),
        Some('t') => (Some('\t'), backslash + 2),
        Some('n') => (Some('\n'), backslash + 2),
        Some('f') => (Some('\u{c}'), backslash + 2),
        Some('r') => (Some('\r'), backslash + 2),
        Some('\n') => (None, backslash + 2),
        Some(first @ '0'..='7') => {
            let longest = if first <= '3' { 3 } else { 2 };
            let digits: Vec<u8> = units[backslash + 1..]
                .iter()
                .take(longest)
                .map_while(|&unit| {
                    let c: char = unit.into();
                    c.to_digit(8).and_then(|digit| u8::try_from(digit).ok())
                })
                .collect();
            let value = digits.iter().fold(0u8, |value, digit| value * 8 + digit);
            (Some(char::from(value)), backslash + 1 + digits.len())
        }
        Some(other) => (Some(other), backslash + 2),
        None => (Some('\\'), backslash + 1),
    }
}

fn escape(bytes: &[u8], backslash: usize) -> Result<usize, Fault> {
    match bytes.get(backslash + 1) {
        Some(b'b' | b's' | b't' | b'n' | b'f' | b'r' | b'"' | b'\'' | b'\\' | b'0'..=b'7') => {
            Ok(escape_value(bytes, backslash).1)
        }
        _ => Err(Fault {
            kind: LexErrorKind::IllegalEscape,
            at: backslash + 1,
            read: backslash + 1,
        }),
    }
}

fn string(bytes: &[u8], start: usize) -> Scanned {
    let mut i = start + 1;
    loop {
        match bytes.get(i) {
            None | Some(b'\n' | b'\r') => {
                return Err(Fault {
                    kind: LexErrorKind::UnterminatedString,
                    at: start,
                    read: i,
                });
            }
            Some(b'\\') => i = escape(bytes, i)?,
            Some(b'"') => return Ok((TokenKind::StringLiteral, i + 1)),
            Some(_) => i += 1,
        }
    }
}

fn text_block(bytes: &[u8], start: usize) -> Scanned {
    let at = |i: usize| bytes.get(i).copied();
    let mut i = start + 3;
    while matches!(at(i), Some(b' ' | b'\t' | b'\x0c')) {
        i += 1;
    }
    if !matches!(at(i), Some(b'\n' | b'\r')) {
        return Err(Fault {
            kind: LexErrorKind::IllegalTextBlockOpen,
            at: i,
            read: i,
        });
    }
    loop {
        match (at(i), at(i + 1), at(i + 2)) {
            (None, _, _) => {
                return Err(Fault {
                    kind: LexErrorKind::UnterminatedTextBlock,
                    at: start,
                    read: i,
                });
            }
            (Some(b'"'), Some(b'"'), Some(b'"')) => return Ok((TokenKind::TextBlock, i + 3)),
            (Some(b'\\'), Some(b'\r'), Some(b'\n')) => i += 3,
            (Some(b'\\'), Some(b'\n' | b'\r'), _) => i += 2,
            (Some(b'\\'), _, _) => i = escape(bytes, i)?,
            (Some(_), _, _) => i += 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Radix {
    Decimal,
    Hex,
}

impl Radix {
    fn digit(self, c: u8) -> bool {
        match self {
            Radix::Decimal => c.is_ascii_digit(),
            Radix::Hex => c.is_ascii_hexdigit(),
        }
    }
}

#[derive(Clone, Copy)]
enum Run {
    Empty(usize),
    Digits(usize),
}

fn digits(bytes: &[u8], start: usize, radix: Radix) -> Result<Run, Fault> {
    let end = (start..bytes.len())
        .find(|&i| !(radix.digit(bytes[i]) || bytes[i] == b'_'))
        .unwrap_or(bytes.len());
    let underscore = |at, read| Fault {
        kind: LexErrorKind::IllegalUnderscore,
        at,
        read,
    };
    match bytes.get(start..end) {
        None | Some([]) => Ok(Run::Empty(start)),
        Some([b'_', ..]) => Err(underscore(start, start)),
        Some([.., b'_']) => Err(underscore(end - 1, end)),
        Some(_) => Ok(Run::Digits(end)),
    }
}

fn exponent(bytes: &[u8], number: usize, start: usize) -> Result<usize, Fault> {
    let sign = usize::from(matches!(bytes.get(start), Some(b'+' | b'-')));
    match digits(bytes, start + sign, Radix::Decimal)? {
        Run::Digits(end) => Ok(end),
        Run::Empty(read) => Err(Fault {
            kind: LexErrorKind::MalformedFloat,
            at: number,
            read,
        }),
    }
}

fn hexadecimal(bytes: &[u8], start: usize) -> Scanned {
    let without_digits = |read| Fault {
        kind: LexErrorKind::HexWithoutDigits,
        at: start,
        read,
    };
    let integer = digits(bytes, start + 2, Radix::Hex)?;
    let (Run::Empty(point) | Run::Digits(point)) = integer;
    let mantissa_end = match (integer, bytes.get(point)) {
        (_, Some(b'.')) => match (integer, digits(bytes, point + 1, Radix::Hex)?) {
            (Run::Empty(_), Run::Empty(read)) => return Err(without_digits(read)),
            (_, Run::Empty(end) | Run::Digits(end)) => end,
        },
        (Run::Empty(read), _) => return Err(without_digits(read)),
        (Run::Digits(end), Some(b'p' | b'P')) => end,
        (Run::Digits(end), _) => return Ok((TokenKind::IntegerLiteral, end)),
    };
    match bytes.get(mantissa_end) {
        Some(b'p' | b'P') => Ok((
            TokenKind::FloatingLiteral,
            exponent(bytes, start, mantissa_end + 1)?,
        )),
        _ => Err(Fault {
            kind: LexErrorKind::MalformedFloat,
            at: start,
            read: mantissa_end,
        }),
    }
}

fn binary(bytes: &[u8], start: usize) -> Scanned {
    match digits(bytes, start + 2, Radix::Decimal)? {
        Run::Digits(end) => Ok((TokenKind::IntegerLiteral, end)),
        Run::Empty(read) => Err(Fault {
            kind: LexErrorKind::BinaryWithoutDigits,
            at: start,
            read,
        }),
    }
}

fn decimal(bytes: &[u8], start: usize) -> Scanned {
    let at = |i: usize| bytes.get(i).copied();
    let first = match (at(start), at(start + 1)) {
        (Some(b'0'), Some(b'_')) => {
            let after = (start + 1..bytes.len())
                .find(|&i| bytes[i] != b'_')
                .unwrap_or(bytes.len());
            match at(after) {
                Some(b'0'..=b'9') => after,
                _ => {
                    return Err(Fault {
                        kind: LexErrorKind::IllegalUnderscore,
                        at: start + 1,
                        read: after,
                    });
                }
            }
        }
        _ => start,
    };
    let (Run::Empty(point) | Run::Digits(point)) = digits(bytes, first, Radix::Decimal)?;
    let fraction = match at(point) {
        Some(b'.') => Some(digits(bytes, point + 1, Radix::Decimal)?),
        _ => None,
    };
    let mantissa_end = match fraction {
        Some(Run::Empty(end) | Run::Digits(end)) => end,
        None => point,
    };
    let exponent = match at(mantissa_end) {
        Some(b'e' | b'E') => Some(exponent(bytes, start, mantissa_end + 1)?),
        _ => None,
    };
    let end = exponent.unwrap_or(mantissa_end);
    match (fraction, exponent, at(end)) {
        (Some(_), _, _) | (_, Some(_), _) | (_, _, Some(b'f' | b'F' | b'd' | b'D')) => {
            Ok((TokenKind::FloatingLiteral, end))
        }
        (None, None, _) => Ok((TokenKind::IntegerLiteral, end)),
    }
}

fn number(bytes: &[u8], start: usize) -> Scanned {
    let (kind, end) = match (bytes.get(start), bytes.get(start + 1)) {
        (Some(b'0'), Some(b'x' | b'X')) => hexadecimal(bytes, start),
        (Some(b'0'), Some(b'b' | b'B')) => binary(bytes, start),
        _ => decimal(bytes, start),
    }?;
    match (kind, bytes.get(end)) {
        (TokenKind::IntegerLiteral, Some(b'l' | b'L'))
        | (TokenKind::FloatingLiteral, Some(b'f' | b'F' | b'd' | b'D')) => Ok((kind, end + 1)),
        _ => Ok((kind, end)),
    }
}
