use super::grammar::{
    Failure, Grammar, Input, Lexeme, Message, Miss, OneOf, Proposition, Ran, Reason, Rule,
};
use crate::lexer::token::{Punct, TokenKind};

const LITERAL: OneOf = OneOf(&[
    TokenKind::IntegerLiteral,
    TokenKind::FloatingLiteral,
    TokenKind::CharLiteral,
    TokenKind::StringLiteral,
    TokenKind::TextBlock,
    TokenKind::True,
    TokenKind::False,
    TokenKind::Null,
]);

const MINUS: OneOf = OneOf(&[TokenKind::Punct(Punct::Minus)]);

const INTEGER: OneOf = OneOf(&[TokenKind::IntegerLiteral]);

#[derive(Clone, Copy)]
enum Hyphen {
    Absent,
    Present,
}

#[derive(Clone, Copy)]
enum Radix {
    Decimal,
    Power(Base),
}

#[derive(Clone, Copy)]
enum Base {
    Binary,
    Octal,
    Hexadecimal,
}

impl Base {
    fn base(self) -> u32 {
        match self {
            Base::Binary => 2,
            Base::Octal => 8,
            Base::Hexadecimal => 16,
        }
    }
}

#[derive(Clone, Copy)]
enum Width {
    Int,
    Long,
}

impl Width {
    fn bits(self) -> u32 {
        match self {
            Width::Int => 32,
            Width::Long => 64,
        }
    }
}

#[derive(Clone, Copy)]
enum Precision {
    Float,
    Double,
}

enum Numeral {
    Integral(Width, Radix, Vec<char>),
    Decimal(Precision, String),
    Hexadecimal(Precision, Vec<char>, i128),
    Other,
}

enum Fit {
    Fits,
    Too(Message),
}

fn spelled(input: Input<'_>, lexeme: Lexeme) -> Vec<char> {
    let decoded = input
        .scan
        .text
        .decoded(lexeme.token.start, lexeme.token.end);
    decoded.chars().collect()
}

fn numeral(kind: TokenKind, spelling: &[char]) -> Numeral {
    let digits: Vec<char> = spelling.iter().copied().filter(|&c| c != '_').collect();
    let lower: Vec<char> = digits.iter().map(char::to_ascii_lowercase).collect();
    match (kind, lower.as_slice()) {
        (TokenKind::IntegerLiteral, [body @ .., 'l']) => integral(Width::Long, body),
        (TokenKind::IntegerLiteral, body) => integral(Width::Int, body),
        (TokenKind::FloatingLiteral, ['0', 'x', body @ ..]) => hexadecimal(body),
        (TokenKind::FloatingLiteral, [.., 'f']) => Numeral::Decimal(
            Precision::Float,
            digits[..digits.len() - 1].iter().collect(),
        ),
        (TokenKind::FloatingLiteral, [.., 'd']) => Numeral::Decimal(
            Precision::Double,
            digits[..digits.len() - 1].iter().collect(),
        ),
        (TokenKind::FloatingLiteral, _) => {
            Numeral::Decimal(Precision::Double, digits.iter().collect())
        }
        (_, _) => Numeral::Other,
    }
}

fn integral(width: Width, body: &[char]) -> Numeral {
    match body {
        ['0', 'x', digits @ ..] => {
            Numeral::Integral(width, Radix::Power(Base::Hexadecimal), digits.to_vec())
        }
        ['0', 'b', digits @ ..] => {
            Numeral::Integral(width, Radix::Power(Base::Binary), digits.to_vec())
        }
        ['0', ..] => Numeral::Integral(width, Radix::Power(Base::Octal), body.to_vec()),
        _ => Numeral::Integral(width, Radix::Decimal, body.to_vec()),
    }
}

fn hexadecimal(body: &[char]) -> Numeral {
    let (precision, body) = match body {
        [rest @ .., 'f'] => (Precision::Float, rest),
        [rest @ .., 'd'] => (Precision::Double, rest),
        rest => (Precision::Double, rest),
    };
    let split = body.iter().position(|&c| c == 'p').unwrap_or(body.len());
    let (mantissa, exponent) = body.split_at(split);
    let fraction = mantissa.iter().skip_while(|&&c| c != '.').skip(1).count();
    let nibbles = mantissa.iter().copied().filter(|&c| c != '.').collect();
    let power = exponent
        .iter()
        .skip(1)
        .collect::<String>()
        .parse::<i128>()
        .unwrap_or_else(|_| match exponent.get(1) {
            Some('-') => i128::from(i64::MIN),
            _ => i128::from(i64::MAX),
        });
    Numeral::Hexadecimal(precision, nibbles, power - 4 * fraction as i128)
}

