use super::super::builder::Unformatted;
use crate::lexer::token::{Punct, TokenKind};
use crate::lexer::unicode_escapes::Translated;
use crate::parser::creators::{Inner, Instance};
use crate::parser::grammar::Lexeme;
use crate::parser::instanceof::{Bracketed, Referenced, Selected, Target, TestedType, TypeRest};
use crate::parser::literals::{Constant, Integral, Negated};
use crate::parser::modifiers::{
    Annotation, Argument, Arguments, ElementValue, Elements, Modifier, Modifiers,
};
use crate::parser::names::{self, Arrayed, BasicTerm, Generic, Read, Typed};
use crate::parser::operators::{Assigned, Branches, Conditioned, Operand, Operation};
use crate::parser::patterns::{Components, Pattern};
use crate::parser::selectors::{
    Call, Dotted, End, Head, Index, Invoked, Qualident, Qualified, Reference, Rest, Segment,
    Select, SuperSuffix,
};
use crate::parser::types::{
    Argument as TypeArgument, ArgumentType, Base, BaseKind, ClassType, CreatorArguments, Dimension,
    Member, NameKind, Type, TypeArguments, TypeName, TypeOrVoid,
};

mod floating;

const NO_PREC: u8 = 0;
const ASSIGN_PREC: u8 = 1;
const ASSIGNOP_PREC: u8 = 2;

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
            condition,
            branches: None,
        } => operation(condition, decoded),
        Conditioned {
            condition,
            branches: Some(Branches {
                then, otherwise, ..
            }),
        } => Ok(format!(
            "{} ? {} : {}",
            operation(condition, decoded)?,
            assigned(then, NO_PREC, decoded)?,
            expression(otherwise, decoded)?
        )),
    }
}

fn assigned(assigned: &Assigned, context: u8, decoded: &Translated) -> Result<String, Unformatted> {
    match assigned {
        Assigned {
            target,
            value: None,
        } => expression(target, decoded),
        Assigned {
            target,
            value: Some((operator, value)),
        } => {
            let own = match operator.token.kind {
                TokenKind::Punct(Punct::Assign) => ASSIGN_PREC,
                _ => ASSIGNOP_PREC,
            };
            let printed = format!(
                "{} {} {}",
                expression(target, decoded)?,
                decoded.decoded(operator.token.start, operator.token.end),
                self::assigned(value, own, decoded)?
            );
            Ok(match own < context {
                true => format!("({printed})"),
                false => printed,
            })
        }
    }
}

