use super::super::builder::Unformatted;
use super::expressions::{Arrayed, Braced, Parent, Spread};
use super::{CLOSE, OPEN_PLUS_FOUR, OPEN_ZERO, SPACE, Visitor, ZERO};
use crate::parser::creators::{ArrayInitializer, Elements, Sized};
use crate::parser::grammar::Lexeme;
use crate::parser::types::{Base, CreatorArguments, Dimension};

impl<'a> Visitor<'a> {
    pub(super) fn typed_array_initializer(
        &mut self,
        initializer: &'a ArrayInitializer,
        parent: Parent,
    ) -> Result<(), Unformatted> {
        let elements = match &initializer.elements {
            Elements::Empty => Spread::Empty,
            Elements::Comma(comma) => Spread::Comma(&comma.token),
            Elements::Listed {
                first,
                rest,
                trailing,
            } => Spread::Listed {
                first: Arrayed::from(first.as_ref()),
                rest: rest
                    .iter()
                    .map(|(comma, value)| (&comma.token, Arrayed::from(value)))
                    .collect(),
                trailing: trailing.as_ref().map(|comma| &comma.token),
            },
        };
        let braced = Braced {
            open: &initializer.open.token,
            elements,
            close: &initializer.close.token,
        };
        self.array_layout(braced, parent)
    }

    pub(super) fn typed_initialized_array(
        &mut self,
        (new, base): (&'a Lexeme, &'a Base<CreatorArguments>),
        dimensions: (&'a Dimension, &'a [Dimension]),
        initializer: &'a ArrayInitializer,
        parent: Parent,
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
        self.typed_array_initializer(initializer, parent)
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
