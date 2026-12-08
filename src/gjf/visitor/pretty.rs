use super::super::builder::Unformatted;
use crate::lexer::unicode_escapes::Translated;
use crate::parser::modifiers::{Annotation, Argument, Arguments, ElementValue, Elements};
use crate::parser::names::{self, Read};
use crate::parser::operators::{Conditioned, Operand, Operation};
use crate::parser::selectors::{Qualident, Segment};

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
        ElementValue::Expression(conditioned) => match conditioned.as_ref() {
            Conditioned {
                condition: Operation::Operand(Operand::Named(named)),
                branches: None,
            } => match named.as_ref() {
                names::Named {
                    name,
                    read:
                        Read::Qualified(Qualident {
                            segments,
                            end: None,
                        }),
                    rest,
                } if rest.is_empty() => segments.iter().try_fold(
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
                ),
                _ => Err(Unformatted::Deferred),
            },
            _ => Err(Unformatted::Deferred),
        },
    }
}