fn operation(operation: &Operation, decoded: &Translated) -> Result<String, Unformatted> {
    match operation {
        Operation::Operand(read) => operand(read, decoded),
        Operation::Binary(left, operator, right) => Ok(format!(
            "{} {} {}",
            self::operation(left, decoded)?,
            decoded.decoded(operator.token.start, operator.token.end),
            self::operation(right, decoded)?
        )),
        Operation::TypeTest(operand, _, target) => {
            let tested = |head: String,
                          arguments: &Option<Box<TypeArguments>>,
                          rest: &TypeRest,
                          referenced: &Option<Referenced>| {
                let printed =
                    type_rest(argued(head, arguments.as_deref(), decoded)?, rest, decoded)?;
                match referenced {
                    None => Ok(printed),
                    Some(Referenced { rest, postfixes }) => {
                        selected(printed, rest, decoded).map(|printed| {
                            postfixes.iter().fold(printed, |printed, operator| {
                                printed + &decoded.decoded(operator.token.start, operator.token.end)
                            })
                        })
                    }
                }
            };
            let tested_type = |ty: &TestedType| match ty {
                TestedType::Void(void) => cast_type(void.as_ref(), decoded),
                TestedType::Type {
                    ty,
                    arguments,
                    rest,
                    referenced,
                } => tested(typed(ty.as_ref(), decoded)?, arguments, rest, referenced),
            };
            Ok(format!(
                "{} instanceof {}",
                self::operation(operand, decoded)?,
                match target {
                    Target::Type(test) => match &test.ty {
                        TestedType::Type {
                            ty,
                            arguments: None,
                            rest,
                            referenced: None,
                        } if !test.modifiers.modifiers.is_empty() && !rest.selected.is_empty() => {
                            let annotations = modified(&test.modifiers, " ", decoded)?;
                            let Type { base, dimensions } = ty.as_ref();
                            let annotated = match dimensions.as_slice() {
                                [first, others @ ..] if first.annotations.is_empty() => format!(
                                    "{} {annotations}[]{}",
                                    typed(
                                        &Type {
                                            base: base.clone(),
                                            dimensions: Vec::new(),
                                        },
                                        decoded
                                    )?,
                                    bracketed(others, decoded)?
                                ),
                                _ => format!("{annotations}{}", typed(ty.as_ref(), decoded)?),
                            };
                            type_rest(annotated, rest, decoded)?
                        }
                        ty => format!(
                            "{}{}",
                            modified(&test.modifiers, " ", decoded)?,
                            tested_type(ty)?
                        ),
                    },
                    Target::Binding(test, name) => format!(
                        "{}{} {}",
                        modified(&test.modifiers, "\n", decoded)?,
                        tested_type(&test.ty)?,
                        decoded.decoded(name.token.start, name.token.end)
                    ),
                    Target::Record(test, components) => format!(
                        "{}{}",
                        tested_type(&test.ty)?,
                        deconstructed(components, decoded)?
                    ),
                }
            ))
        }
    }
}

fn modified(
    modifiers: &Modifiers,
    separator: &str,
    decoded: &Translated,
) -> Result<String, Unformatted> {
    let (annotations, flags) = modifiers.modifiers.iter().try_fold(
        (String::new(), String::new()),
        |(annotations, flags), modifier| match modifier {
            Modifier::Annotation(annotation) => Ok((
                format!(
                    "{annotations}{}{separator}",
                    self::annotation(annotation, decoded)?
                ),
                flags,
            )),
            Modifier::Keyword(keyword) => Ok((
                annotations,
                format!(
                    "{flags}{} ",
                    decoded.decoded(keyword.token.start, keyword.token.end)
                ),
            )),
        },
    )?;
    Ok(annotations + &flags)
}

fn deconstructed(components: &Components, decoded: &Translated) -> Result<String, Unformatted> {
    match &components.listed {
        None => Ok("()".to_owned()),
        Some((first, rest)) => std::iter::once(first)
            .chain(rest.iter().map(|(_, pattern)| pattern))
            .map(|pattern| self::pattern(pattern, decoded))
            .collect::<Result<Vec<String>, Unformatted>>()
            .map(|patterns| format!("({})", patterns.join(", "))),
    }
}

fn pattern(pattern: &Pattern, decoded: &Translated) -> Result<String, Unformatted> {
    let declared = |ty: &TypeOrVoid| match ty {
        TypeOrVoid::Type(Type {
            base:
                Base {
                    kind:
                        BaseKind::Class(ClassType {
                            name:
                                TypeName {
                                    kind: NameKind::Var,
                                    ..
                                },
                            ..
                        }),
                    ..
                },
            ..
        }) => Ok("/*missing*/".to_owned()),
        ty => cast_type(ty, decoded),
    };
    match pattern {
        Pattern::Any { underscore } => {
            Ok(decoded.decoded(underscore.token.start, underscore.token.end))
        }
        Pattern::Binding {
            modifiers,
            ty,
            rest,
            name,
        } => Ok(format!(
            "{}{} {}",
            modified(modifiers, "\n", decoded)?,
            type_rest(declared(ty)?, rest, decoded)?,
            decoded.decoded(name.token.start, name.token.end)
        )),
        Pattern::Record {
            modifiers: _,
            ty,
            rest,
            components,
        } => Ok(format!(
            "{}{}",
            type_rest(declared(ty)?, rest, decoded)?,
            deconstructed(components, decoded)?
        )),
    }
}

