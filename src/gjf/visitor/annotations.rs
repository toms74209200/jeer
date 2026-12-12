use super::super::builder::{Op, Unformatted};
use super::declarations::NODE;
use super::expressions::{Arrayed, Braced};
use super::{BREAK, CLOSE, FORCED, OPEN_PLUS_FOUR, OPEN_ZERO, SPACE, SPACE_BREAK, Visitor, ZERO};
use crate::parser::creators::Created;
use crate::parser::grammar::Lexeme;
use crate::parser::modifiers::{Annotation, Argued, Argument, Arguments, ElementValue, Elements};
use crate::parser::operators::{Conditioned, Operand, Operation};
use crate::parser::selectors::Head;
use crate::parser::syntax::Node;

enum Valued {
    NewArray,
    Other,
}

fn valued(value: &ElementValue) -> Valued {
    match value {
        ElementValue::Array { .. } => Valued::NewArray,
        ElementValue::Expression(expression) => match expression.as_ref() {
            Conditioned {
                condition: Operation::Operand(Operand::Headed(head, rest)),
                branches: None,
            } if rest.is_empty() => match head.as_ref() {
                Head::Created(creator) => match creator.created {
                    Created::Initialized { .. } | Created::Sized { .. } => Valued::NewArray,
                    Created::Class(_) => Valued::Other,
                },
                _ => Valued::Other,
            },
            _ => Valued::Other,
        },
        ElementValue::Annotation(_) => Valued::Other,
    }
}

impl<'a> Visitor<'a> {
    pub(super) fn typed_annotation(
        &mut self,
        annotation: &'a Annotation,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        self.builder.add(Op::Sync(annotation.at.token.start))?;
        let argument_nodes: Vec<&'a Node> = node
            .children
            .iter()
            .filter_map(NODE)
            .skip(1)
            .flat_map(|arguments| arguments.children.iter().filter_map(NODE))
            .collect();
        let name = annotation.name.rest.iter().map(|(dot, field)| (dot, field));
        match Argued::from(annotation) {
            Argued::Bare | Argued::Unclosed(_) => {
                self.builder.add(OPEN_ZERO)?;
                self.token(&annotation.at.token, ZERO, None)?;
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
                self.typed_names(&annotation.name.first.token, name)?;
                self.token(&open.token, ZERO, None)?;
                if let Valued::Other = valued {
                    self.builder.add(BREAK)?;
                }
                for value_node in argument_nodes.iter().take(1) {
                    self.typed_element_value(value, value_node, Some(1))?;
                }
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
                self.typed_names(&annotation.name.first.token, name)?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.token(&open.token, ZERO, None)?;
                self.builder.add(BREAK)?;
                for ((comma, argument), argument_node) in listed.into_iter().zip(argument_nodes) {
                    if let Some(comma) = comma {
                        self.token(&comma.token, ZERO, None)?;
                        self.builder.add(separator.clone())?;
                    }
                    self.typed_annotation_argument(argument, argument_node)?;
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
        node: &'a Node,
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
                for value_node in node.children.iter().filter_map(NODE).take(1) {
                    self.typed_element_value(value, value_node, Some(1))?;
                }
                self.builder.add(CLOSE)
            }
            Argument::Value(value) => self.typed_element_value(value, node, Some(1)),
        }
    }

    pub(super) fn typed_element_value(
        &mut self,
        value: &'a ElementValue,
        node: &'a Node,
        annotation_distance: Option<usize>,
    ) -> Result<(), Unformatted> {
        match value {
            ElementValue::Annotation(annotation) => self.typed_annotation(annotation, node),
            ElementValue::Array {
                open,
                elements,
                close,
            } => {
                let (values, commas, trailing): (Vec<&'a ElementValue>, Vec<&'a Lexeme>, bool) =
                    match elements {
                        Elements::Empty => (Vec::new(), Vec::new(), false),
                        Elements::Comma(comma) => (Vec::new(), vec![comma], true),
                        Elements::Values {
                            first,
                            rest,
                            trailing,
                        } => (
                            std::iter::once(first.as_ref())
                                .chain(rest.iter().map(|(_, value)| value))
                                .collect(),
                            rest.iter()
                                .map(|(comma, _)| comma)
                                .chain(trailing.iter())
                                .collect(),
                            trailing.is_some(),
                        ),
                    };
                let braced = Braced {
                    open: &open.token,
                    commas: commas.iter().map(|comma| &comma.token).collect(),
                    close: &close.token,
                    expressions: values
                        .iter()
                        .map(|value| Arrayed::Value(value))
                        .zip(node.children.iter().filter_map(NODE))
                        .collect(),
                    trailing_comma: trailing,
                };
                self.array_layout(
                    braced,
                    annotation_distance,
                    |visitor, index, element, nested| {
                        values.iter().skip(index).take(1).try_for_each(|value| {
                            visitor.typed_element_value(value, element, nested)
                        })
                    },
                )
            }
            ElementValue::Expression(expression) => self.typed_conditioned(expression, node),
        }
    }
}
