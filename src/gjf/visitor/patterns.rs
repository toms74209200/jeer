use super::super::builder::{Op, Unformatted};
use super::declarations::{Declaration, declared_start};
use super::declared::{Declared, DeclaredName, DeclaredTree, DeclaredType, Typing};
use super::{BREAK, CLOSE, Direction, OPEN_PLUS_FOUR, SPACE_BREAK, Visitor, ZERO};
use crate::parser::grammar::Lexeme;
use crate::parser::modifiers::Modifiers;
use crate::parser::patterns::{Components, Pattern};

impl<'a> Visitor<'a> {
    pub(super) fn typed_pattern(&mut self, pattern: &'a Pattern) -> Result<(), Unformatted> {
        match pattern {
            Pattern::Any { underscore } => self.token(&underscore.token, ZERO, None),
            Pattern::Binding {
                modifiers,
                ty,
                rest,
                name,
            } => self.typed_binding(modifiers, DeclaredTree::pattern(ty, rest), name),
            Pattern::Record {
                ty,
                rest,
                components,
                ..
            } => self.typed_record_pattern(components, |visitor| {
                match DeclaredTree::pattern(ty, rest) {
                    DeclaredTree::Kept(ty) => visitor.typed_type_or_void(ty),
                    DeclaredTree::Dropped(_) => Ok(()),
                }
            }),
        }
    }

    pub(super) fn typed_binding(
        &mut self,
        modifiers: &'a Modifiers,
        ty: DeclaredTree<'a>,
        name: &'a Lexeme,
    ) -> Result<(), Unformatted> {
        let start = match ty {
            DeclaredTree::Kept(ty) => declared_start(&modifiers.modifiers, ty),
            DeclaredTree::Dropped(head) => {
                declared_start(&modifiers.modifiers, DeclaredType::Selected(head))
            }
        };
        self.builder.add(Op::Sync(start.start))?;
        self.typed_declared(Declared {
            kind: Declaration::Parameter,
            modifiers: Some((&modifiers.modifiers, Direction::Horizontal)),
            ty: Typing::Pattern(ty),
            name: Some(DeclaredName::Simple(name)),
            dimensions: &[],
            comma: None,
        })
    }

    pub(super) fn typed_record_pattern(
        &mut self,
        components: &'a Components,
        deconstruct: impl FnOnce(&mut Self) -> Result<(), Unformatted>,
    ) -> Result<(), Unformatted> {
        deconstruct(self)?;
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.token(&components.open.token, ZERO, None)?;
        self.builder.add(BREAK)?;
        let listed = components.listed.iter().flat_map(|(first, rest)| {
            std::iter::once((None, first))
                .chain(rest.iter().map(|(comma, pattern)| (Some(comma), pattern)))
        });
        for (comma, pattern) in listed {
            if let Some(comma) = comma {
                self.token(&comma.token, ZERO, None)?;
                self.builder.add(SPACE_BREAK)?;
            }
            self.typed_pattern(pattern)?;
        }
        self.builder.add(CLOSE)?;
        self.token(&components.close.token, ZERO, None)
    }
}