fn operand(operand: &Operand, decoded: &Translated) -> Result<String, Unformatted> {
    match operand {
        Operand::Prefix(operator, read) => self::operand(read, decoded).map(|read| {
            format!(
                "{}{read}",
                decoded.decoded(operator.token.start, operator.token.end)
            )
        }),
        Operand::Postfix(read, operator) => self::operand(read, decoded).map(|read| {
            format!(
                "{read}{}",
                decoded.decoded(operator.token.start, operator.token.end)
            )
        }),
        Operand::Cast(cast) => std::iter::once(&cast.ty)
            .chain(cast.bounds.iter().map(|(_, bound)| bound))
            .map(|ty| argument_type(ty.as_ref(), decoded))
            .collect::<Result<Vec<String>, Unformatted>>()
            .and_then(|types| {
                self::operand(&cast.operand, decoded)
                    .map(|operand| format!("({}){operand}", types.join(" & ")))
            }),
        Operand::Parenthesized(parenthesized, rest) => {
            assigned(&parenthesized.expression, NO_PREC, decoded)
                .and_then(|inner| selected(format!("({inner})"), rest, decoded))
        }
        Operand::Basic(basic) => match basic.as_ref() {
            BasicTerm::Primitive {
                keyword,
                dimensions,
                suffix: Some(_),
                rest,
            } => selected(
                format!(
                    "{}{}.class",
                    decoded.decoded(keyword.token.start, keyword.token.end),
                    "[]".repeat(dimensions.len())
                ),
                rest,
                decoded,
            ),
            BasicTerm::Void { keyword, rest, .. } => selected(
                format!(
                    "{}.class",
                    decoded.decoded(keyword.token.start, keyword.token.end)
                ),
                rest,
                decoded,
            ),
            BasicTerm::Primitive {
                keyword,
                dimensions,
                suffix: None,
                rest,
            } => selected(
                format!(
                    "{}{}",
                    decoded.decoded(keyword.token.start, keyword.token.end),
                    bracketed(dimensions, decoded)?
                ),
                rest,
                decoded,
            ),
        },
        Operand::Named(named) => {
            let names::Named { name, read, rest } = named.as_ref();
            let fielded = |fields: &[(Lexeme, Lexeme)]| {
                fields.iter().fold(
                    decoded.decoded(name.token.start, name.token.end),
                    |printed, (_, field)| {
                        format!(
                            "{printed}.{}",
                            decoded.decoded(field.token.start, field.token.end)
                        )
                    },
                )
            };
            match read {
                Read::Qualified(Qualident { segments, end }) => segments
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
                    .and_then(|selected| match end {
                        None => Ok(selected),
                        Some(End::Call(call)) => applied(selected, call, decoded),
                        Some(End::Dotted(_, qualified)) => match qualified.as_ref() {
                            Qualified::Invoked(Invoked {
                                arguments,
                                name,
                                call,
                            }) => applied(
                                format!(
                                    "{selected}.{}{}",
                                    explicit(arguments.as_ref(), decoded)?,
                                    decoded.decoded(name.token.start, name.token.end)
                                ),
                                call,
                                decoded,
                            ),
                            Qualified::This(this) => Ok(format!(
                                "{selected}.{}",
                                decoded.decoded(this.token.start, this.token.end)
                            )),
                            Qualified::Created(inner) => created(selected, inner, decoded),
                            Qualified::Super(keyword, suffix) => supered(
                                format!(
                                    "{selected}.{}",
                                    decoded.decoded(keyword.token.start, keyword.token.end)
                                ),
                                suffix,
                                decoded,
                            ),
                            _ => Err(Unformatted::Deferred),
                        },
                        Some(End::Index(Index { index, .. })) => assigned(index, NO_PREC, decoded)
                            .map(|index| format!("{selected}[{index}]")),
                    }),
                Read::ClassLiteral { fields, .. } => Ok(format!("{}.class", fielded(fields))),
                Read::Referenced { fields } => Ok(fielded(fields)),
                Read::Typed {
                    fields,
                    typed:
                        Typed::Array(Arrayed {
                            dimensions,
                            suffix: Some(_),
                            ..
                        }),
                } => Ok(format!(
                    "{}{}.class",
                    fielded(fields),
                    "[]".repeat(dimensions.len() + 1)
                )),
                Read::Typed {
                    fields,
                    typed:
                        Typed::Array(Arrayed {
                            first,
                            dimensions,
                            suffix: None,
                        }),
                } => Ok(format!(
                    "{}{}{}",
                    fielded(fields),
                    bracketed(std::slice::from_ref(first), decoded)?,
                    bracketed(dimensions, decoded)?
                )),
                Read::Typed {
                    fields,
                    typed:
                        Typed::Generic(Generic {
                            arguments,
                            members,
                            dimensions,
                        }),
                } => Ok(format!(
                    "{}{}",
                    members.iter().try_fold(
                        argued(fielded(fields), Some(arguments), decoded)?,
                        |printed, (_, (name, arguments))| argued(
                            format!(
                                "{printed}.{}",
                                decoded.decoded(name.token.start, name.token.end)
                            ),
                            arguments.as_ref(),
                            decoded,
                        ),
                    )?,
                    bracketed(dimensions, decoded)?
                )),
            }
            .and_then(|printed| selected(printed, rest, decoded))
        }
        Operand::Headed(head, rest) => match head.as_ref() {
            Head::Literal(Constant::Floating(_, value)) => Ok(floating::printed(*value)),
            Head::Literal(Constant::Integral(_, value)) | Head::Negative(_, Negated(_, value)) => {
                Ok(match value {
                    Integral::Int(value) => value.to_string(),
                    Integral::Long(value) => format!("{value}L"),
                })
            }
            Head::Literal(literal) => match literal.token.kind {
                TokenKind::True => Ok("true".to_owned()),
                TokenKind::False => Ok("false".to_owned()),
                TokenKind::Null => Ok("null".to_owned()),
                TokenKind::CharLiteral => Ok(format!("'{}'", quoted(literal, decoded))),
                TokenKind::StringLiteral | TokenKind::TextBlock => {
                    Ok(format!("\"{}\"", quoted(literal, decoded)))
                }
                _ => Err(Unformatted::Deferred),
            },
            Head::This(this, None) => Ok(decoded.decoded(this.token.start, this.token.end)),
            Head::Super(keyword, suffix) => supered(
                decoded.decoded(keyword.token.start, keyword.token.end),
                suffix,
                decoded,
            ),
            _ => Err(Unformatted::Deferred),
        }
        .and_then(|printed| selected(printed, rest, decoded)),
        _ => Err(Unformatted::Deferred),
    }
}