fn fit(numeral: Numeral) -> Fit {
    match numeral {
        Numeral::Integral(width, Radix::Decimal, digits) => decimal(width, &digits, Hyphen::Absent),
        Numeral::Integral(width, Radix::Power(base), digits) => unsigned(width, base, &digits),
        Numeral::Decimal(Precision::Float, text) => match text.parse().unwrap_or(f32::NAN) {
            f32::INFINITY => Fit::Too(Message::FloatTooLarge),
            0.0 => underflow(&text),
            _ => Fit::Fits,
        },
        Numeral::Decimal(Precision::Double, text) => match text.parse().unwrap_or(f64::NAN) {
            f64::INFINITY => Fit::Too(Message::FloatTooLarge),
            0.0 => underflow(&text),
            _ => Fit::Fits,
        },
        Numeral::Hexadecimal(precision, nibbles, exponent) => binary(precision, &nibbles, exponent),
        Numeral::Other => Fit::Fits,
    }
}

fn decimal(width: Width, digits: &[char], hyphen: Hyphen) -> Fit {
    let bound = match hyphen {
        Hyphen::Absent => (1u128 << (width.bits() - 1)) - 1,
        Hyphen::Present => 1u128 << (width.bits() - 1),
    };
    let value = digits.iter().try_fold(0u128, |n, c| {
        n.checked_mul(10)?
            .checked_add(u128::from(c.to_digit(10).unwrap_or(0)))
    });
    match value {
        Some(value) if value <= bound => Fit::Fits,
        Some(_) | None => Fit::Too(Message::IntegerTooLarge),
    }
}

fn unsigned(width: Width, radix: Base, digits: &[char]) -> Fit {
    let bits = width.bits();
    let wrap = |n: i128| (n << (128 - bits)) >> (128 - bits);
    let max = (1i128 << (bits - 1)) - 1;
    let base = i128::from(radix.base());
    let limit = max / (base / 2);
    let converted = digits.iter().try_fold(0i128, |n, c| {
        let digit = c.to_digit(radix.base()).map_or(-1, i128::from);
        match n < 0 || n > limit || wrap(n * base) > wrap(max - digit) {
            true => None,
            false => Some(wrap(n * base + digit)),
        }
    });
    match converted {
        Some(_) => Fit::Fits,
        None => Fit::Too(Message::IntegerTooLarge),
    }
}

fn underflow(text: &str) -> Fit {
    match text
        .chars()
        .find(|&c| c != '0' && c != '.')
        .map(|c| c.is_ascii_digit())
    {
        Some(true) => Fit::Too(Message::FloatTooSmall),
        Some(false) | None => Fit::Fits,
    }
}

fn binary(precision: Precision, nibbles: &[char], exponent: i128) -> Fit {
    let (digits, top, tie) = match precision {
        Precision::Float => (24, 128, -150),
        Precision::Double => (53, 1024, -1075),
    };
    let bits: Vec<bool> = nibbles
        .iter()
        .flat_map(|c| {
            let nibble = c.to_digit(16).unwrap_or(0);
            [8, 4, 2, 1].map(|bit| nibble & bit != 0)
        })
        .skip_while(|&bit| !bit)
        .collect();
    let highest = bits.len() as i128 - 1 + exponent;
    let rounded_up = bits.len() > digits && bits.iter().take(digits + 1).all(|&bit| bit);
    let power_of_two = bits.iter().skip(1).all(|&bit| !bit);
    match bits.is_empty() {
        true => Fit::Fits,
        false if highest >= top || (highest == top - 1 && rounded_up) => {
            Fit::Too(Message::FloatTooLarge)
        }
        false if highest < tie || (highest == tie && power_of_two) => {
            Fit::Too(Message::FloatTooSmall)
        }
        false => Fit::Fits,
    }
}

fn checked<'a, T>(output: T, rest: Input<'a>, literal: Lexeme, fit: Fit) -> Ran<'a, T, Miss> {
    match fit {
        Fit::Fits => Ok((output, rest)),
        Fit::Too(message) => Err(Miss::Failed(Failure {
            reason: Reason::Failed(Proposition {
                message,
                rule: Rule::Current,
                at: literal.at,
                split: None,
            }),
            committed: true,
        })),
    }
}

#[derive(Clone, Copy)]
pub(super) struct Literal;

impl Grammar for Literal {
    type Output = Lexeme;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Lexeme, Miss> {
        let (literal, rest) = LITERAL.run(input)?;
        let numeral = numeral(literal.token.kind, &spelled(input, literal));
        checked(literal, rest, literal, fit(numeral))
    }
}

#[derive(Clone, Copy)]
pub(super) struct Negative;

impl Grammar for Negative {
    type Output = (Lexeme, Lexeme);
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (Lexeme, Lexeme), Miss> {
        let (minus, after) = MINUS.run(input)?;
        let (literal, rest) = INTEGER.run(after)?;
        match numeral(literal.token.kind, &spelled(input, literal)) {
            Numeral::Integral(width, Radix::Decimal, digits) => checked(
                (minus, literal),
                rest,
                literal,
                decimal(width, &digits, Hyphen::Present),
            ),
            Numeral::Integral(..)
            | Numeral::Decimal(..)
            | Numeral::Hexadecimal(..)
            | Numeral::Other => Err(Miss::Declined),
        }
    }
}

#[cfg(test)]
mod tests {

    use crate::parser::{Parser, Scanned};

