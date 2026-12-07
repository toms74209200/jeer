use super::super::builder::Unformatted;
use super::declarations::NODE;
use super::{BREAK, CLOSE, OPEN_PLUS_FOUR, OPEN_ZERO, SPACE, SPACE_BREAK, Visitor, ZERO};
use crate::parser::grammar::Closing;
use crate::parser::syntax::{Node, NodeKind};
use crate::parser::types::{
    Argument, ArgumentType, Base, BaseKind, ClassType, Type, TypeArguments, TypeOrVoid,
};

impl<'a> Visitor<'a> {
    pub(super) fn typed_type(&mut self, ty: &'a Type, node: &'a Node) -> Result<(), Unformatted> {
        match ty.dimensions.is_empty() {
            true => self.typed_base(&ty.base, node),
            false => {
                self.sync(node)?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                for base in node.children.iter().filter_map(NODE).take(1) {
                    self.typed_base(&ty.base, base)?;
                }
                self.typed_dimensions(&ty.dimensions, node)?;
                self.builder.add(CLOSE)
            }
        }
    }

    pub(super) fn typed_base(
        &mut self,
        base: &'a Base<TypeArguments>,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        self.sync(node)?;
        match base {
            Base {
                kind: BaseKind::Primitive(keyword),
                annotations,
            } if annotations.is_empty() => self.token(&keyword.token, ZERO, None),
            Base {
                kind: BaseKind::Class(class),
                annotations,
            } if annotations.is_empty() => self.typed_class_type(class, node),
            Base { .. } => self.scan(node),
        }
    }

    fn typed_class_type(
        &mut self,
        class: &'a ClassType<TypeArguments>,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        let plain = class
            .members
            .iter()
            .all(|member| member.annotations.is_empty())
            && class
                .members
                .iter()
                .rev()
                .skip(1)
                .all(|member| member.arguments.is_none())
            && (class.members.is_empty() || class.arguments.is_none());
        let last = class
            .members
            .last()
            .map_or(&class.arguments, |member| &member.arguments);
        match (plain, last) {
            (true, None) => {
                let segments = self.segments(&node.children)?;
                self.selected(&segments)
            }
            (true, Some(arguments)) => {
                let segments = self.segments(&node.children)?;
                let listed = std::iter::once((None, arguments.first.as_ref())).chain(
                    arguments
                        .rest
                        .iter()
                        .map(|(comma, argument)| (Some(comma), argument)),
                );
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.selected(&segments)?;
                self.token(&arguments.open.token, ZERO, None)?;
                self.builder.add(BREAK)?;
                self.builder.add(OPEN_ZERO)?;
                for arguments_node in node
                    .children
                    .iter()
                    .filter_map(NODE)
                    .filter(|child| child.kind == NodeKind::TypeArguments)
                    .take(1)
                {
                    for ((comma, argument), argument_node) in listed
                        .clone()
                        .zip(arguments_node.children.iter().filter_map(NODE))
                    {
                        if let Some(comma) = comma {
                            self.token(&comma.token, ZERO, None)?;
                            self.builder.add(SPACE_BREAK)?;
                        }
                        self.typed_argument(argument, argument_node)?;
                    }
                }
                self.builder.add(CLOSE)?;
                self.builder.add(CLOSE)?;
                match &arguments.close {
                    Closing::Whole(close) | Closing::Split(close) => {
                        self.token(&close.token, ZERO, None)
                    }
                }
            }
            (false, _) => self.scan(node),
        }
    }

    fn typed_argument(
        &mut self,
        argument: &'a Argument,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        match argument {
            Argument::Type(argument) => self.typed_argument_type(argument, node),
            Argument::Wildcard {
                annotations,
                question,
                bound,
            } if annotations.is_empty() => {
                self.sync(node)?;
                self.builder.add(OPEN_ZERO)?;
                self.token(&question.token, ZERO, None)?;
                for ((keyword, bound), bound_node) in
                    bound.iter().zip(node.children.iter().filter_map(NODE))
                {
                    self.builder.add(OPEN_PLUS_FOUR)?;
                    self.builder.add(SPACE)?;
                    self.token(&keyword.token, ZERO, None)?;
                    self.builder.add(SPACE_BREAK)?;
                    self.typed_argument_type(bound, bound_node)?;
                    self.builder.add(CLOSE)?;
                }
                self.builder.add(CLOSE)
            }
            Argument::Wildcard { .. } => self.scan(node),
        }
    }

    fn typed_argument_type(
        &mut self,
        argument: &'a ArgumentType,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        match argument {
            ArgumentType { ty, rest } if rest.selected.is_empty() && rest.bracketed.is_none() => {
                self.typed_type_or_void(ty, node)
            }
            ArgumentType { .. } => self.scan(node),
        }
    }

    pub(super) fn typed_type_or_void(
        &mut self,
        ty: &'a TypeOrVoid,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        match ty {
            TypeOrVoid::Type(ty) => self.typed_type(ty, node),
            TypeOrVoid::Void { .. } => self.scan(node),
        }
    }
}
