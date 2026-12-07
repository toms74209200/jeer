use super::super::builder::{Op, Unformatted};
use super::super::doc::{BreakMode, Indent};
use super::super::output::BlankLine;
use super::declarations::{NODE, field_annotation_direction};
use super::statements::Collapse;
use super::{
    CLOSE, Direction, FILL, FILL_SPACE, OPEN_PLUS_FOUR, OPEN_ZERO, PLUS_FOUR, SPACE, SPACE_BREAK,
    Visitor, ZERO,
};

use crate::parser::grammar::Lexeme;
use crate::parser::lambdas::{Body, Explicit, Lambda, Parameters};
use crate::parser::modifiers::Annotation;
use crate::parser::syntax::{Node, NodeKind};
use crate::parser::types::{
    Base, BaseKind, ClassType, Dimension, NameKind, Type, TypeName, TypeOrVoid,
};

pub(super) struct Declared<'a> {
    pub(super) modifiers: Option<&'a Node>,
    pub(super) direction: Direction,
    pub(super) ty: &'a TypeOrVoid,
    pub(super) ty_node: &'a Node,
    pub(super) varargs: Option<(&'a [Annotation], &'a Lexeme)>,
    pub(super) name: Option<&'a Lexeme>,
    pub(super) dimensions: &'a [Dimension],
    pub(super) node: &'a Node,
}

impl<'a> Visitor<'a> {
    pub(super) fn typed_lambda(
        &mut self,
        lambda: &'a Lambda,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        self.sync(node)?;
        for (parameters, body) in node
            .children
            .iter()
            .filter_map(NODE)
            .zip(node.children.iter().filter_map(NODE).skip(1))
            .take(1)
        {
            match &lambda.parameters {
                Parameters::Single(name) => {
                    self.builder.add(OPEN_ZERO)?;
                    self.token(&name.token, ZERO, None)?;
                }
                Parameters::Implicit(enclosed) => {
                    self.builder.add(OPEN_PLUS_FOUR)?;
                    self.token(&enclosed.open.token, ZERO, None)?;
                    let (first, rest) = &enclosed.listed;
                    let names = std::iter::once((None, first)).chain(
                        rest.iter()
                            .map(|(comma, parameter)| (Some(comma), parameter)),
                    );
                    for (comma, parameter) in names {
                        if let Some(comma) = comma {
                            self.token(&comma.token, ZERO, None)?;
                            self.builder.add(SPACE_BREAK)?;
                        }
                        parameter
                            .name
                            .iter()
                            .try_for_each(|name| self.token(&name.token, ZERO, None))?;
                    }
                    self.token(&enclosed.close.token, ZERO, None)?;
                }
                Parameters::Explicit(enclosed) => {
                    self.builder.add(OPEN_PLUS_FOUR)?;
                    self.token(&enclosed.open.token, ZERO, None)?;
                    let declared = enclosed.listed.iter().flat_map(|(first, rest)| {
                        std::iter::once((None, first)).chain(
                            rest.iter()
                                .map(|(comma, parameter)| (Some(comma), parameter)),
                        )
                    });
                    for ((comma, parameter), parameter_node) in
                        declared.zip(parameters.children.iter().filter_map(NODE))
                    {
                        if let Some(comma) = comma {
                            self.token(&comma.token, ZERO, None)?;
                            self.builder.add(SPACE_BREAK)?;
                        }
                        self.typed_lambda_parameter(parameter, parameter_node)?;
                    }
                    self.token(&enclosed.close.token, ZERO, None)?;
                }
            }
            self.builder.add(CLOSE)?;
            self.builder.add(SPACE)?;
            self.token(&lambda.arrow.token, ZERO, None)?;
            match &lambda.body {
                Body::Block(block) => {
                    self.builder.add(OPEN_ZERO)?;
                    self.builder.add(SPACE)?;
                    self.typed_block(block, body, Collapse::Empty, BlankLine::No, BlankLine::No)?;
                }
                Body::Expression(expression) => {
                    self.builder.add(OPEN_PLUS_FOUR)?;
                    self.builder.add(SPACE_BREAK)?;
                    self.typed_expression(expression, body)?;
                }
            }
            self.builder.add(CLOSE)?;
        }
        Ok(())
    }

