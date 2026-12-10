use super::super::builder::Unformatted;
use super::declarations::NODE;
use super::declared::{DeclaredHead, DeclaredType};
use super::primaries::Primary;
use super::selectors;
use super::{
    BREAK, CLOSE, FILL_SPACE, OPEN_PLUS_FOUR, OPEN_ZERO, SPACE, SPACE_BREAK, Visitor, ZERO,
};
use crate::parser::grammar::Closing;
use crate::parser::instanceof::TypeRest;
use crate::parser::modifiers::{Annotation, Modifier};
use crate::parser::syntax::{Element, Node, NodeKind};
use crate::parser::types::{
    Argument, ArgumentType, Base, BaseKind, ClassType, CreatorArguments, Type, TypeArguments,
    TypeOrVoid,
};

pub(super) const TYPE_ARGUMENTS: for<'n> fn(&'n Element) -> Option<&'n Node> = |item| match item {
    Element::Node(
        node @ Node {
            kind: NodeKind::TypeArguments,
            ..
        },
    ) => Some(node),
    Element::Node(_) | Element::Token(_) => None,
};

pub(super) const ANNOTATION: for<'m> fn(&'m Modifier) -> Option<&'m Annotation> =
    |modifier| match modifier {
        Modifier::Annotation(annotation) => Some(annotation),
        Modifier::Keyword(_) => None,
    };

pub(super) enum TypeAnnotations<'a> {
    Own(&'a [Annotation]),
    Paired(Vec<(&'a Annotation, &'a Node)>),
}

pub(super) trait TypedArgument<'a> {
    fn typed(&'a self, visitor: &mut Visitor<'a>, node: &'a Node) -> Result<(), Unformatted>;
}

impl<'a> TypedArgument<'a> for Argument {
    fn typed(&'a self, visitor: &mut Visitor<'a>, node: &'a Node) -> Result<(), Unformatted> {
        visitor.typed_argument(self, node)
    }
}

impl<'a> TypedArgument<'a> for ArgumentType {
    fn typed(&'a self, visitor: &mut Visitor<'a>, node: &'a Node) -> Result<(), Unformatted> {
        visitor.typed_argument_type(self, node)
    }
}

pub(super) trait ClassArguments<'a> {
    fn typed_parameterized<C>(
        &'a self,
        visitor: &mut Visitor<'a>,
        annotations: TypeAnnotations<'a>,
        class: &'a ClassType<C>,
        node: &'a Node,
    ) -> Result<(), Unformatted>;
}

impl<'a, X: TypedArgument<'a>> ClassArguments<'a> for TypeArguments<X> {
    fn typed_parameterized<C>(
        &'a self,
        visitor: &mut Visitor<'a>,
        annotations: TypeAnnotations<'a>,
        class: &'a ClassType<C>,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        let arguments_node = node
            .children
            .iter()
            .find_map(TYPE_ARGUMENTS)
            .ok_or(Unformatted::Deferred)?;
        visitor.builder.add(OPEN_PLUS_FOUR)?;
        visitor.typed_class_name(annotations, class, node)?;
        visitor.typed_type_arguments(self, arguments_node)
    }
}

impl<'a, X: TypedArgument<'a>> ClassArguments<'a> for CreatorArguments<X> {
    fn typed_parameterized<C>(
        &'a self,
        visitor: &mut Visitor<'a>,
        annotations: TypeAnnotations<'a>,
        class: &'a ClassType<C>,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        match self {
            CreatorArguments::Diamond { open, close } => {
                visitor.typed_class_name(annotations, class, node)?;
                visitor.token(&open.token, ZERO, None)?;
                visitor.token(&close.token, ZERO, None)
            }
            CreatorArguments::Arguments(arguments) => {
                arguments.typed_parameterized(visitor, annotations, class, node)
            }
        }
    }
}

impl<'a> Visitor<'a> {
    pub(super) fn typed_type(&mut self, ty: &'a Type, node: &'a Node) -> Result<(), Unformatted> {
        self.sync(node)?;
        self.typed_type_annotated_by(TypeAnnotations::Own(&ty.base.annotations), ty, node)
    }

    pub(super) fn typed_type_annotated_by(
        &mut self,
        annotations: TypeAnnotations<'a>,
        ty: &'a Type,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        match ty.dimensions.is_empty() {
            true => self.typed_base_annotated_by(annotations, &ty.base.kind, node),
            false => {
                self.builder.add(OPEN_PLUS_FOUR)?;
                if let Some(base) = node.children.iter().find_map(NODE) {
                    self.typed_base_annotated_by(annotations, &ty.base.kind, base)?;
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
        self.typed_base_annotated_by(TypeAnnotations::Own(&base.annotations), &base.kind, node)
    }

    fn typed_base_annotated_by(
        &mut self,
        annotations: TypeAnnotations<'a>,
        kind: &'a BaseKind<TypeArguments>,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        match kind {
            BaseKind::Primitive(keyword) => {
                self.type_annotations(annotations, node)?;
                self.token(&keyword.token, ZERO, None)
            }
            BaseKind::Class(class) => self.typed_class(annotations, class, node),
        }
    }

    pub(super) fn type_annotations(
        &mut self,
        annotations: TypeAnnotations<'a>,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        let annotations: Vec<(&'a Annotation, &'a Node)> = match annotations {
            TypeAnnotations::Own(annotations) => annotations
                .iter()
                .zip(
                    node.children
                        .iter()
                        .filter_map(NODE)
                        .filter(|child| child.kind == NodeKind::Annotation),
                )
                .collect(),
            TypeAnnotations::Paired(annotations) => annotations,
        };
        for (annotation, annotation_node) in annotations {
            self.typed_annotation(annotation, annotation_node)?;
            self.builder.add(FILL_SPACE)?;
        }
        Ok(())
    }

