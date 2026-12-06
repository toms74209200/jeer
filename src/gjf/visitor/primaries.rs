use super::super::builder::{Op, Unformatted};
use super::declarations::NODE;
use super::{SPACE, Visitor, ZERO};
use crate::lexer::token::{Punct, TokenKind};
use crate::parser::names::Read;
use crate::parser::operators::Operand;
use crate::parser::selectors::{Head, Qualident};
use crate::parser::syntax::{Element, Node};

impl<'a> Visitor<'a> {
    pub(super) fn typed_operand(
        &mut self,
        operand: &'a Operand,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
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
            Operand::Prefix(operator, operand) => {
                self.sync(node)?;
                self.token(&operator.token, ZERO, None)?;
                let signed = matches!(
                    operator.token.kind,
                    TokenKind::Punct(Punct::Minus | Punct::Plus)
                );
                let unary = match operand.as_ref() {
                    Operand::Prefix(..) => true,
                    Operand::Headed(head, rest) => {
                        rest.is_empty() && matches!(head.as_ref(), Head::Negative(..))
                    }
                    _ => false,
                };
                if signed && unary {
                    self.builder.add(SPACE)?;
                }
                for inner in node.children.iter().filter_map(NODE) {
                    self.typed_operand(operand, inner)?;
                }
                Ok(())
            }
            Operand::Postfix(operand, operator) => {
                self.sync(node)?;
                for inner in node.children.iter().filter_map(NODE) {
                    self.typed_operand(operand, inner)?;
                }
                self.token(&operator.token, ZERO, None)
            }
            Operand::Lambda(lambda, rest) if rest.is_empty() => self.typed_lambda(lambda, node),
            _ => self.scan(node),
        }
    }

    fn typed_head(&mut self, head: &'a Head, node: &'a Node) -> Result<(), Unformatted> {
        match head {
            Head::Literal(literal) | Head::This(literal, None) => {
                self.sync(node)?;
                self.token(&literal.token, ZERO, None)
            }
            Head::Switch(switch) => {
                self.builder.add(Op::Sync(switch.keyword.token.start))?;
                for (selector, block) in node
                    .children
                    .iter()
                    .filter_map(NODE)
                    .zip(node.children.iter().filter_map(NODE).skip(1))
                    .take(1)
                {
                    self.typed_switch(switch, selector, block)?;
                }
                Ok(())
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
