use super::super::builder::{Op, Unformatted};
use super::super::doc::BreakMode;
use super::declarations::NODE;
use super::expressions::Items;
use super::{CLOSE, OPEN_PLUS_FOUR, SPACE, SPACE_BREAK, Visitor, ZERO};
use crate::lexer::token::{Punct, TokenKind};
use crate::parser::grammar::Lexeme;
use crate::parser::operators::{Assigned, Conditioned, Operation};
use crate::parser::syntax::Node;

const PRECEDENCE: [(Punct, u8); 19] = [
    (Punct::PipePipe, 4),
    (Punct::AmpAmp, 5),
    (Punct::Pipe, 6),
    (Punct::Caret, 7),
    (Punct::Amp, 8),
    (Punct::EqEq, 9),
    (Punct::BangEq, 9),
    (Punct::Lt, 10),
    (Punct::Gt, 10),
    (Punct::LtEq, 10),
    (Punct::GtEq, 10),
    (Punct::LtLt, 11),
    (Punct::GtGt, 11),
    (Punct::GtGtGt, 11),
    (Punct::Plus, 12),
    (Punct::Minus, 12),
    (Punct::Star, 13),
    (Punct::Slash, 13),
    (Punct::Percent, 13),
];

enum Link<'a> {
    Operand(&'a Operation, &'a Node),
    Operator(&'a Lexeme),
}

fn chain<'a>(operation: &'a Operation, node: &'a Node, root: Option<u8>) -> Vec<Link<'a>> {
    match operation {
        Operation::Binary(left, operator, right)
            if PRECEDENCE.iter().any(|(punct, level)| {
                operator.token.kind == TokenKind::Punct(*punct) && Some(*level) == root
            }) =>
        {
            node.children
                .iter()
                .filter_map(NODE)
                .zip(node.children.iter().filter_map(NODE).skip(1))
                .take(1)
                .flat_map(|(left_node, right_node)| {
                    chain(left, left_node, root)
                        .into_iter()
                        .chain([Link::Operator(operator)])
                        .chain(chain(right, right_node, root))
                })
                .collect()
        }
        Operation::Operand(_) | Operation::Binary(..) | Operation::TypeTest(..) => {
            vec![Link::Operand(operation, node)]
        }
    }
}

impl<'a> Visitor<'a> {
    pub(super) fn typed_expression(
        &mut self,
        assigned: &'a Assigned,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        match &assigned.value {
            Some((operator, value)) => {
                self.sync(node)?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                for (variable, value_node) in node
                    .children
                    .iter()
                    .filter_map(NODE)
                    .zip(node.children.iter().filter_map(NODE).skip(1))
                    .take(1)
                {
                    self.typed_conditioned(&assigned.target, variable)?;
                    self.builder.add(SPACE)?;
                    self.token(&operator.token, ZERO, None)?;
                    self.builder.add(SPACE_BREAK)?;
                    self.typed_expression(value, value_node)?;
                }
                self.builder.add(CLOSE)
            }
            None => self.typed_conditioned(&assigned.target, node),
        }
    }

    fn typed_conditioned(
        &mut self,
        conditioned: &'a Conditioned,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        match &conditioned.branches {
            Some(branches) => {
                self.sync(node)?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                for ((condition, then), otherwise) in node
                    .children
                    .iter()
                    .filter_map(NODE)
                    .zip(node.children.iter().filter_map(NODE).skip(1))
                    .zip(node.children.iter().filter_map(NODE).skip(2))
                    .take(1)
                {
                    self.typed_operation(&conditioned.condition, condition)?;
                    self.builder.add(SPACE_BREAK)?;
                    self.token(&branches.question.token, ZERO, None)?;
                    self.builder.add(SPACE)?;
                    self.typed_expression(&branches.then, then)?;
                    self.builder.add(SPACE_BREAK)?;
                    self.token(&branches.colon.token, ZERO, None)?;
                    self.builder.add(SPACE)?;
                    self.typed_conditioned(&branches.otherwise, otherwise)?;
                }
                self.builder.add(CLOSE)
            }
            None => self.typed_operation(&conditioned.condition, node),
        }
    }

    fn typed_operation(
        &mut self,
        operation: &'a Operation,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        match operation {
            Operation::Operand(operand) => self.typed_operand(operand, node),
            Operation::Binary(_, operator, _) => {
                let root = PRECEDENCE
                    .iter()
                    .find(|(punct, _)| operator.token.kind == TokenKind::Punct(*punct))
                    .map(|(_, level)| *level);
                let links = chain(operation, node, root);
                let operands: Vec<(&'a Operation, &'a Node)> = links
                    .iter()
                    .filter_map(|link| match link {
                        Link::Operand(operand, operand_node) => Some((*operand, *operand_node)),
                        Link::Operator(_) => None,
                    })
                    .collect();
                let operators: Vec<&'a Lexeme> = links
                    .iter()
                    .filter_map(|link| match link {
                        Link::Operator(operator) => Some(*operator),
                        Link::Operand(..) => None,
                    })
                    .collect();
                let operand_nodes: Vec<&'a Node> = operands
                    .iter()
                    .map(|(_, operand_node)| *operand_node)
                    .collect();
                let mode = match self.short_items(&operand_nodes)? {
                    Items::Short => BreakMode::Fill,
                    Items::Long => BreakMode::Unified,
                };
                self.sync(node)?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                for (index, (operand, operand_node)) in operands.iter().enumerate() {
                    for operator in operators.iter().take(index).skip(index.saturating_sub(1)) {
                        self.builder.add(Op::Break {
                            mode,
                            flat: " ",
                            plus_indent: ZERO,
                            tag: None,
                        })?;
                        self.token(&operator.token, ZERO, None)?;
                        self.builder.add(SPACE)?;
                    }
                    self.typed_operation(operand, operand_node)?;
                }
                self.builder.add(CLOSE)
            }
            Operation::TypeTest(..) => self.scan(node),
        }
    }
}