    #[test]
    fn when_expression_with_each_literal_then_returns_its_tree_or_javac_s_range_error() {
        let too_large = "integer number too large";
        let float_too_large = "floating-point number too large";
        let float_too_small = "floating-point number too small";
        let cases = [
            ("1", Ok("(Literal)")),
            ("\"s\"", Ok("(Literal)")),
            ("-1", Ok("(Unary (Literal))")),
            ("- - 1", Ok("(Unary (Unary (Literal)))")),
            ("-1 .a", Ok("(FieldAccess (Unary (Literal)))")),
            ("-0 .a", Ok("(Unary (FieldAccess (Literal)))")),
            ("-1.5 .a", Ok("(Unary (FieldAccess (Literal)))")),
            ("-0x1 .a", Ok("(Unary (FieldAccess (Literal)))")),
            ("-1++", Ok("(Postfix (Unary (Literal)))")),
            ("+2147483648", Err((1, too_large))),
            ("2147483647", Ok("(Literal)")),
            ("2147483648", Err((0, too_large))),
            ("2_147_483_648", Err((0, too_large))),
            ("\\u0032147483648", Err((0, too_large))),
            ("-2147483648", Ok("(Unary (Literal))")),
            ("- 2147483648", Ok("(Unary (Literal))")),
            ("-2147483649", Err((1, too_large))),
            ("- 2147483649", Err((2, too_large))),
            ("-(2147483648)", Err((2, too_large))),
            ("- -2147483648", Ok("(Unary (Unary (Literal)))")),
            (
                "99999999999999999999999999999999999999999",
                Err((0, too_large)),
            ),
            ("0xFFFFFFFF", Ok("(Literal)")),
            ("0x100000000", Err((0, too_large))),
            ("-0x80000000", Ok("(Unary (Literal))")),
            ("-0x100000000", Err((1, too_large))),
            ("037777777777", Ok("(Literal)")),
            ("040000000000", Err((0, too_large))),
            ("0b11111111111111111111111111111111", Ok("(Literal)")),
            ("0b111111111111111111111111111111111", Err((0, too_large))),
            ("9223372036854775807L", Ok("(Literal)")),
            ("9223372036854775808L", Err((0, too_large))),
            ("-9223372036854775808L", Ok("(Unary (Literal))")),
            ("-9223372036854775809l", Err((1, too_large))),
            ("0xFFFFFFFFFFFFFFFFL", Ok("(Literal)")),
            ("0x10000000000000000L", Err((0, too_large))),
            ("01777777777777777777777L", Ok("(Literal)")),
            ("02000000000000000000000L", Err((0, too_large))),
            ("3.4028235e38f", Ok("(Literal)")),
            ("3.4028236e38f", Err((0, float_too_large))),
            ("1e-45f", Ok("(Literal)")),
            ("1e-46f", Err((0, float_too_small))),
            ("1e-46", Ok("(Literal)")),
            ("1e309", Err((0, float_too_large))),
            ("1e309d", Err((0, float_too_large))),
            ("1e-999", Err((0, float_too_small))),
            ("1_0e-999", Err((0, float_too_small))),
            ("0e999", Ok("(Literal)")),
            ("0.0f", Ok("(Literal)")),
            ("00.0e-999", Ok("(Literal)")),
            (".5e-999", Err((0, float_too_small))),
            (
                "1e99999999999999999999999999999999999999999",
                Err((0, float_too_large)),
            ),
            ("0x1p128f", Err((0, float_too_large))),
            ("0x1.fffffeP127f", Ok("(Literal)")),
            ("0x1.ffffffP127f", Err((0, float_too_large))),
            ("0x1p-150f", Err((0, float_too_small))),
            ("0x1.000002p-150f", Ok("(Literal)")),
            ("0x1p-149f", Ok("(Literal)")),
            ("0x0p9999", Ok("(Literal)")),
            ("0x0.0p-9999f", Ok("(Literal)")),
            ("0x1p1024", Err((0, float_too_large))),
            ("0x1.fffffffffffffp1023", Ok("(Literal)")),
            ("0x1.fffffffffffff8p1023d", Err((0, float_too_large))),
            ("0X1P-1075", Err((0, float_too_small))),
            ("0x1.0000000000001p-1075", Ok("(Literal)")),
            ("0x.8p-1074", Err((0, float_too_small))),
            (
                "0x1p+99999999999999999999999999999999999999999",
                Err((0, float_too_large)),
            ),
            (
                "0x1p-99999999999999999999999999999999999999999",
                Err((0, float_too_small)),
            ),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let result = parser
                .read(crate::parser::operators::Expression)
                .map(|read| {
                    let crate::parser::projection::Term::Tree(tree) =
                        crate::parser::projection::Term::from(read);
                    parser.weave(tree).to_string()
                });

            assert_eq!(
                result.map_err(|error| (error.offset, error.message)),
                expected
                    .map(str::to_owned)
                    .map_err(|(offset, message): (usize, &str)| (offset, message.to_owned())),
                "{source}"
            );
        }
    }
}
