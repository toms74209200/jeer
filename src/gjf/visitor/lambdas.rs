use super::super::builder::{Op, Unformatted};
use super::super::output::BlankLine;
use super::declarations::{Declaration, NODE, field_annotation_direction};
use super::declared::{Declared, DeclaredTree, DeclaredType};
use super::expressions::lambda_start;
use super::statements::Collapse;
use super::{CLOSE, OPEN_PLUS_FOUR, OPEN_ZERO, SPACE, SPACE_BREAK, Visitor, ZERO};
use crate::parser::lambdas::{Body, Explicit, Lambda, Parameters};
use crate::parser::syntax::Node;

impl<'a> Visitor<'a> {
    pub(super) fn typed_lambda(
        &mut self,
        lambda: &'a Lambda,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        self.builder.add(Op::Sync(lambda_start(lambda).start))?;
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
                    let declared = Option::<(_, _)>::from(enclosed.as_ref())
                        .into_iter()
                        .flat_map(|(_, (first, rest))| {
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
            for point in self
                .hug_points
                .remove(&std::ptr::from_ref(lambda).addr())
                .into_iter()
            {
                self.builder.add(Op::HugPoint(point))?;
            }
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
                kind: Declaration::Local,
                modifiers: Some((
                    &parameter.modifiers.modifiers,
                    modifiers,
                    field_annotation_direction(&parameter.modifiers.modifiers),
                )),
                ty: DeclaredTree::Kept(DeclaredType::selected(
                    &parameter.declared,
                    &parameter.rest,
                )),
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
}