    fn typed_lambda_parameter(
        &mut self,
        parameter: &'a Explicit,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        for (modifiers, ty) in node
            .children
            .iter()
            .filter_map(NODE)
            .zip(node.children.iter().filter_map(NODE).skip(1))
            .take(1)
        {
            self.typed_declared(Declared {
                modifiers: Some(modifiers),
                direction: field_annotation_direction(modifiers),
                ty: &parameter.declared,
                ty_node: ty,
                varargs: parameter
                    .varargs
                    .as_ref()
                    .map(|(annotations, ellipsis)| (annotations.as_slice(), ellipsis)),
                name: parameter.name.as_ref(),
                dimensions: &parameter.dimensions,
                node,
            })?;
        }
        Ok(())
    }

    pub(super) fn typed_declared(&mut self, declared: Declared<'a>) -> Result<(), Unformatted> {
        let ty = declared.ty_node;
        let node = declared.node;
        {
            let type_break = self.builder.tag();
            let annotation_break = self.builder.tag();
            self.builder.add(OPEN_ZERO)?;
            let annotations = match declared.modifiers {
                Some(modifiers) => {
                    self.modifiers(modifiers, declared.direction, Some(annotation_break))?
                }
                None => Vec::new(),
            };
            self.builder.add(OPEN_PLUS_FOUR)?;
            self.builder.add(OPEN_ZERO)?;
            self.builder.add(OPEN_ZERO)?;
            self.inline_annotations(&annotations)?;
            if !annotations.is_empty() {
                self.builder.add(FILL_SPACE)?;
            }
            match declared.ty {
                TypeOrVoid::Type(Type {
                    base:
                        Base {
                            annotations,
                            kind:
                                BaseKind::Class(ClassType {
                                    name:
                                        TypeName {
                                            lexeme,
                                            kind: NameKind::Var,
                                        },
                                    arguments: None,
                                    members,
                                }),
                        },
                    ..
                }) if annotations.is_empty() && members.is_empty() => {
                    self.token(&lexeme.token, ZERO, None)?;
                }
                TypeOrVoid::Type(typed) => {
                    for base in ty
                        .children
                        .iter()
                        .filter_map(NODE)
                        .take(1)
                        .filter(|_| !typed.dimensions.is_empty())
                        .chain(std::iter::once(ty).filter(|_| typed.dimensions.is_empty()))
                    {
                        self.typed_base(&typed.base, base)?;
                    }
                    self.builder.add(OPEN_PLUS_FOUR)?;
                    self.typed_dimensions(&typed.dimensions, ty)?;
                    self.lambda_varargs(declared.varargs, node)?;
                    self.builder.add(CLOSE)?;
                }
                TypeOrVoid::Void { .. } => {
                    self.scan(ty)?;
                    self.builder.add(OPEN_PLUS_FOUR)?;
                    self.lambda_varargs(declared.varargs, node)?;
                    self.builder.add(CLOSE)?;
                }
            }
            self.builder.add(CLOSE)?;
            self.builder.add(Op::Break {
                mode: BreakMode::Fill,
                flat: " ",
                plus_indent: ZERO,
                tag: Some(type_break),
            })?;
            self.builder.add(Op::Open(Indent::If(
                type_break,
                Box::new(PLUS_FOUR),
                Box::new(ZERO),
            )))?;
            declared
                .name
                .iter()
                .try_for_each(|name| self.token(&name.token, ZERO, None))?;
            self.typed_dimensions(declared.dimensions, node)?;
            self.builder.add(CLOSE)?;
            self.builder.add(CLOSE)?;
            self.builder.add(CLOSE)?;
            self.builder.add(CLOSE)?;
        }
        Ok(())
    }

    fn lambda_varargs(
        &mut self,
        varargs: Option<(&'a [Annotation], &'a Lexeme)>,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        if let Some((annotations, ellipsis)) = varargs {
            match annotations.is_empty() {
                true => self.builder.add(FILL)?,
                false => {
                    self.builder.add(FILL_SPACE)?;
                    for (index, annotation) in node
                        .children
                        .iter()
                        .filter_map(NODE)
                        .skip(2)
                        .filter(|child| child.kind == NodeKind::Annotation)
                        .enumerate()
                    {
                        if index > 0 {
                            self.builder.add(FILL_SPACE)?;
                        }
                        self.annotation(annotation)?;
                    }
                    self.builder.add(FILL_SPACE)?;
                }
            }
            self.token(&ellipsis.token, ZERO, None)?;
        }
        Ok(())
    }
}
