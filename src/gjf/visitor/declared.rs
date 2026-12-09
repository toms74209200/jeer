use super::super::builder::{Op, Unformatted};
use super::super::doc::{BreakMode, Indent};
use super::declarations::NODE;
use super::{
    CLOSE, Direction, FILL, FILL_SPACE, OPEN_PLUS_FOUR, OPEN_ZERO, PLUS_FOUR, Visitor, ZERO,
};
use crate::parser::grammar::Lexeme;
use crate::parser::modifiers::{Annotation, Modifier};
use crate::parser::syntax::{Node, NodeKind};
use crate::parser::types::{
    Base, BaseKind, ClassType, Dimension, NameKind, Type, TypeName, TypeOrVoid,
};

pub(super) struct Declared<'a> {
    pub(super) modifiers: Option<(&'a [Modifier], &'a Node, Direction)>,
    pub(super) ty: &'a TypeOrVoid,
    pub(super) ty_node: &'a Node,
    pub(super) varargs: Option<(&'a [Annotation], &'a Lexeme)>,
    pub(super) name: Option<&'a Lexeme>,
    pub(super) dimensions: &'a [Dimension],
    pub(super) node: &'a Node,
}

impl<'a> Visitor<'a> {
    pub(super) fn typed_declared(&mut self, declared: Declared<'a>) -> Result<(), Unformatted> {
        let ty = declared.ty_node;
        let node = declared.node;
        {
            let type_break = self.builder.tag();
            let annotation_break = self.builder.tag();
            self.builder.add(OPEN_ZERO)?;
            let annotations = match declared.modifiers {
                Some((typed, modifiers, direction)) => {
                    self.typed_modifiers(typed, modifiers, direction, Some(annotation_break))?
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
                    self.declared_varargs(declared.varargs, node)?;
                    self.builder.add(CLOSE)?;
                }
                TypeOrVoid::Void { .. } => {
                    self.scan(ty)?;
                    self.builder.add(OPEN_PLUS_FOUR)?;
                    self.declared_varargs(declared.varargs, node)?;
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

    fn declared_varargs(
        &mut self,
        varargs: Option<(&'a [Annotation], &'a Lexeme)>,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        if let Some((annotations, ellipsis)) = varargs {
            match annotations.is_empty() {
                true => self.builder.add(FILL)?,
                false => {
                    self.builder.add(FILL_SPACE)?;
                    for (index, (annotation, annotation_node)) in annotations
                        .iter()
                        .zip(
                            node.children
                                .iter()
                                .filter_map(NODE)
                                .skip(2)
                                .filter(|child| child.kind == NodeKind::Annotation),
                        )
                        .enumerate()
                    {
                        if index > 0 {
                            self.builder.add(FILL_SPACE)?;
                        }
                        self.typed_annotation(annotation, annotation_node)?;
                    }
                    self.builder.add(FILL_SPACE)?;
                }
            }
            self.token(&ellipsis.token, ZERO, None)?;
        }
        Ok(())
    }
}
