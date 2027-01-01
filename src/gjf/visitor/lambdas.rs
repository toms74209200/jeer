use super::super::builder::{Op, Unformatted};
use super::super::output::BlankLine;
use super::declarations::{BlockNode, Declaration, field_annotation_direction};
use super::declared::{Declared, DeclaredName, DeclaredType, Typing};
use super::expressions::lambda_start;
use super::statements::Collapse;
use super::{CLOSE, OPEN_PLUS_FOUR, OPEN_ZERO, SPACE, SPACE_BREAK, Visitor, ZERO};
use crate::parser::lambdas::{Body, Lambda, Parameters};

impl<'a> Visitor<'a> {
    pub(super) fn typed_lambda(&mut self, lambda: &'a Lambda) -> Result<(), Unformatted> {
        self.builder.add(Op::Sync(lambda_start(lambda).start))?;
        match &lambda.parameters {
            Parameters::Single(name) => {
                self.builder.add(OPEN_ZERO)?;
                self.typed_declared(Declared {
                    kind: Declaration::Local,
                    modifiers: None,
                    ty: Typing::Inferred,
                    name: Some(DeclaredName::Simple(name)),
                    dimensions: &[],
                    comma: None,
                })?;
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
                    self.typed_declared(Declared {
                        kind: Declaration::Local,
                        modifiers: None,
                        ty: Typing::Inferred,
                        name: parameter.name.as_ref().map(DeclaredName::Simple),
                        dimensions: &parameter.dimensions,
                        comma: None,
                    })?;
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
                for (comma, parameter) in declared {
                    if let Some(comma) = comma {
                        self.token(&comma.token, ZERO, None)?;
                        self.builder.add(SPACE_BREAK)?;
                    }
                    self.typed_declared(Declared {
                        kind: Declaration::Local,
                        modifiers: Some((
                            &parameter.modifiers.modifiers,
                            field_annotation_direction(&parameter.modifiers.modifiers),
                        )),
                        ty: Typing::Split {
                            ty: DeclaredType::selected(&parameter.declared, &parameter.rest),
                            varargs: parameter
                                .varargs
                                .as_ref()
                                .map(|(annotations, _)| annotations.as_slice()),
                        },
                        name: parameter.name.as_ref().map(DeclaredName::Simple),
                        dimensions: (&parameter.dimensions).into(),
                        comma: None,
                    })?;
                }
                self.token(&enclosed.close.token, ZERO, None)?;
            }
        }
        self.builder.add(CLOSE)?;
        self.builder.add(SPACE)?;
        self.op(&lambda.arrow.token)?;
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
                self.in_expression(|visitor| {
                    visitor.typed_block(
                        BlockNode::Statements(block),
                        Collapse::Empty,
                        BlankLine::No,
                        BlankLine::No,
                    )
                })?;
            }
            Body::Expression(expression) => {
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.builder.add(SPACE_BREAK)?;
                self.typed_expression(expression)?;
            }
        }
        self.builder.add(CLOSE)
    }
}
