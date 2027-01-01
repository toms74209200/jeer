use super::Scan;
use super::grammar::{
    Failure, Grammar, Input, Lexeme, Message, Miss, OneOf, Proposition, Ran, Reason, Rule,
};
use crate::lexer::token::{Punct, TokenKind};
use std::cell::Cell;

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
pub(super) enum Overflow<'a> {
    Failing,
    Logging(&'a Cell<Option<Proposition>>),
}

impl Overflow<'_> {
    pub(super) fn refused<T>(self, refused: Proposition, read: T) -> Result<T, Failure> {
        match self {
            Overflow::Failing => Err(Failure {
                reason: Reason::Failed(refused),
                committed: true,
            }),
            Overflow::Logging(log) => {
                log.set(log.take().or(Some(refused)));
                Ok(read)
            }
        }
    }
}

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

    fn integral(self, value: i128) -> Integral {
        match self {
            Width::Int => Integral::Int(value as i32),
            Width::Long => Integral::Long(value as i64),
        }
    }
}

#[derive(Clone, Copy)]
enum Precision {
    Float,
    Double,
}

enum Fit<T> {
    Fits(T),
    Refused(Message, Rule),
}

impl<T> Fit<T> {
    fn refusal(self) -> Option<Message> {
        match self {
            Fit::Fits(_) => None,
            Fit::Refused(message, _) => Some(message),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Constant {
    pub(crate) lexeme: Lexeme,
    pub(crate) value: Value,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Value {
    Integral(Integral),
    Floating(Floating),
    Other(Lexeme),
    Logged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Integral {
    Int(i32),
    Long(i64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Negated(pub(crate) Lexeme, pub(crate) Integral);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Signed {
    Negated(Lexeme, Integral),
    Logged,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Floating {
    Float(f32),
    Double(f64),
}

impl std::ops::Deref for Constant {
    type Target = Lexeme;
    fn deref(&self) -> &Lexeme {
        &self.lexeme
    }
}

impl std::ops::Deref for Negated {
    type Target = Lexeme;
    fn deref(&self) -> &Lexeme {
        &self.0
    }
}

fn spelled(input: Input<'_>, lexeme: Lexeme) -> String {
    let mut lowered = input
        .scan
        .scanned
        .text
        .decoded(lexeme.token.start, lexeme.token.end);
    lowered.retain(|c| c != '_');
    lowered.make_ascii_lowercase();
    lowered
}

fn integral(spelling: &str) -> (Width, Radix, &str) {
    let (width, body) = match spelling.strip_suffix('l') {
        Some(body) => (Width::Long, body),
        None => (Width::Int, spelling),
    };
    match (
        body.strip_prefix("0x"),
        body.strip_prefix("0b"),
        body.starts_with('0'),
    ) {
        (Some(digits), _, _) => (width, Radix::Power(Base::Hexadecimal), digits),
        (None, Some(digits), _) => (width, Radix::Power(Base::Binary), digits),
        (None, None, true) => (width, Radix::Power(Base::Octal), body),
        (None, None, false) => (width, Radix::Decimal, body),
    }
}

fn floating<T>(spelling: &str, constant: impl Fn(Floating) -> T) -> Fit<T> {
    let (precision, body) = match (spelling.strip_suffix('f'), spelling.strip_suffix('d')) {
        (Some(body), _) => (Precision::Float, body),
        (None, Some(body)) => (Precision::Double, body),
        (None, None) => (Precision::Double, spelling),
    };
    let hexadecimal = body.strip_prefix("0x").and_then(|hex| hex.split_once('p'));
    match (hexadecimal, precision) {
        (Some((mantissa, exponent)), _) => {
            let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
            binary(precision, whole, fraction, clamped(exponent), constant)
        }
        (None, Precision::Float) => match body.parse().unwrap_or(f32::NAN) {
            f32::INFINITY => Fit::Refused(Message::FloatTooLarge, Rule::Current),
            0.0 => underflow(body, constant(Floating::Float(0.0))),
            value => Fit::Fits(constant(Floating::Float(value))),
        },
        (None, Precision::Double) => match body.parse().unwrap_or(f64::NAN) {
            f64::INFINITY => Fit::Refused(Message::FloatTooLarge, Rule::Current),
            0.0 => underflow(body, constant(Floating::Double(0.0))),
            value => Fit::Fits(constant(Floating::Double(value))),
        },
    }
}

fn decimal<T>(
    width: Width,
    digits: &str,
    hyphen: Hyphen,
    integral: impl FnOnce(Integral) -> T,
) -> Fit<T> {
    let (bound, sign) = match hyphen {
        Hyphen::Absent => ((1u128 << (width.bits() - 1)) - 1, 1),
        Hyphen::Present => (1u128 << (width.bits() - 1), -1),
    };
    let value = digits.chars().try_fold(0u128, |n, c| {
        n.checked_mul(10)?
            .checked_add(u128::from(c.to_digit(10).unwrap_or(0)))
    });
    match value {
        Some(value) if value <= bound => Fit::Fits(integral(width.integral(sign * value as i128))),
        Some(_) | None => Fit::Refused(Message::IntegerTooLarge, Rule::Current),
    }
}

fn unsigned<T>(
    width: Width,
    radix: Base,
    digits: &str,
    integral: impl FnOnce(Integral) -> T,
) -> Fit<T> {
    let bits = width.bits();
    let wrap = |n: i128| (n << (128 - bits)) >> (128 - bits);
    let max = (1i128 << (bits - 1)) - 1;
    let base = i128::from(radix.base());
    let limit = max / (base / 2);
    let converted = digits.chars().try_fold(0i128, |n, c| {
        let digit = c.to_digit(radix.base()).map_or(-1, i128::from);
        match n < 0 || n > limit || wrap(n * base) > wrap(max - digit) {
            true => None,
            false => Some(wrap(n * base + digit)),
        }
    });
    match converted {
        Some(value) => Fit::Fits(integral(width.integral(value))),
        None => match (
            radix,
            digits.chars().position(|c| !c.is_digit(radix.base())),
        ) {
            (Base::Binary, Some(index)) => {
                Fit::Refused(Message::IllegalBinaryDigit, Rule::Within(index))
            }
            (Base::Octal, Some(index)) => {
                Fit::Refused(Message::IllegalOctalDigit, Rule::Within(index))
            }
            (Base::Hexadecimal, Some(_)) | (_, None) => {
                Fit::Refused(Message::IntegerTooLarge, Rule::Current)
            }
        },
    }
}

fn underflow<T>(text: &str, zero: T) -> Fit<T> {
    match text
        .chars()
        .find(|&c| c != '0' && c != '.')
        .map(|c| c.is_ascii_digit())
    {
        Some(true) => Fit::Refused(Message::FloatTooSmall, Rule::Current),
        Some(false) | None => Fit::Fits(zero),
    }
}

fn clamped(exponent: &str) -> i64 {
    let magnitude = exponent
        .chars()
        .filter_map(|c| c.to_digit(10))
        .fold(0i64, |n, digit| match n < 1_000_000_000 {
            true => 10 * n + i64::from(digit),
            false => 10_000_000_000,
        });
    match exponent.starts_with('-') {
        true => -magnitude,
        false => magnitude,
    }
}

fn binary<T>(
    precision: Precision,
    whole: &str,
    fraction: &str,
    exponent: i64,
    floating: impl Fn(Floating) -> T,
) -> Fit<T> {
    let (digits, top, tie, typed): (usize, i128, i128, fn(f64) -> Floating) = match precision {
        Precision::Float => (24, 128, -150, |value| Floating::Float(value as f32)),
        Precision::Double => (53, 1024, -1075, Floating::Double),
    };
    let bits: Vec<bool> = whole
        .chars()
        .chain(fraction.chars())
        .flat_map(|c| {
            let nibble = c.to_digit(16).unwrap_or(0);
            [8, 4, 2, 1].map(|bit| nibble & bit != 0)
        })
        .skip_while(|&bit| !bit)
        .collect();
    let last = i128::from(exponent) - 4 * fraction.chars().count() as i128;
    let highest = bits.len() as i128 - 1 + last;
    let rounded_up = bits.len() > digits && bits.iter().take(digits + 1).all(|&bit| bit);
    let power_of_two = bits.iter().skip(1).all(|&bit| !bit);
    let lowest = (highest + 1 - digits as i128).max(tie + 1);
    let kept = usize::try_from(highest + 1 - lowest).unwrap_or(0);
    let truncated = bits
        .iter()
        .chain(std::iter::repeat(&false))
        .take(kept)
        .fold(0u64, |n, &bit| n << 1 | u64::from(bit));
    let halfway = bits.get(kept).copied().unwrap_or(false);
    let sticky = bits.iter().skip(kept + 1).any(|&bit| bit);
    let significand = truncated + u64::from(halfway && (sticky || truncated & 1 == 1));
    let power = |exponent: i128| f64::from_bits(((exponent + 1023) as u64) << 52);
    let half = lowest / 2;
    let value = significand as f64 * power(half) * power(lowest - half);
    match bits.is_empty() {
        true => Fit::Fits(floating(typed(0.0))),
        false if highest >= top || (highest == top - 1 && rounded_up) => {
            Fit::Refused(Message::FloatTooLarge, Rule::Current)
        }
        false if highest < tie || (highest == tie && power_of_two) => {
            Fit::Refused(Message::FloatTooSmall, Rule::Current)
        }
        false => Fit::Fits(floating(typed(value))),
    }
}

fn checked<'a, T>(
    rest: Input<'a>,
    literal: Lexeme,
    fit: Fit<T>,
    logged: T,
) -> Ran<'a, (Lexeme, T), Miss> {
    match fit {
        Fit::Fits(output) => Ok(((literal, output), rest)),
        Fit::Refused(message, rule) => rest
            .overflow
            .refused(
                Proposition {
                    message,
                    rule,
                    at: literal.at,
                    severed: None,
                },
                ((literal, logged), rest),
            )
            .map_err(Miss::Failed),
    }
}

#[derive(Clone, Copy)]
pub(super) struct Literal;

impl Grammar for Literal {
    type Output = (Lexeme, Value);
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (Lexeme, Value), Miss> {
        let ((literal, fit), rest) = Fitted.run(input)?;
        checked(rest, literal, fit, Value::Logged)
    }
}

#[derive(Clone, Copy)]
struct Fitted;

impl Grammar for Fitted {
    type Output = (Lexeme, Fit<Value>);
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (Lexeme, Fit<Value>), Miss> {
        let (literal, rest) = LITERAL.run(input)?;
        let fit = match literal.token.kind {
            TokenKind::IntegerLiteral => match integral(&spelled(input, literal)) {
                (width, Radix::Decimal, digits) => {
                    decimal(width, digits, Hyphen::Absent, Value::Integral)
                }
                (width, Radix::Power(base), digits) => {
                    unsigned(width, base, digits, Value::Integral)
                }
            },
            TokenKind::FloatingLiteral => floating(&spelled(input, literal), Value::Floating),
            _ => Fit::Fits(Value::Other(literal)),
        };
        Ok(((literal, fit), rest))
    }
}

#[derive(Clone, Copy)]
pub(super) struct Negative;

impl Grammar for Negative {
    type Output = (Lexeme, Signed);
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (Lexeme, Signed), Miss> {
        let ((literal, fit), rest) = Hyphened.run(input)?;
        checked(rest, literal, fit, Signed::Logged)
    }
}

#[derive(Clone, Copy)]
struct Hyphened;

impl Grammar for Hyphened {
    type Output = (Lexeme, Fit<Signed>);
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (Lexeme, Fit<Signed>), Miss> {
        let (minus, after) = MINUS.run(input)?;
        let (literal, rest) = INTEGER.run(after)?;
        match integral(&spelled(input, literal)) {
            (width, Radix::Decimal, digits) => Ok((
                (
                    literal,
                    decimal(width, digits, Hyphen::Present, |value| {
                        Signed::Negated(minus, value)
                    }),
                ),
                rest,
            )),
            (_, Radix::Power(_), _) => Err(Miss::Declined),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct LoggingOverflow<G>(pub(super) G);

impl<G: Grammar> Grammar for LoggingOverflow<G> {
    type Output = (G::Output, Option<Proposition>);
    type Failure = G::Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (G::Output, Option<Proposition>), G::Failure> {
        let log = Cell::new(None);
        match self.0.run(Input {
            overflow: Overflow::Logging(&log),
            ..input
        }) {
            Ok((output, rest)) => Ok((
                (output, log.get()),
                Input {
                    scan: Scan {
                        pushback: rest.scan.pushback,
                        pushed: rest.scan.pushed,
                        this: rest.scan.this,
                        ..input.scan
                    },
                    pos: rest.pos,
                    severed: rest.severed,
                    overflow: input.overflow,
                },
            )),
            Err(failure) => Err(match log.get() {
                Some(logged) => G::Failure::from(Failure {
                    reason: Reason::Failed(logged),
                    committed: true,
                }),
                None => failure,
            }),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Logged;

impl Grammar for Logged {
    type Output = ();
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (), Miss> {
        Hyphened
            .run(input)
            .map(|((_, fit), rest)| (fit.refusal(), rest))
            .or_else(|_| {
                Fitted
                    .run(input)
                    .map(|((_, fit), rest)| (fit.refusal(), rest))
            })
            .and_then(|(overflow, rest)| match overflow {
                Some(_) => Ok(((), rest)),
                None => Err(Miss::Declined),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{Floating, Integral, Literal, Negative, Signed, Value, clamped};
    use crate::parser::grammar::Opt;
    use crate::parser::operators::Expression;
    use crate::parser::projection::Tree;
    use crate::parser::{Diagnostic, ParseError};
    use crate::parser::{Parser, Scanned};

    #[test]
    fn when_expression_with_each_literal_then_returns_its_tree_or_javac_s_error() {
        let too_large = "integer number too large";
        let binary_digit = "illegal digit in a binary literal";
        let octal_digit = "illegal digit in an octal literal";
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
            ("08", Err((1, octal_digit))),
            ("09L", Err((1, octal_digit))),
            ("0_8", Err((1, octal_digit))),
            ("0__18", Err((2, octal_digit))),
            ("\\u00308", Err((1, octal_digit))),
            ("-08", Err((2, octal_digit))),
            ("- 08", Err((3, octal_digit))),
            ("-(08)", Err((3, octal_digit))),
            ("077777777777778", Err((14, octal_digit))),
            ("0400000000008", Err((12, octal_digit))),
            ("0400000000000", Err((0, too_large))),
            ("020000000008", Ok("(Literal)")),
            ("0200000000080", Err((11, octal_digit))),
            ("0b2", Err((0, binary_digit))),
            ("0b12", Err((1, binary_digit))),
            ("0B1_2l", Err((1, binary_digit))),
            ("-0b12", Err((2, binary_digit))),
            (
                "0b1111111111111111111111111111111112",
                Err((33, binary_digit)),
            ),
            ("0b10000000000000000000000000000002", Ok("(Literal)")),
            (
                "0b10000000000000000000000000000002L",
                Err((31, binary_digit)),
            ),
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
            (
                "0x.00000000001p-170141183460469231731687303715884105728",
                Err((0, float_too_small)),
            ),
            (
                "0x.00000000001p-170141183460469231731687303715884105728f",
                Err((0, float_too_small)),
            ),
            (
                "0x.1p-170141183460469231731687303715884105728",
                Err((0, float_too_small)),
            ),
            (
                "0x.00000000001p-170141183460469231731687303715884105685",
                Err((0, float_too_small)),
            ),
            (
                "0x.00000000001p-170141183460469231731687303715884105684",
                Err((0, float_too_small)),
            ),
            (
                "0x1p-170141183460469231731687303715884105728",
                Err((0, float_too_small)),
            ),
            (
                "0x1p-170141183460469231731687303715884105727",
                Err((0, float_too_small)),
            ),
            (
                "0x.0p-170141183460469231731687303715884105728",
                Ok("(Literal)"),
            ),
            (
                "0x0p-170141183460469231731687303715884105728",
                Ok("(Literal)"),
            ),
            (
                "0x3p170141183460469231731687303715884105727",
                Err((0, float_too_large)),
            ),
            (
                "0x2p170141183460469231731687303715884105727",
                Err((0, float_too_large)),
            ),
            (
                "0x10p170141183460469231731687303715884105727",
                Err((0, float_too_large)),
            ),
            (
                "0x10p170141183460469231731687303715884105724",
                Err((0, float_too_large)),
            ),
            (
                "0x10p170141183460469231731687303715884105723",
                Err((0, float_too_large)),
            ),
            (
                "0x1p170141183460469231731687303715884105727",
                Err((0, float_too_large)),
            ),
            (
                "0x1.8p170141183460469231731687303715884105727f",
                Err((0, float_too_large)),
            ),
            (
                "0x3p170141183460469231731687303715884105726",
                Err((0, float_too_large)),
            ),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let result = parser
                .read(Expression)
                .map(|read| parser.weave(Tree::from(read)).to_string());

            assert_eq!(
                result,
                expected
                    .map(str::to_owned)
                    .map_err(|(offset, message): (usize, &str)| {
                        ParseError::Diagnostic(Diagnostic {
                            offset,
                            message: message.to_owned(),
                        })
                    }),
                "{source}"
            );
        }
    }

    #[test]
    fn when_clamped_with_each_exponent_then_returns_it_up_to_javac_s_bound() {
        let cases = [
            ("0", 0),
            ("-0", 0),
            ("7", 7),
            ("+7", 7),
            ("-7", -7),
            ("1074", 1074),
            ("-1074", -1074),
            ("0000000000001023", 1023),
            ("-0000000000001023", -1023),
            ("9999999999", 9_999_999_999),
            ("+9999999999", 9_999_999_999),
            ("-9999999999", -9_999_999_999),
            ("10000000000", 10_000_000_000),
            ("-10000000000", -10_000_000_000),
            ("10000000001", 10_000_000_000),
            ("-10000000001", -10_000_000_000),
            ("99999999999", 10_000_000_000),
            ("170141183460469231731687303715884105727", 10_000_000_000),
            ("-170141183460469231731687303715884105728", -10_000_000_000),
        ];
        for (exponent, expected) in cases {
            assert_eq!(clamped(exponent), expected, "{exponent}");
        }
    }

    #[test]
    fn when_literal_with_each_spelling_then_returns_its_floating_value() {
        let cases = [
            ("\"s\"", None),
            ("1.5", Some(Floating::Double(1.5))),
            ("1e3", Some(Floating::Double(1000.0))),
            ("2.5f", Some(Floating::Float(2.5))),
            ("2.5F", Some(Floating::Float(2.5))),
            ("2.5d", Some(Floating::Double(2.5))),
            ("2.5D", Some(Floating::Double(2.5))),
            ("1_0.2_5", Some(Floating::Double(10.25))),
            ("0x1.8p1", Some(Floating::Double(3.0))),
            ("0X1.8P1f", Some(Floating::Float(3.0))),
            ("16777217f", Some(Floating::Float(16777216.0))),
            ("0x1.000001p0f", Some(Floating::Float(1.0))),
            (
                "0x1.000003p0f",
                Some(Floating::Float(f32::from_bits(0x3f80_0002))),
            ),
            ("0x1.fffffeP127f", Some(Floating::Float(f32::MAX))),
            ("0x1.fffffffffffffp1023", Some(Floating::Double(f64::MAX))),
            ("1e-45f", Some(Floating::Float(f32::from_bits(1)))),
            ("0x1p-149f", Some(Floating::Float(f32::from_bits(1)))),
            ("0x1.000002p-150f", Some(Floating::Float(f32::from_bits(1)))),
            ("4.9e-324", Some(Floating::Double(f64::from_bits(1)))),
            ("1e-323", Some(Floating::Double(f64::from_bits(2)))),
            ("0x1p-1074", Some(Floating::Double(f64::from_bits(1)))),
            (
                "0x1.0000000000001p-1075",
                Some(Floating::Double(f64::from_bits(1))),
            ),
            ("0x1.8p-1073", Some(Floating::Double(f64::from_bits(3)))),
            ("0.0", Some(Floating::Double(0.0))),
            ("0.0f", Some(Floating::Float(0.0))),
            ("0e999", Some(Floating::Double(0.0))),
            ("0x0p9999", Some(Floating::Double(0.0))),
            ("0x0.0p-9999f", Some(Floating::Float(0.0))),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let (lexeme, value) = parser
                .read(Opt(Literal))
                .expect("the literal reads")
                .expect("a literal starts the source");

            let carried = match expected {
                Some(value) => Value::Floating(value),
                None => Value::Other(lexeme),
            };
            assert_eq!(value, carried, "{source}");
        }
    }

    #[test]
    fn when_literal_with_each_integer_spelling_then_returns_its_integral_value() {
        let cases = [
            ("1.5", None),
            ("\"s\"", None),
            ("0", Some(Integral::Int(0))),
            ("123", Some(Integral::Int(123))),
            ("1_000", Some(Integral::Int(1000))),
            ("2147483647", Some(Integral::Int(i32::MAX))),
            ("0x1F", Some(Integral::Int(31))),
            ("0X7fffffff", Some(Integral::Int(i32::MAX))),
            ("0x80000000", Some(Integral::Int(i32::MIN))),
            ("0xFFFFFFFF", Some(Integral::Int(-1))),
            ("017", Some(Integral::Int(15))),
            ("037777777777", Some(Integral::Int(-1))),
            ("0b101", Some(Integral::Int(5))),
            (
                "0B11111111111111111111111111111111",
                Some(Integral::Int(-1)),
            ),
            ("1L", Some(Integral::Long(1))),
            ("1l", Some(Integral::Long(1))),
            ("2147483648L", Some(Integral::Long(2_147_483_648))),
            ("9223372036854775807L", Some(Integral::Long(i64::MAX))),
            ("0xFFFFFFFFFFFFFFFFL", Some(Integral::Long(-1))),
            ("0x8000000000000000L", Some(Integral::Long(i64::MIN))),
            ("01777777777777777777777L", Some(Integral::Long(-1))),
            ("0b10L", Some(Integral::Long(2))),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let (_, constant) = parser
                .read(Opt(Literal))
                .expect("the literal reads")
                .expect("a literal starts the source");

            let value = match constant {
                Value::Integral(value) => Some(value),
                Value::Floating(_) | Value::Other(_) | Value::Logged => None,
            };
            assert_eq!(value, expected, "{source}");
        }
    }

    #[test]
    fn when_negative_with_each_decimal_integer_then_returns_its_negated_value() {
        let cases = [
            ("-1", Integral::Int(-1)),
            ("- 1_0", Integral::Int(-10)),
            ("-2147483647", Integral::Int(-i32::MAX)),
            ("-2147483648", Integral::Int(i32::MIN)),
            ("-1L", Integral::Long(-1)),
            ("-2147483648l", Integral::Long(-2_147_483_648)),
            ("-9223372036854775808L", Integral::Long(i64::MIN)),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let (_, negative) = parser
                .read(Opt(Negative))
                .expect("the negative reads")
                .expect("a negative starts the source");

            let value = match negative {
                Signed::Negated(_, value) => Some(value),
                Signed::Logged => None,
            };
            assert_eq!(value, Some(expected), "{source}");
        }
    }
}