fn cast_type(ty: &TypeOrVoid, decoded: &Translated) -> Result<String, Unformatted> {
    match ty {
        TypeOrVoid::Void {
            annotations,
            keyword,
        } => annotated(annotations, decoded).map(|annotations| {
            format!(
                "{annotations}{}",
                decoded.decoded(keyword.token.start, keyword.token.end)
            )
        }),
        TypeOrVoid::Type(ty) => typed(ty, decoded),
    }
}

fn typed(ty: &Type, decoded: &Translated) -> Result<String, Unformatted> {
    let Type {
        base: Base { annotations, kind },
        dimensions,
    } = ty;
    Ok(format!(
        "{}{}{}",
        annotated(annotations, decoded)?,
        match kind {
            BaseKind::Primitive(keyword) => {
                decoded.decoded(keyword.token.start, keyword.token.end)
            }
            BaseKind::Class(ClassType {
                name,
                arguments,
                members,
            }) => members.iter().try_fold(
                argued(
                    decoded.decoded(name.lexeme.token.start, name.lexeme.token.end),
                    arguments.as_ref(),
                    decoded,
                )?,
                |printed,
                 Member {
                     annotations,
                     name,
                     arguments,
                     ..
                 }| {
                    argued(
                        format!(
                            "{printed}.{}{}",
                            annotated(annotations, decoded)?,
                            decoded.decoded(name.token.start, name.token.end)
                        ),
                        arguments.as_ref(),
                        decoded,
                    )
                },
            )?,
        },
        bracketed(dimensions, decoded)?
    ))
}

