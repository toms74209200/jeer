use super::super::builder::{Op, Unformatted};
use super::super::doc::BreakMode;
use super::declarations::NODE;
use super::declared::{DeclaredHead, DeclaredType};
use super::expressions::Items;
use super::types::{ANNOTATION, TypeAnnotations};
use super::{CLOSE, OPEN_PLUS_FOUR, OPEN_ZERO, SPACE, SPACE_BREAK, Visitor, ZERO};
use crate::lexer::token::{Punct, TokenKind};
use crate::parser::grammar::Lexeme;
use crate::parser::instanceof::{Target, TestedType};
use crate::parser::operators::{Assigned, Conditioned, Operation};
use crate::parser::syntax::{Node, NodeKind};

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

type Operated<'a> = (&'a Operation, &'a Node);

type Infix<'a> = (Operated<'a>, Vec<(&'a Lexeme, Operated<'a>)>);

fn infix<'a>(operation: &'a Operation, node: &'a Node, root: Option<u8>) -> Infix<'a> {
    match operation {
        Operation::Binary(left, operator, right)
            if PRECEDENCE.iter().any(|(punct, level)| {
                operator.token.kind == TokenKind::Punct(*punct) && Some(*level) == root
            }) =>
        {
            split(left, operator, right, node, root)
        }
        Operation::Operand(_) | Operation::Binary(..) | Operation::TypeTest(..) => {
            ((operation, node), Vec::new())
        }
    }
}

