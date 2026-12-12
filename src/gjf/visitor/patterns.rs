use super::super::builder::{Op, Unformatted};
use super::declarations::{Declaration, NODE, declared_start};
use super::declared::{Declared, DeclaredTree, DeclaredType};
use super::{BREAK, CLOSE, Direction, OPEN_PLUS_FOUR, SPACE_BREAK, Visitor, ZERO};
use crate::parser::grammar::Lexeme;
use crate::parser::modifiers::Modifiers;
use crate::parser::patterns::{Components, Pattern};
use crate::parser::syntax::Node;

impl<'a> Visitor<'a> {
    pub(super) fn typed_pattern(
        &mut self,
        pattern: &'a Pattern,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        match pattern {
            Pattern::Any { underscore } => self.token(&underscore.token, ZERO, None),
            Pattern::Binding {
                modifiers,
                ty,
                rest,
                name,
            } => self.typed_binding(modifiers, DeclaredTree::pattern(ty, rest), name, node),
            Pattern::Record {
                ty,
                rest,
                components,
                ..
            } => self.typed_record_pattern(components, node, |visitor, deconstructor| {
                match DeclaredTree::pattern(ty, rest) {
                    DeclaredTree::Kept(ty) => visitor.typed_type_or_void(ty, deconstructor),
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
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        let start = match ty {
            DeclaredTree::Kept(ty) => declared_start(&modifiers.modifiers, ty),
            DeclaredTree::Dropped(head) => {
                declared_start(&modifiers.modifiers, DeclaredType::Selected(head))
            }
        };
        self.builder.add(Op::Sync(start.start))?;
        for (modifiers_node, ty_node) in node
            .children
            .iter()
            .filter_map(NODE)
            .zip(node.children.iter().filter_map(NODE).skip(1))
            .take(1)
        {
            self.typed_declared(Declared {
                kind: Declaration::Parameter,
                modifiers: Some((&modifiers.modifiers, modifiers_node, Direction::Horizontal)),
                ty,
                ty_node,
                varargs: None,
                name: Some(name),
                dimensions: &[],
                node,
            })?;
        }
        Ok(())
    }

    pub(super) fn typed_record_pattern(
        &mut self,
        components: &'a Components,
        node: &'a Node,
        deconstruct: impl FnOnce(&mut Self, &'a Node) -> Result<(), Unformatted>,
    ) -> Result<(), Unformatted> {
        let parts: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
        let deconstructor = parts.get(1).ok_or(Unformatted::Deferred)?;
        deconstruct(self, deconstructor)?;
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.token(&components.open.token, ZERO, None)?;
        self.builder.add(BREAK)?;
        let listed = components.listed.iter().flat_map(|(first, rest)| {
            std::iter::once((None, first))
                .chain(rest.iter().map(|(comma, pattern)| (Some(comma), pattern)))
        });
        for ((comma, pattern), pattern_node) in listed.zip(parts.iter().skip(2)) {
            if let Some(comma) = comma {
                self.token(&comma.token, ZERO, None)?;
                self.builder.add(SPACE_BREAK)?;
            }
            self.typed_pattern(pattern, pattern_node)?;
        }
        self.builder.add(CLOSE)?;
        self.token(&components.close.token, ZERO, None)
    }
}
