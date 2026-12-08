use super::super::builder::Unformatted;
use crate::lexer::token::TokenKind;
use crate::lexer::unicode_escapes::Translated;
use crate::parser::grammar::Lexeme;
use crate::parser::literals::Constant;
use crate::parser::modifiers::{Annotation, Argument, Arguments, ElementValue, Elements};
use crate::parser::names::{self, Read};
use crate::parser::operators::{Assigned, Conditioned, Operand, Operation};
use crate::parser::selectors::{Call, End, Head, Invoked, Qualident, Qualified, Segment};

mod floating;

struct Integral {
    magnitude: i128,
    bits: u32,
    suffix: &'static str,
}

pub(super) fn annotation(
    annotation: &Annotation,
    decoded: &Translated,
) -> Result<String, Unformatted> {
    let annotation_type = std::iter::once(&annotation.name.first)
        .chain(annotation.name.rest.iter().map(|(_, id)| id))
        .map(|id| decoded.decoded(id.token.start, id.token.end))
        .collect::<Vec<String>>()
        .join(".");
    match &annotation.arguments {
        None | Some(Arguments { listed: None, .. }) => Ok(format!("@{annotation_type}")),
        Some(Arguments {
            listed: Some((first, rest)),
            ..
        }) => std::iter::once(first)
            .chain(rest.iter().map(|(_, argument)| argument))
            .map(|argument| match argument {
                Argument::Pair { name, value, .. } => element_value(value, decoded).map(|value| {
                    format!(
                        "{} = {value}",
                        decoded.decoded(name.token.start, name.token.end)
                    )
                }),
                Argument::Value(value) => element_value(value, decoded),
            })
            .collect::<Result<Vec<String>, Unformatted>>()
            .map(|arguments| format!("@{annotation_type}({})", arguments.join(", "))),
    }
}

fn element_value(value: &ElementValue, decoded: &Translated) -> Result<String, Unformatted> {
    match value {
        ElementValue::Annotation(nested) => annotation(nested, decoded),
        ElementValue::Array {
            elements: Elements::Empty | Elements::Comma(_),
            ..
        } => Ok("{}".to_owned()),
        ElementValue::Array {
            elements: Elements::Values { first, rest, .. },
            ..
        } => std::iter::once(first.as_ref())
            .chain(rest.iter().map(|(_, value)| value))
            .map(|value| element_value(value, decoded))
            .collect::<Result<Vec<String>, Unformatted>>()
            .map(|values| format!("{{{}}}", values.join(", "))),
        ElementValue::Expression(conditioned) => expression(conditioned, decoded),
    }
}

