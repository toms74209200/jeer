use super::super::builder::{Op, Unformatted};
use super::{Visitor, ZERO};
use crate::parser::names::Read;
use crate::parser::operators::{Assigned, Conditioned, Operand, Operation};
use crate::parser::selectors::{Head, Qualident};
use crate::parser::syntax::{Element, Node};

impl<'a> Visitor<'a> {
    pub(super) fn typed_expression(
        &mut self,
        assigned: &'a Assigned,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        match assigned {
            Assigned {
                target:
                    Conditioned {
                        condition: Operation::Operand(operand),
                        branches: None,
                    },
                value: None,
            } => self.typed_operand(operand, node),
            Assigned { .. } => self.scan(node),
        }
    }

    fn typed_operand(&mut self, operand: &'a Operand, node: &'a Node) -> Result<(), Unformatted> {
        match operand {
            Operand::Headed(head, rest) if rest.is_empty() => self.typed_head(head, node),
            Operand::Named(named)
                if named.rest.is_empty()
                    && matches!(
                        &named.read,
                        Read::Qualified(Qualident { segments, end: None }) if segments.is_empty()
                    ) =>
            {
                self.sync(node)?;
                self.token(&named.name.token, ZERO, None)
            }
            Operand::Parenthesized(parenthesized, rest) if rest.is_empty() => {
                self.sync(node)?;
                self.token(&parenthesized.open.token, ZERO, None)?;
                for inner in node.children.iter().filter_map(|child| match child {
                    Element::Node(inner) => Some(inner),
                    Element::Token(_) => None,
                }) {
                    self.typed_expression(&parenthesized.expression, inner)?;
                }
                self.token(&parenthesized.close.token, ZERO, None)
            }
            _ => self.scan(node),
        }
    }

    fn typed_head(&mut self, head: &'a Head, node: &'a Node) -> Result<(), Unformatted> {
        match head {
            Head::Literal(literal) | Head::This(literal, None) => {
                self.sync(node)?;
                self.token(&literal.token, ZERO, None)
            }
            Head::Negative(minus, literal) => {
                self.sync(node)?;
                self.token(&minus.token, ZERO, None)?;
                self.builder.add(Op::Token {
                    text: self.source[minus.token.end..literal.token.end].trim(),
                    comments_indent: ZERO,
                    trailing: None,
                })
            }
            _ => self.scan(node),
        }
    }
}