fn argued(
    printed: String,
    arguments: Option<&TypeArguments>,
    decoded: &Translated,
) -> Result<String, Unformatted> {
    match arguments {
        None => Ok(printed),
        Some(TypeArguments { first, rest, .. }) => std::iter::once(first.as_ref())
            .chain(rest.iter().map(|(_, argument)| argument))
            .map(|argument| match argument {
                TypeArgument::Type(ty) => argument_type(ty, decoded),
                TypeArgument::Wildcard {
                    annotations,
                    question,
                    bound,
                } => Ok(format!(
                    "{}{}{}",
                    annotated(annotations, decoded)?,
                    decoded.decoded(question.token.start, question.token.end),
                    match bound {
                        None => String::new(),
                        Some((keyword, ty)) => format!(
                            " {} {}",
                            decoded.decoded(keyword.token.start, keyword.token.end),
                            argument_type(ty, decoded)?
                        ),
                    }
                )),
            })
            .collect::<Result<Vec<String>, Unformatted>>()
            .map(|arguments| format!("{printed}<{}>", arguments.join(", "))),
    }
}

fn argument_type(ty: &ArgumentType, decoded: &Translated) -> Result<String, Unformatted> {
    let ArgumentType { ty, rest } = ty;
    type_rest(cast_type(ty, decoded)?, rest, decoded)
}

fn type_rest(
    printed: String,
    rest: &TypeRest,
    decoded: &Translated,
) -> Result<String, Unformatted> {
    let TypeRest {
        selected,
        bracketed,
    } = rest;
    let printed = selected.iter().try_fold(
        printed,
        |printed,
         Selected {
             type_annotations,
             name,
             arguments,
             ..
         }| {
            argued(
                format!(
                    "{printed}.{}{}",
                    annotated(type_annotations, decoded)?,
                    decoded.decoded(name.token.start, name.token.end)
                ),
                arguments.as_ref(),
                decoded,
            )
        },
    )?;
    match bracketed {
        None => Ok(printed),
        Some(Bracketed { first, dimensions }) => Ok(format!(
            "{printed}{}{}",
            self::bracketed(std::slice::from_ref(first), decoded)?,
            self::bracketed(dimensions, decoded)?
        )),
    }
}

fn bracketed(dimensions: &[Dimension], decoded: &Translated) -> Result<String, Unformatted> {
    match dimensions {
        [] => Ok(String::new()),
        [Dimension { annotations, .. }, rest @ ..] => Ok(format!(
            "{}{}",
            match annotations.as_slice() {
                [] => "[]".to_owned(),
                annotations => format!(" {}[]", annotated(annotations, decoded)?),
            },
            bracketed(rest, decoded)?
        )),
    }
}

fn annotated(annotations: &[Annotation], decoded: &Translated) -> Result<String, Unformatted> {
    match annotations {
        [] => Ok(String::new()),
        [first, rest @ ..] => Ok(format!(
            "{} {}",
            annotation(first, decoded)?,
            annotated(rest, decoded)?
        )),
    }
}

