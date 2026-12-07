use super::super::builder::Unformatted;
use super::declarations::NODE;
use super::{
    BREAK, CLOSE, FILL_SPACE, OPEN_PLUS_FOUR, OPEN_ZERO, SPACE, SPACE_BREAK, Visitor, ZERO,
};
use crate::parser::grammar::Closing;
use crate::parser::modifiers::Annotation;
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
        match &base.kind {
            BaseKind::Primitive(keyword) => {
                self.type_annotations(&base.annotations, node)?;
                self.token(&keyword.token, ZERO, None)
            }
            BaseKind::Class(class) => self.typed_class_type(&base.annotations, class, node),
        }
    }

    fn type_annotations(
        &mut self,
        annotations: &'a [Annotation],
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        let annotation_nodes = node
            .children
            .iter()
            .filter_map(NODE)
            .filter(|child| child.kind == NodeKind::Annotation);
        for (_, annotation) in annotations.iter().zip(annotation_nodes) {
            self.annotation(annotation)?;
            self.builder.add(FILL_SPACE)?;
        }
        Ok(())
    }

    fn typed_class_type(
        &mut self,
        annotations: &'a [Annotation],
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
            && (class.members.is_empty() || class.arguments.is_none())
            && (class.members.is_empty() || annotations.is_empty());
        let last = class
            .members
            .last()
            .map_or(&class.arguments, |member| &member.arguments);
        match (plain, last) {
            (true, None) => self.typed_class_name(annotations, class, node),
            (true, Some(arguments)) => {
                let listed = std::iter::once((None, arguments.first.as_ref())).chain(
                    arguments
                        .rest
                        .iter()
                        .map(|(comma, argument)| (Some(comma), argument)),
                );
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.typed_class_name(annotations, class, node)?;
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

    fn typed_class_name(
        &mut self,
        annotations: &'a [Annotation],
        class: &'a ClassType<TypeArguments>,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        match class.members.is_empty() {
            true => {
                self.type_annotations(annotations, node)?;
                self.token(&class.name.lexeme.token, ZERO, None)
            }
            false => {
                let segments = self.segments(&node.children)?;
                self.selected(&segments)
            }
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
            } => {
                self.sync(node)?;
                self.type_annotations(annotations, node)?;
                self.builder.add(OPEN_ZERO)?;
                self.token(&question.token, ZERO, None)?;
                for ((keyword, bound), bound_node) in bound.iter().zip(
                    node.children
                        .iter()
                        .filter_map(NODE)
                        .skip(annotations.len()),
                ) {
                    self.builder.add(OPEN_PLUS_FOUR)?;
                    self.builder.add(SPACE)?;
                    self.token(&keyword.token, ZERO, None)?;
                    self.builder.add(SPACE_BREAK)?;
                    self.typed_argument_type(bound, bound_node)?;
                    self.builder.add(CLOSE)?;
                }
                self.builder.add(CLOSE)
            }
        }
    }

    pub(super) fn typed_argument_type(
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
            TypeOrVoid::Void {
                annotations,
                keyword,
            } => {
                self.sync(node)?;
                self.type_annotations(annotations, node)?;
                self.token(&keyword.token, ZERO, None)
            }
        }
    }
}
