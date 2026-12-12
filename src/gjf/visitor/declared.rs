use super::super::builder::{Op, Unformatted};
use super::super::doc::{BreakMode, Indent};
use super::declarations::{Declaration, NODE};
use super::ends::{named_end, type_end};
use super::types::{annotated_start, base_start};
use super::{
    CLOSE, Direction, FILL, FILL_SPACE, OPEN_PLUS_FOUR, OPEN_ZERO, PLUS_FOUR, Visitor, ZERO,
};
use crate::lexer::token::Token;
use crate::parser::grammar::{Closing, Lexeme};
use crate::parser::instanceof::{Referenced, TestedType, TypeRest};
use crate::parser::modifiers::{Annotation, Modifier};
use crate::parser::syntax::{Node, NodeKind};
use crate::parser::types::{
    Base, BaseKind, ClassType, Dimension, NameKind, Type, TypeArguments, TypeName, TypeOrVoid,
};

#[derive(Clone, Copy)]
pub(super) enum DeclaredHead<'a> {
    Type(&'a Type),
    Tested {
        ty: &'a Type,
        arguments: Option<&'a TypeArguments>,
        rest: &'a TypeRest,
    },
}

#[derive(Clone, Copy)]
pub(super) enum DeclaredType<'a> {
    Void {
        annotations: &'a [Annotation],
        keyword: &'a Lexeme,
    },
    Selected(DeclaredHead<'a>),
    Referenced {
        head: DeclaredHead<'a>,
        referenced: &'a Referenced,
    },
}

impl<'a> DeclaredType<'a> {
    pub(super) fn selected(ty: &'a TypeOrVoid, rest: &'a TypeRest) -> Self {
        match ty {
            TypeOrVoid::Type(ty) => DeclaredType::Selected(DeclaredHead::new(ty, None, rest)),
            void @ TypeOrVoid::Void { .. } => void.into(),
        }
    }
}

impl<'a> From<&'a TypeOrVoid> for DeclaredType<'a> {
    fn from(ty: &'a TypeOrVoid) -> Self {
        match ty {
            TypeOrVoid::Void {
                annotations,
                keyword,
            } => DeclaredType::Void {
                annotations,
                keyword,
            },
            TypeOrVoid::Type(ty) => DeclaredType::Selected(DeclaredHead::Type(ty)),
        }
    }
}

impl<'a> DeclaredType<'a> {
    pub(super) fn tested(ty: &'a TestedType) -> Self {
        match ty {
            TestedType::Void(void) => void.as_ref().into(),
            TestedType::Type {
                ty,
                arguments,
                rest,
                referenced: None,
            } => DeclaredType::Selected(DeclaredHead::new(ty.as_ref(), arguments.as_deref(), rest)),
            TestedType::Type {
                ty,
                arguments,
                rest,
                referenced: Some(referenced),
            } => DeclaredType::Referenced {
                head: DeclaredHead::new(ty.as_ref(), arguments.as_deref(), rest),
                referenced,
            },
        }
    }
}

impl<'a> DeclaredType<'a> {
    pub(super) fn start(self) -> &'a Token {
        match self {
            DeclaredType::Void {
                annotations,
                keyword,
            } => annotated_start(annotations, keyword),
            DeclaredType::Selected(head) | DeclaredType::Referenced { head, .. } => head.start(),
        }
    }
}