fn expression(conditioned: &Conditioned, decoded: &Translated) -> Result<String, Unformatted> {
    match conditioned {
        Conditioned {
            condition: Operation::Operand(Operand::Named(named)),
            branches: None,
        } => match named.as_ref() {
            names::Named {
                name,
                read: Read::Qualified(Qualident { segments, end }),
                rest,
            } if rest.is_empty() => segments
                .iter()
                .try_fold(
                    decoded.decoded(name.token.start, name.token.end),
                    |printed, (_, segment)| {
                        let Segment::Field(field) = segment else {
                            return Err(Unformatted::Deferred);
                        };
                        Ok(format!(
                            "{printed}.{}",
                            decoded.decoded(field.token.start, field.token.end)
                        ))
                    },
                )
                .and_then(|selected| {
                    let applied = |callee: String, call: &Call| {
                        call.listed
                            .iter()
                            .flat_map(|(first, rest)| {
                                std::iter::once(first.as_ref())
                                    .chain(rest.iter().map(|(_, argument)| argument))
                            })
                            .map(|argument| match argument {
                                Assigned {
                                    target,
                                    value: None,
                                } => expression(target, decoded),
                                Assigned { value: Some(_), .. } => Err(Unformatted::Deferred),
                            })
                            .collect::<Result<Vec<String>, Unformatted>>()
                            .map(|arguments| format!("{callee}({})", arguments.join(", ")))
                    };
                    match end {
                        None => Ok(selected),
                        Some(End::Call(call)) => applied(selected, call),
                        Some(End::Dotted(_, qualified)) => match qualified.as_ref() {
                            Qualified::Invoked(Invoked {
                                arguments: None,
                                name,
                                call,
                            }) => applied(
                                format!(
                                    "{selected}.{}",
                                    decoded.decoded(name.token.start, name.token.end)
                                ),
                                call,
                            ),
                            _ => Err(Unformatted::Deferred),
                        },
                        Some(End::Index(_)) => Err(Unformatted::Deferred),
                    }
                }),
            _ => Err(Unformatted::Deferred),
        },
        Conditioned {
            condition: Operation::Operand(Operand::Headed(head, rest)),
            branches: None,
        } if rest.is_empty() => match head.as_ref() {
            Head::Literal(Constant::Floating(_, value)) => Ok(floating::printed(*value)),
            Head::Literal(literal) => match literal.token.kind {
                TokenKind::IntegerLiteral => {
                    let Integral {
                        magnitude,
                        bits,
                        suffix,
                    } = integral(literal, decoded);
                    let shift = 128 - bits;
                    Ok(format!("{}{suffix}", (magnitude << shift) >> shift))
                }
                TokenKind::True => Ok("true".to_owned()),
                TokenKind::False => Ok("false".to_owned()),
                TokenKind::Null => Ok("null".to_owned()),
                TokenKind::CharLiteral => Ok(format!("'{}'", quoted(literal, decoded))),
                TokenKind::StringLiteral | TokenKind::TextBlock => {
                    Ok(format!("\"{}\"", quoted(literal, decoded)))
                }
                _ => Err(Unformatted::Deferred),
            },
            Head::Negative(_, literal) => {
                let Integral {
                    magnitude, suffix, ..
                } = integral(literal, decoded);
                Ok(format!("-{magnitude}{suffix}"))
            }
            _ => Err(Unformatted::Deferred),
        },
        _ => Err(Unformatted::Deferred),
    }
}

fn integral(literal: &Lexeme, decoded: &Translated) -> Integral {
    let spelled: Vec<char> = decoded
        .decoded(literal.token.start, literal.token.end)
        .chars()
        .filter(|&c| c != '_')
        .map(|c| c.to_ascii_lowercase())
        .collect();
    let (body, bits, suffix) = match spelled.as_slice() {
        [body @ .., 'l'] => (body, 64, "L"),
        body => (body, 32, ""),
    };
    let (radix, digits) = match body {
        ['0', 'x', digits @ ..] => (16, digits),
        ['0', 'b', digits @ ..] => (2, digits),
        ['0', digits @ ..] => (8, digits),
        digits => (10, digits),
    };
    Integral {
        magnitude: digits.iter().fold(0, |magnitude, digit| {
            magnitude * i128::from(radix) + digit.to_digit(radix).map_or(0, i128::from)
        }),
        bits,
        suffix,
    }
}

fn quoted(literal: &Lexeme, decoded: &Translated) -> String {
    let spelled: Vec<char> = decoded
        .decoded(literal.token.start, literal.token.end)
        .chars()
        .collect();
    crate::lexer::literal::string_value(&spelled)
        .encode_utf16()
        .map(|unit| match unit {
            0x08 => "\\b".to_owned(),
            0x0c => "\\f".to_owned(),
            0x0a => "\\n".to_owned(),
            0x0d => "\\r".to_owned(),
            0x09 => "\\t".to_owned(),
            0x27 => "\\'".to_owned(),
            0x22 => "\\\"".to_owned(),
            0x5c => "\\\\".to_owned(),
            0x20..=0x7e => char::from(unit as u8).to_string(),
            _ => format!("\\u{unit:04x}"),
        })
        .collect()
}