fn split<'a>(
    left: &'a Operation,
    operator: &'a Lexeme,
    right: &'a Operation,
    node: &'a Node,
    root: Option<u8>,
) -> Infix<'a> {
    let sides = node
        .children
        .iter()
        .filter_map(NODE)
        .zip(node.children.iter().filter_map(NODE).skip(1));
    sides
        .map(|(left_node, right_node)| {
            let (first, before) = infix(left, left_node, root);
            let (second, after) = infix(right, right_node, root);
            let rest = before
                .into_iter()
                .chain([(operator, second)])
                .chain(after)
                .collect();
            (first, rest)
        })
        .next()
        .unwrap_or(((left, node), Vec::new()))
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

    pub(super) fn typed_conditioned(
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
            Operation::Binary(left, operator, right) => {
                let root = PRECEDENCE
                    .iter()
                    .find(|(punct, _)| operator.token.kind == TokenKind::Punct(*punct))
                    .map(|(_, level)| *level);
                let ((first, first_node), rest) = split(left, operator, right, node, root);
                let operand_nodes: Vec<&'a Node> = std::iter::once(first_node)
                    .chain(rest.iter().map(|(_, (_, operand_node))| *operand_node))
                    .collect();
                let mode = match self.short_items(&operand_nodes)? {
                    Items::Short => BreakMode::Fill,
                    Items::Long => BreakMode::Unified,
                };
                self.sync(node)?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.typed_operation(first, first_node)?;
                for (operator, (operand, operand_node)) in rest {
                    self.builder.add(Op::Break {
                        mode,
                        flat: " ",
                        plus_indent: ZERO,
                        tag: None,
                    })?;
                    self.token(&operator.token, ZERO, None)?;
                    self.builder.add(SPACE)?;
                    self.typed_operation(operand, operand_node)?;
                }
                self.builder.add(CLOSE)
            }
            Operation::TypeTest(left, keyword, Target::Type(tested)) => match &tested.ty {
                TestedType::Void(void) => self.typed_type_test(
                    left,
                    keyword,
                    node,
                    |visitor, annotation_nodes, target| {
                        visitor.type_annotations(
                            TypeAnnotations::Paired(
                                tested
                                    .modifiers
                                    .modifiers
                                    .iter()
                                    .filter_map(ANNOTATION)
                                    .zip(annotation_nodes)
                                    .collect(),
                            ),
                            target,
                        )?;
                        visitor.typed_type_or_void(void.as_ref(), target)
                    },
                ),
                TestedType::Type {
                    ty,
                    arguments,
                    rest,
                    referenced: None,
                } if tested.modifiers.modifiers.is_empty() => {
                    self.typed_type_test(left, keyword, node, |visitor, _, target| {
                        visitor.typed_type_or_void(
                            DeclaredType::Selected(DeclaredHead::Tested {
                                ty: ty.as_ref(),
                                arguments: arguments.as_deref(),
                                rest,
                            }),
                            target,
                        )
                    })
                }
                TestedType::Type {
                    ty,
                    arguments: None,
                    rest,
                    referenced: None,
                } if rest.selected.is_empty() && rest.bracketed.is_none() => self.typed_type_test(
                    left,
                    keyword,
                    node,
                    |visitor, annotation_nodes, target| {
                        visitor.typed_type_annotated_by(
                            TypeAnnotations::Paired(
                                tested
                                    .modifiers
                                    .modifiers
                                    .iter()
                                    .filter_map(ANNOTATION)
                                    .zip(annotation_nodes)
                                    .collect(),
                            ),
                            ty.as_ref(),
                            target,
                        )
                    },
                ),
                TestedType::Type {
                    ty,
                    arguments,
                    rest,
                    referenced: Some(referenced),
                } => self.typed_type_test(left, keyword, node, |visitor, _, target| {
                    visitor.typed_type_or_void(
                        DeclaredType::Referenced {
                            head: DeclaredHead::new(ty.as_ref(), arguments.as_deref(), rest),
                            referenced,
                        },
                        target,
                    )
                }),
                TestedType::Type {
                    ty,
                    arguments,
                    rest,
                    referenced: None,
                } => self.typed_type_test(
                    left,
                    keyword,
                    node,
                    |visitor, annotation_nodes, target| {
                        visitor.typed_tested_type(
                            tested
                                .modifiers
                                .modifiers
                                .iter()
                                .filter_map(ANNOTATION)
                                .zip(annotation_nodes)
                                .collect(),
                            ty.as_ref(),
                            arguments.as_deref(),
                            rest,
                            target,
                        )
                    },
                ),
            },
            Operation::TypeTest(left, keyword, Target::Binding(tested, name)) => self
                .typed_type_test(left, keyword, node, |visitor, _, pattern| {
                    visitor.typed_binding(
                        &tested.modifiers,
                        DeclaredType::tested(&tested.ty),
                        name,
                        pattern,
                    )
                }),
            Operation::TypeTest(left, keyword, Target::Record(tested, components)) => self
                .typed_type_test(left, keyword, node, |visitor, _, pattern| {
                    visitor.typed_record_pattern(components, pattern, |visitor, deconstructor| {
                        visitor.typed_type_or_void(DeclaredType::tested(&tested.ty), deconstructor)
                    })
                }),
        }
    }

    fn typed_type_test(
        &mut self,
        left: &'a Operation,
        keyword: &'a Lexeme,
        node: &'a Node,
        visit: impl FnOnce(&mut Self, Vec<&'a Node>, &'a Node) -> Result<(), Unformatted>,
    ) -> Result<(), Unformatted> {
        let parts: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
        let (expression, rest) = parts.split_first().ok_or(Unformatted::Deferred)?;
        let (target, modifiers) = rest.split_last().ok_or(Unformatted::Deferred)?;
        self.sync(node)?;
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.typed_operation(left, expression)?;
        self.builder.add(SPACE_BREAK)?;
        self.builder.add(OPEN_ZERO)?;
        self.token(&keyword.token, ZERO, None)?;
        self.builder.add(SPACE_BREAK)?;
        let annotation_nodes: Vec<&'a Node> = modifiers
            .iter()
            .flat_map(|modifiers| modifiers.children.iter().filter_map(NODE))
            .filter(|child| child.kind == NodeKind::Annotation)
            .collect();
        visit(self, annotation_nodes, target)?;
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)
    }
}