impl<'a> DeclaredHead<'a> {
    pub(super) fn start(self) -> &'a Token {
        match self {
            DeclaredHead::Type(ty) | DeclaredHead::Tested { ty, .. } => base_start(&ty.base),
        }
    }

    pub(super) fn end(self) -> &'a Token {
        let (ty, arguments, selected, bracketed) = match self {
            DeclaredHead::Type(ty) => (ty, None, None, None),
            DeclaredHead::Tested {
                ty,
                arguments,
                rest,
            } => (ty, arguments, rest.selected.last(), rest.bracketed.as_ref()),
        };
        match (bracketed, selected, arguments) {
            (Some(bracketed), ..) => {
                &bracketed
                    .dimensions
                    .last()
                    .unwrap_or(&bracketed.first)
                    .close
                    .token
            }
            (None, Some(selected), _) => named_end(&selected.name, selected.arguments.as_ref()),
            (
                None,
                None,
                Some(TypeArguments {
                    close: Closing::Whole(close) | Closing::Split(close),
                    ..
                }),
            ) => &close.token,
            (None, None, None) => type_end(ty),
        }
    }

    pub(super) fn new(
        ty: &'a Type,
        arguments: Option<&'a TypeArguments>,
        rest: &'a TypeRest,
    ) -> Self {
        match arguments {
            None if rest.selected.is_empty() && rest.bracketed.is_none() => DeclaredHead::Type(ty),
            _ => DeclaredHead::Tested {
                ty,
                arguments,
                rest,
            },
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum DeclaredTree<'a> {
    Kept(DeclaredType<'a>),
    Dropped(DeclaredHead<'a>),
}

impl<'a> DeclaredTree<'a> {
    pub(super) fn pattern(ty: &'a TypeOrVoid, rest: &'a TypeRest) -> Self {
        match DeclaredType::selected(ty, rest) {
            DeclaredType::Selected(
                head @ (DeclaredHead::Type(Type {
                    base:
                        Base {
                            kind:
                                BaseKind::Class(ClassType {
                                    name:
                                        TypeName {
                                            kind: NameKind::Var,
                                            ..
                                        },
                                    ..
                                }),
                            ..
                        },
                    ..
                })
                | DeclaredHead::Tested {
                    ty:
                        Type {
                            base:
                                Base {
                                    kind:
                                        BaseKind::Class(ClassType {
                                            name:
                                                TypeName {
                                                    kind: NameKind::Var,
                                                    ..
                                                },
                                            ..
                                        }),
                                    ..
                                },
                            ..
                        },
                    ..
                }),
            ) => DeclaredTree::Dropped(head),
            ty => DeclaredTree::Kept(ty),
        }
    }
}

pub(super) struct Declared<'a> {
    pub(super) kind: Declaration,
    pub(super) modifiers: Option<(&'a [Modifier], &'a Node, Direction)>,
    pub(super) ty: DeclaredTree<'a>,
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
            let annotated = declared.modifiers.is_some_and(|(_, modifiers, _)| {
                self.split_modifiers(modifiers)
                    .0
                    .iter()
                    .filter_map(NODE)
                    .next()
                    .is_some()
            });
            match (declared.kind, annotated) {
                (Declaration::Parameter, true) => self.builder.add(OPEN_PLUS_FOUR)?,
                (Declaration::Parameter | Declaration::Local, _) => {
                    self.builder.add(OPEN_ZERO)?;
                }
            }
            let annotations = match declared.modifiers {
                Some((typed, modifiers, direction)) => {
                    self.typed_modifiers(typed, modifiers, direction, Some(annotation_break))?
                }
                None => Vec::new(),
            };
            let named_var = declared
                .name
                .is_some_and(|name| &self.source[name.token.start..name.token.end] == "var");
            let (typed, trailing) = match declared.ty {
                DeclaredTree::Kept(ty) => (Some(ty), (declared.dimensions, node)),
                DeclaredTree::Dropped(
                    head @ DeclaredHead::Type(Type {
                        base:
                            Base {
                                kind:
                                    BaseKind::Class(ClassType {
                                        arguments: None,
                                        members,
                                        ..
                                    }),
                                ..
                            },
                        dimensions,
                    }),
                ) if members.is_empty() && dimensions.is_empty() => (
                    Some(DeclaredType::Selected(head)),
                    (declared.dimensions, node),
                ),
                DeclaredTree::Dropped(head) if !named_var => (
                    Some(DeclaredType::Selected(head)),
                    (declared.dimensions, node),
                ),
                DeclaredTree::Dropped(head) => {
                    let (dropped, depth) = match head {
                        DeclaredHead::Type(dropped) => (dropped, 0),
                        DeclaredHead::Tested {
                            ty: dropped, rest, ..
                        } => (
                            dropped,
                            rest.selected.len() + usize::from(rest.bracketed.is_some()),
                        ),
                    };
                    let leading = match &dropped.base.kind {
                        BaseKind::Class(ClassType {
                            arguments: None,
                            members,
                            ..
                        }) if members.is_empty() => dropped
                            .dimensions
                            .split(|dimension| !dimension.annotations.is_empty())
                            .next()
                            .unwrap_or_default(),
                        _ => &[],
                    };
                    let dimensions_node = std::iter::successors(Some(ty), |level| {
                        level.children.iter().find_map(NODE)
                    })
                    .nth(depth)
                    .ok_or(Unformatted::Deferred)?;
                    (None, (leading, dimensions_node))
                }
            };
            match typed {
                Some(_) => self.builder.add(OPEN_PLUS_FOUR)?,
                None => self.builder.add(OPEN_ZERO)?,
            }
            self.builder.add(OPEN_ZERO)?;
            self.builder.add(OPEN_ZERO)?;
            self.inline_annotations(&annotations)?;
            if !annotations.is_empty() {
                self.builder.add(FILL_SPACE)?;
            }
            match typed {
                None => {}
                Some(DeclaredType::Selected(DeclaredHead::Type(typed))) => match typed {
                    Type {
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
                                        arguments,
                                        members,
                                    }),
                            },
                        dimensions,
                    } if annotations.is_empty()
                        && (!named_var
                            || arguments.is_none()
                                && members.is_empty()
                                && dimensions.is_empty()) =>
                    {
                        self.token(&lexeme.token, ZERO, None)?;
                    }
                    typed => {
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
                },
                Some(DeclaredType::Selected(DeclaredHead::Tested {
                    ty:
                        Type {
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
                                            ..
                                        }),
                                },
                            ..
                        },
                    ..
                })) if annotations.is_empty() && !named_var => {
                    self.token(&lexeme.token, ZERO, None)?;
                }
                Some(DeclaredType::Selected(DeclaredHead::Tested {
                    ty: tested,
                    arguments,
                    rest,
                })) => {
                    let base = match &rest.bracketed {
                        Some(_) => ty
                            .children
                            .iter()
                            .find_map(NODE)
                            .ok_or(Unformatted::Deferred)?,
                        None => ty,
                    };
                    self.typed_selected_type(Vec::new(), tested, arguments, &rest.selected, base)?;
                    self.builder.add(OPEN_PLUS_FOUR)?;
                    self.typed_dimensions(
                        rest.bracketed.iter().flat_map(|bracketed| {
                            std::iter::once(&bracketed.first).chain(&bracketed.dimensions)
                        }),
                        ty,
                    )?;
                    self.declared_varargs(declared.varargs, node)?;
                    self.builder.add(CLOSE)?;
                }
                Some(referenced @ DeclaredType::Referenced { .. }) => {
                    self.typed_type_or_void(referenced, ty)?;
                }
                Some(void @ DeclaredType::Void { .. }) => {
                    self.typed_type_or_void(void, ty)?;
                    self.builder.add(OPEN_PLUS_FOUR)?;
                    self.declared_varargs(declared.varargs, node)?;
                    self.builder.add(CLOSE)?;
                }
            }
            self.builder.add(CLOSE)?;
            if typed.is_some() {
                self.builder.add(Op::Break {
                    mode: BreakMode::Fill,
                    flat: " ",
                    plus_indent: ZERO,
                    tag: Some(type_break),
                })?;
            }
            self.builder.add(Op::Open(Indent::If(
                type_break,
                Box::new(PLUS_FOUR),
                Box::new(ZERO),
            )))?;
            declared
                .name
                .iter()
                .try_for_each(|name| self.token(&name.token, ZERO, None))?;
            self.typed_dimensions(trailing.0, trailing.1)?;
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