fn selected(printed: String, rest: &[Rest], decoded: &Translated) -> Result<String, Unformatted> {
    match rest {
        [] => Ok(printed),
        [Rest::Dotted(_, Dotted::Select(select)), rest @ ..] => {
            chosen(printed, select, decoded).and_then(|printed| selected(printed, rest, decoded))
        }
        [Rest::Index(Index { index, .. }), rest @ ..] => assigned(index, NO_PREC, decoded)
            .map(|index| format!("{printed}[{index}]"))
            .and_then(|printed| selected(printed, rest, decoded)),
        [Rest::Dotted(_, Dotted::Created(inner)), rest @ ..] => {
            created(printed, inner, decoded).and_then(|printed| selected(printed, rest, decoded))
        }
        [Rest::Reference(reference), rest @ ..] => referenced(printed, reference, decoded)
            .and_then(|printed| selected(printed, rest, decoded)),
        _ => Err(Unformatted::Deferred),
    }
}

fn chosen(printed: String, select: &Select, decoded: &Translated) -> Result<String, Unformatted> {
    match select {
        Select::Field(name) => Ok(format!(
            "{printed}.{}",
            decoded.decoded(name.token.start, name.token.end)
        )),
        Select::Invoked(Invoked {
            arguments,
            name,
            call,
        }) => applied(
            format!(
                "{printed}.{}{}",
                explicit(arguments.as_ref(), decoded)?,
                decoded.decoded(name.token.start, name.token.end)
            ),
            call,
            decoded,
        ),
    }
}

fn supered(
    printed: String,
    suffix: &SuperSuffix,
    decoded: &Translated,
) -> Result<String, Unformatted> {
    match suffix {
        SuperSuffix::Reference(reference) => referenced(printed, reference, decoded),
        SuperSuffix::Select(_, select) => chosen(printed, select, decoded),
        SuperSuffix::Call(call) => applied(printed, call, decoded),
    }
}

fn referenced(
    printed: String,
    reference: &Reference,
    decoded: &Translated,
) -> Result<String, Unformatted> {
    let Reference {
        arguments, name, ..
    } = reference;
    explicit(arguments.as_ref(), decoded).map(|arguments| {
        format!(
            "{printed}::{arguments}{}",
            decoded.decoded(name.token.start, name.token.end)
        )
    })
}

fn explicit(
    arguments: Option<&TypeArguments<ArgumentType>>,
    decoded: &Translated,
) -> Result<String, Unformatted> {
    match arguments {
        None => Ok(String::new()),
        Some(TypeArguments { first, rest, .. }) => std::iter::once(first.as_ref())
            .chain(rest.iter().map(|(_, argument)| argument))
            .map(|argument| argument_type(argument, decoded))
            .collect::<Result<Vec<String>, Unformatted>>()
            .map(|arguments| format!("<{}>", arguments.join(", "))),
    }
}

fn created(printed: String, inner: &Inner, decoded: &Translated) -> Result<String, Unformatted> {
    let Inner {
        new,
        arguments,
        instance:
            Instance {
                annotations,
                class:
                    ClassType {
                        name,
                        arguments: listed,
                        ..
                    },
                call,
                body,
            },
    } = inner;
    applied(
        format!(
            "{printed}.{} {}{}{}{}",
            decoded.decoded(new.token.start, new.token.end),
            explicit(arguments.as_ref(), decoded)?,
            annotated(annotations, decoded)?,
            decoded.decoded(name.lexeme.token.start, name.lexeme.token.end),
            match listed {
                None => String::new(),
                Some(CreatorArguments::Diamond { .. }) => "<>".to_owned(),
                Some(CreatorArguments::Arguments(listed)) => explicit(Some(listed), decoded)?,
            }
        ),
        call,
        decoded,
    )
    .map(|created| match body {
        None => created,
        Some(_) => format!("{created}{{\n"),
    })
}

fn applied(callee: String, call: &Call, decoded: &Translated) -> Result<String, Unformatted> {
    match &call.listed {
        None => Ok(format!("{callee}()")),
        Some((first, rest)) => std::iter::once(first.as_ref())
            .chain(rest.iter().map(|(_, argument)| argument))
            .map(|argument| assigned(argument, NO_PREC, decoded))
            .collect::<Result<Vec<String>, Unformatted>>()
            .map(|arguments| format!("{callee}({})", arguments.join(", "))),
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
