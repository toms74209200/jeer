use super::super::builder::Unformatted;
use super::expressions::{Arrayed, Braced};
use super::{CLOSE, OPEN_PLUS_FOUR, OPEN_ZERO, SPACE, Visitor, ZERO};
use crate::parser::creators::{ArrayInitializer, Elements, Sized};
use crate::parser::declarations::Initializer;
use crate::parser::grammar::Lexeme;
use crate::parser::types::{Base, CreatorArguments, Dimension};

impl<'a> Visitor<'a> {
    pub(super) fn typed_array_initializer(
        &mut self,
        initializer: &'a ArrayInitializer,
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
            expressions: values.iter().map(|value| Arrayed::from(*value)).collect(),
            trailing_comma: trailing,
        };
        self.array_layout(braced, annotation_distance, |visitor, index, nested| {
            values
                .iter()
                .skip(index)
                .take(1)
                .try_for_each(|value| match value {
                    Initializer::Array(array) => visitor.typed_array_initializer(array, nested),
                    Initializer::Expression(expression) => visitor.typed_expression(expression),
                })
        })
    }

    pub(super) fn typed_initialized_array(
        &mut self,
        (new, base): (&'a Lexeme, &'a Base<CreatorArguments>),
        dimensions: (&'a Dimension, &'a [Dimension]),
        initializer: &'a ArrayInitializer,
    ) -> Result<(), Unformatted> {
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.token(&new.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        self.typed_base(base)?;
        self.builder.add(OPEN_ZERO)?;
        self.typed_dimensions(std::iter::once(dimensions.0).chain(dimensions.1))?;
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        self.builder.add(SPACE)?;
        self.typed_array_initializer(initializer, None)
    }

    pub(super) fn typed_sized_array(
        &mut self,
        (new, base): (&'a Lexeme, &'a Base<CreatorArguments>),
        sized: (&'a Sized, &'a [Sized]),
        empty: &'a [Dimension],
    ) -> Result<(), Unformatted> {
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.token(&new.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        self.typed_base(base)?;
        self.builder.add(OPEN_ZERO)?;
        for dimension in std::iter::once(sized.0).chain(sized.1) {
            self.bracket_annotations(&dimension.annotations)?;
            self.token(&dimension.open.token, ZERO, None)?;
            self.typed_expression(&dimension.size)?;
            self.token(&dimension.close.token, ZERO, None)?;
        }
        for dimension in empty {
            self.bracket_annotations(&dimension.annotations)?;
            self.token(&dimension.open.token, ZERO, None)?;
            self.token(&dimension.close.token, ZERO, None)?;
        }
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)
    }
}