    pub(super) fn typed_class_type<A: ClassArguments<'a>>(
        &mut self,
        annotations: TypeAnnotations<'a>,
        class: &'a ClassType<A>,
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
            && (class.members.is_empty() || matches!(annotations, TypeAnnotations::Own([])));
        let last = class
            .members
            .last()
            .map_or(&class.arguments, |member| &member.arguments);
        match (plain, last) {
            (true, None) => self.typed_class_name(annotations, class, node),
            (true, Some(arguments)) => {
                arguments.typed_parameterized(self, annotations, class, node)
            }
            (false, _) => self.scan(node),
        }
    }

    pub(super) fn typed_type_arguments<X: TypedArgument<'a>>(
        &mut self,
        arguments: &'a TypeArguments<X>,
        arguments_node: &'a Node,
    ) -> Result<(), Unformatted> {
        let listed = std::iter::once((None, arguments.first.as_ref())).chain(
            arguments
                .rest
                .iter()
                .map(|(comma, argument)| (Some(comma), argument)),
        );
        self.token(&arguments.open.token, ZERO, None)?;
        self.builder.add(BREAK)?;
        self.builder.add(OPEN_ZERO)?;
        for ((comma, argument), argument_node) in
            listed.zip(arguments_node.children.iter().filter_map(NODE))
        {
            if let Some(comma) = comma {
                self.token(&comma.token, ZERO, None)?;
                self.builder.add(SPACE_BREAK)?;
            }
            argument.typed(self, argument_node)?;
        }
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        match &arguments.close {
            Closing::Whole(close) | Closing::Split(close) => self.token(&close.token, ZERO, None),
        }
    }

    fn typed_class_name<C>(
        &mut self,
        annotations: TypeAnnotations<'a>,
        class: &'a ClassType<C>,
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
                self.type_annotations(TypeAnnotations::Own(annotations), node)?;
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
            ArgumentType {
                ty: TypeOrVoid::Type(ty),
                rest,
            } => self.typed_type_or_void(
                DeclaredType::Selected(DeclaredHead::new(ty, None, rest)),
                node,
            ),
            ArgumentType {
                ty: void @ TypeOrVoid::Void { .. },
                ..
            } => self.typed_type_or_void(void, node),
        }
    }

    pub(super) fn typed_tested_type(
        &mut self,
        annotations: Vec<(&'a Annotation, &'a Node)>,
        ty: &'a Type,
        arguments: Option<&'a TypeArguments>,
        rest: &'a TypeRest,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        match &rest.bracketed {
            None => self.typed_selected_type(annotations, ty, arguments, &rest.selected, node),
            Some(bracketed) => {
                self.builder.add(OPEN_PLUS_FOUR)?;
                let base = node
                    .children
                    .iter()
                    .find_map(NODE)
                    .ok_or(Unformatted::Deferred)?;
                self.typed_selected_type(annotations, ty, arguments, &rest.selected, base)?;
                self.typed_dimensions(
                    std::iter::once(&bracketed.first).chain(&bracketed.dimensions),
                    node,
                )?;
                self.builder.add(CLOSE)
            }
        }
    }

    pub(super) fn typed_type_or_void(
        &mut self,
        ty: impl Into<DeclaredType<'a>>,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        match ty.into() {
            DeclaredType::Selected(DeclaredHead::Type(ty)) => self.typed_type(ty, node),
            DeclaredType::Void {
                annotations,
                keyword,
            } => {
                self.sync(node)?;
                self.type_annotations(TypeAnnotations::Own(annotations), node)?;
                self.token(&keyword.token, ZERO, None)
            }
            DeclaredType::Selected(DeclaredHead::Tested {
                ty,
                arguments,
                rest,
            }) => self.typed_tested_type(Vec::new(), ty, arguments, rest, node),
            DeclaredType::Referenced { head, referenced } => {
                let operand = referenced.postfixes.iter().try_fold(node, |outer, _| {
                    self.sync(outer)?;
                    outer
                        .children
                        .iter()
                        .find_map(NODE)
                        .ok_or(Unformatted::Deferred)
                })?;
                self.typed_selectors(
                    &referenced.rest,
                    operand,
                    &selectors::Base::Primary(Primary::Declared(head)),
                )?;
                referenced
                    .postfixes
                    .iter()
                    .try_for_each(|operator| self.token(&operator.token, ZERO, None))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ANNOTATION;
    use crate::parser::compilation_unit::Item;

    #[test]
    fn when_annotation_with_keywords_among_annotations_then_returns_only_the_annotations() {
        let cases: [(&str, &[usize]); 3] = [
            ("final @B public @C(1) class A {}", &[6, 16]),
            ("@B class A {}", &[0]),
            ("public final class A {}", &[]),
        ];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).expect("the source parses");

            let starts: Vec<usize> = unit
                .unit
                .items
                .iter()
                .filter_map(|item| match item {
                    Item::Declaration(declaration) => Some(&declaration.modifiers.modifiers),
                    _ => None,
                })
                .flatten()
                .filter_map(ANNOTATION)
                .map(|annotation| annotation.at.token.start)
                .collect();

            assert_eq!(starts, expected, "{source}");
        }
    }
}
