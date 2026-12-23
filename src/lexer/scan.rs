use super::identifier::{self, CharClass};
use super::token::{LexErrorKind, Punct, TokenKind};

type Scanned = Result<(TokenKind, usize), LexErrorKind>;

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
                .ok_or(LexErrorKind::UnterminatedComment)?;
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
        '\'' if at(start + 1) == Some(b'\'') => Err(LexErrorKind::EmptyChar),
        '\'' => {
            let content_end = match text[start + 1..].chars().next() {
                None | Some('\n' | '\r') => Err(LexErrorKind::UnterminatedChar),
                Some('\\') => escape(bytes, start + 1),
                Some(c) if c.len_utf16() == 2 => Err(LexErrorKind::UnterminatedChar),
                Some(c) => Ok(start + 1 + c.len_utf8()),
            }?;
            match at(content_end) {
                Some(b'\'') => Ok((TokenKind::CharLiteral, content_end + 1)),
                _ => Err(LexErrorKind::UnterminatedChar),
            }
        }
        '0'..='9' => number(bytes, start),
        '.' if at(start + 1).is_some_and(|b| b.is_ascii_digit()) => number(bytes, start),
        c if identifier::class(c) == CharClass::Start => {
            let rest = &text[start..];
            let length = rest
                .char_indices()
                .find(|&(_, c)| identifier::class(c) == CharClass::Other)
                .map_or(rest.len(), |(index, _)| index);
            Ok((TokenKind::word(&rest[..length]), start + length))
        }
        illegal => Punct::leading(&bytes[start..])
            .map(|(punct, length)| (TokenKind::Punct(punct), start + length))
            .ok_or(LexErrorKind::IllegalCharacter(illegal)),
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

fn escape(bytes: &[u8], backslash: usize) -> Result<usize, LexErrorKind> {
    match bytes.get(backslash + 1) {
        Some(b'b' | b's' | b't' | b'n' | b'f' | b'r' | b'"' | b'\'' | b'\\' | b'0'..=b'7') => {
            Ok(escape_value(bytes, backslash).1)
        }
        _ => Err(LexErrorKind::IllegalEscape),
    }
}

fn string(bytes: &[u8], start: usize) -> Scanned {
    let mut i = start + 1;
    loop {
        match bytes.get(i) {
            None | Some(b'\n' | b'\r') => return Err(LexErrorKind::UnterminatedString),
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
        return Err(LexErrorKind::IllegalTextBlockOpen);
    }
    loop {
        match (at(i), at(i + 1), at(i + 2)) {
            (None, _, _) => return Err(LexErrorKind::UnterminatedTextBlock),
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
    Binary,
    Decimal,
    Hex,
}

impl Radix {
    fn digit(self, c: u8) -> bool {
        match self {
            Radix::Binary => c == b'0' || c == b'1',
            Radix::Decimal => c.is_ascii_digit(),
            Radix::Hex => c.is_ascii_hexdigit(),
        }
    }
}

enum Run {
    Empty,
    Digits(usize),
}

fn digits(bytes: &[u8], start: usize, radix: Radix) -> Result<Run, LexErrorKind> {
    let end = (start..bytes.len())
        .find(|&i| !(radix.digit(bytes[i]) || bytes[i] == b'_'))
        .unwrap_or(bytes.len());
    match (
        end > start,
        bytes.get(start),
        bytes.get(end.wrapping_sub(1)),
    ) {
        (false, _, _) => Ok(Run::Empty),
        (true, Some(b'_'), _) | (true, _, Some(b'_')) => Err(LexErrorKind::IllegalUnderscore),
        (true, _, _) => Ok(Run::Digits(end)),
    }
}

fn number(bytes: &[u8], start: usize) -> Scanned {
    let at = |i: usize| bytes.get(i).copied();
    let (radix, body) = match (at(start), at(start + 1)) {
        (Some(b'0'), Some(b'x' | b'X')) => (Radix::Hex, start + 2),
        (Some(b'0'), Some(b'b' | b'B')) => (Radix::Binary, start + 2),
        _ => (Radix::Decimal, start),
    };
    let integer = digits(bytes, body, radix)?;
    let integer_end = match integer {
        Run::Digits(end) => end,
        Run::Empty => body,
    };
    let fraction = match (radix, at(integer_end)) {
        (Radix::Decimal | Radix::Hex, Some(b'.')) => Some(digits(bytes, integer_end + 1, radix)?),
        (Radix::Binary, _) | (Radix::Decimal | Radix::Hex, _) => None,
    };
    let mantissa_end = match (&integer, &fraction) {
        (Run::Empty, None | Some(Run::Empty)) => return Err(LexErrorKind::MalformedNumber),
        (_, Some(Run::Digits(end))) => *end,
        (_, Some(Run::Empty)) => integer_end + 1,
        (Run::Digits(end), None) => *end,
    };
    let exponent = match (radix, at(mantissa_end)) {
        (Radix::Hex, Some(b'p' | b'P')) | (Radix::Decimal, Some(b'e' | b'E')) => {
            let sign = usize::from(matches!(at(mantissa_end + 1), Some(b'+' | b'-')));
            match digits(bytes, mantissa_end + 1 + sign, Radix::Decimal)? {
                Run::Digits(end) => Some(end),
                Run::Empty => return Err(LexErrorKind::MalformedNumber),
            }
        }
        (Radix::Binary | Radix::Decimal | Radix::Hex, _) => None,
    };
    let end = exponent.unwrap_or(mantissa_end);
    let floating = fraction.is_some() || exponent.is_some();
    match (radix, floating, exponent, at(end)) {
        (Radix::Hex, true, None, _) => Err(LexErrorKind::MalformedNumber),
        (Radix::Decimal | Radix::Hex, _, _, Some(b'f' | b'F' | b'd' | b'D')) => {
            Ok((TokenKind::FloatingLiteral, end + 1))
        }
        (_, false, _, Some(b'l' | b'L')) => Ok((TokenKind::IntegerLiteral, end + 1)),
        (_, true, _, _) => Ok((TokenKind::FloatingLiteral, end)),
        (_, false, _, _) => Ok((TokenKind::IntegerLiteral, end)),
    }
}
