use super::super::builder::{Op, Unformatted};
use super::expressions::{Arrayed, Braced, Creation, Parent, Spread, creation};
use super::{BREAK, CLOSE, FORCED, OPEN_PLUS_FOUR, OPEN_ZERO, SPACE, SPACE_BREAK, Visitor, ZERO};
use crate::parser::grammar::Lexeme;
use crate::parser::modifiers::{Annotation, Argued, Argument, Arguments, ElementValue, Elements};

#[derive(Clone, Copy)]
pub(super) enum AnnotationKind {
    Declaration,
    Type,
}

pub(super) enum Valued {
    NewArray,
    Other,
}

pub(super) fn valued(value: &ElementValue) -> Valued {
    match value {
        ElementValue::Array { .. } => Valued::NewArray,
        ElementValue::Expression(expression) => match creation(expression) {
            Creation::Initialized { .. } | Creation::Sized => Valued::NewArray,
            Creation::Other => Valued::Other,
        },
        ElementValue::Annotation(_) => Valued::Other,
    }
}

impl<'a> Visitor<'a> {
    pub(super) fn typed_annotation(
        &mut self,
        annotation: &'a Annotation,
        kind: AnnotationKind,
    ) -> Result<(), Unformatted> {
        self.builder.add(Op::Sync(annotation.at.token.start))?;
        let name = annotation.name.rest.iter().map(|(dot, field)| (dot, field));
        match Argued::from(annotation) {
            Argued::Bare | Argued::Unclosed(_) => {
                self.builder.add(OPEN_ZERO)?;
                self.token(&annotation.at.token, ZERO, None)?;
                self.builder
                    .add(Op::Sync(annotation.name.first.token.start))?;
                self.typed_names(&annotation.name.first.token, name)?;
                self.builder.add(CLOSE)
            }
            Argued::Closed(Arguments {
                open,
                listed: None,
                close,
            }) => {
                self.builder.add(OPEN_ZERO)?;
                self.token(&annotation.at.token, ZERO, None)?;
                self.builder
                    .add(Op::Sync(annotation.name.first.token.start))?;
                self.typed_names(&annotation.name.first.token, name)?;
                self.token(&open.token, ZERO, None)?;
                self.token(&close.token, ZERO, None)?;
                self.builder.add(CLOSE)
            }
            Argued::Closed(Arguments {
                open,
                listed: Some((Argument::Value(value), rest)),
                close,
            }) if rest.is_empty() => {
                let valued = valued(value);
                match valued {
                    Valued::NewArray => self.builder.add(OPEN_ZERO)?,
                    Valued::Other => self.builder.add(OPEN_PLUS_FOUR)?,
                }
                self.token(&annotation.at.token, ZERO, None)?;
                self.builder
                    .add(Op::Sync(annotation.name.first.token.start))?;
                self.typed_names(&annotation.name.first.token, name)?;
                self.token(&open.token, ZERO, None)?;
                if let Valued::Other = valued {
                    self.builder.add(BREAK)?;
                }
                self.typed_element_value(value, Parent::Annotation(kind))?;
                self.builder.add(CLOSE)?;
                self.token(&close.token, ZERO, None)
            }
            Argued::Closed(Arguments {
                open,
                listed: Some((first, rest)),
                close,
            }) => {
                let listed: Vec<(Option<&'a Lexeme>, &'a Argument)> =
                    std::iter::once((None, first))
                        .chain(rest.iter().map(|(comma, argument)| (Some(comma), argument)))
                        .collect();
                let separator = match listed.iter().any(|(_, argument)| {
                    matches!(
                        argument,
                        Argument::Pair {
                            value: ElementValue::Array { .. },
                            ..
                        }
                    )
                }) {
                    true => FORCED,
                    false => SPACE_BREAK,
                };
                self.builder.add(OPEN_ZERO)?;
                self.token(&annotation.at.token, ZERO, None)?;
                self.builder
                    .add(Op::Sync(annotation.name.first.token.start))?;
                self.typed_names(&annotation.name.first.token, name)?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.token(&open.token, ZERO, None)?;
                self.builder.add(BREAK)?;
                for (comma, argument) in listed {
                    if let Some(comma) = comma {
                        self.token(&comma.token, ZERO, None)?;
                        self.builder.add(separator.clone())?;
                    }
                    self.typed_annotation_argument(argument, kind)?;
                }
                self.token(&close.token, ZERO, None)?;
                self.builder.add(CLOSE)?;
                self.builder.add(CLOSE)
            }
        }
    }

    fn typed_annotation_argument(
        &mut self,
        argument: &'a Argument,
        kind: AnnotationKind,
    ) -> Result<(), Unformatted> {
        match argument {
            Argument::Pair {
                name,
                assign,
                value,
            } => {
                self.builder.add(Op::Sync(name.token.start))?;
                let valued = valued(value);
                match valued {
                    Valued::NewArray => self.builder.add(OPEN_ZERO)?,
                    Valued::Other => self.builder.add(OPEN_PLUS_FOUR)?,
                }
                self.token(&name.token, ZERO, None)?;
                self.builder.add(SPACE)?;
                self.token(&assign.token, ZERO, None)?;
                match valued {
                    Valued::NewArray => self.builder.add(SPACE)?,
                    Valued::Other => self.builder.add(SPACE_BREAK)?,
                }
                self.typed_element_value(value, Parent::Annotation(kind))?;
                self.builder.add(CLOSE)
            }
            Argument::Value(value) => self.typed_element_value(value, Parent::Annotation(kind)),
        }
    }

    pub(super) fn typed_element_value(
        &mut self,
        value: &'a ElementValue,
        parent: Parent,
    ) -> Result<(), Unformatted> {
        match value {
            ElementValue::Annotation(annotation) => {
                self.typed_annotation(annotation, AnnotationKind::Declaration)
            }
            ElementValue::Array {
                open,
                elements,
                close,
            } => {
                let spread = match elements {
                    Elements::Empty => Spread::Empty,
                    Elements::Comma(comma) => Spread::Comma(&comma.token),
                    Elements::Values {
                        first,
                        rest,
                        trailing,
                    } => Spread::Listed {
                        first: Arrayed::Value(first),
                        rest: rest
                            .iter()
                            .map(|(comma, value)| (&comma.token, Arrayed::Value(value)))
                            .collect(),
                        trailing: trailing.as_ref().map(|comma| &comma.token),
                    },
                };
                let braced = Braced {
                    open: &open.token,
                    elements: spread,
                    close: &close.token,
                };
                self.array_layout(braced, parent)
            }
            ElementValue::Expression(expression) => match creation(expression) {
                Creation::Initialized {
                    new,
                    base,
                    dimensions,
                    initializer,
                } => self.typed_initialized_array((new, base), dimensions, initializer, parent),
                Creation::Sized | Creation::Other => self.typed_conditioned(expression),
            },
        }
    }
}
