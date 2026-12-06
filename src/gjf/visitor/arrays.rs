use super::super::builder::Unformatted;
use super::declarations::NODE;
use super::expressions::Braced;
use super::{CLOSE, FILL, FILL_SPACE, OPEN_PLUS_FOUR, OPEN_ZERO, SPACE, Visitor, ZERO};
use crate::parser::creators::{ArrayInitializer, Elements, Sized};
use crate::parser::declarations::Initializer;
use crate::parser::grammar::Lexeme;
use crate::parser::syntax::{Node, NodeKind};
use crate::parser::types::Dimension;

impl<'a> Visitor<'a> {
    pub(super) fn typed_array_initializer(
        &mut self,
        initializer: &'a ArrayInitializer,
        node: &'a Node,
        annotation_distance: Option<usize>,
    ) -> Result<(), Unformatted> {
        let (values, commas, trailing): (Vec<&'a Initializer>, Vec<&'a Lexeme>, bool) =
            match &initializer.elements {
                Elements::Empty => (Vec::new(), Vec::new(), false),
                Elements::Comma(comma) => (Vec::new(), vec![comma], true),
                Elements::Listed {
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
            open: &initializer.open.token,
            commas: commas.iter().map(|comma| &comma.token).collect(),
            close: &initializer.close.token,
            expressions: node.children.iter().filter_map(NODE).collect(),
            trailing_comma: trailing,
        };
        self.array_layout(
            braced,
            annotation_distance,
            |visitor, index, element, nested| {
                values
                    .iter()
                    .skip(index)
                    .take(1)
                    .try_for_each(|value| match value {
                        Initializer::Array(array) => {
                            visitor.typed_array_initializer(array, element, nested)
                        }
                        Initializer::Expression(expression) => {
                            visitor.typed_expression(expression, element)
                        }
                    })
            },
        )
    }

    pub(super) fn typed_initialized_array(
        &mut self,
        new: &'a Lexeme,
        dimensions: (&'a Dimension, &'a [Dimension]),
        initializer: &'a ArrayInitializer,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        self.sync(node)?;
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.token(&new.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        for (ty, initializer_node) in node
            .children
            .iter()
            .filter_map(NODE)
            .zip(node.children.iter().filter_map(NODE).skip(1))
            .take(1)
        {
            for base in ty.children.iter().filter_map(NODE).take(1) {
                self.scan(base)?;
            }
            self.builder.add(OPEN_ZERO)?;
            self.typed_dimensions(std::iter::once(dimensions.0).chain(dimensions.1), ty)?;
            self.builder.add(CLOSE)?;
            self.builder.add(CLOSE)?;
            self.builder.add(SPACE)?;
            self.typed_array_initializer(initializer, initializer_node, None)?;
        }
        Ok(())
    }

    pub(super) fn typed_sized_array(
        &mut self,
        new: &'a Lexeme,
        sized: (&'a Sized, &'a [Sized]),
        empty: &'a [Dimension],
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        self.sync(node)?;
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.token(&new.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        let parts: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
        for base in parts.iter().take(1) {
            self.scan(base)?;
        }
        self.builder.add(OPEN_ZERO)?;
        for (dimension, dimension_node) in std::iter::once(sized.0)
            .chain(sized.1)
            .zip(parts.iter().skip(1))
        {
            match dimension.annotations.is_empty() {
                true => self.builder.add(FILL)?,
                false => {
                    self.builder.add(FILL_SPACE)?;
                    for (index, annotation) in dimension_node
                        .children
                        .iter()
                        .filter_map(NODE)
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
            self.token(&dimension.open.token, ZERO, None)?;
            for size in dimension_node
                .children
                .iter()
                .filter_map(NODE)
                .filter(|child| child.kind != NodeKind::Annotation)
            {
                self.typed_expression(&dimension.size, size)?;
            }
            self.token(&dimension.close.token, ZERO, None)?;
        }
        self.typed_dimensions(empty, node)?;
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)
    }
}
