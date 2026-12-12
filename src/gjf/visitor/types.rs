use super::super::builder::{Op, Unformatted};
use super::declarations::NODE;
use super::declared::{DeclaredHead, DeclaredType};
use super::{
    BREAK, CLOSE, FILL_SPACE, OPEN_PLUS_FOUR, OPEN_ZERO, SPACE, SPACE_BREAK, Visitor, ZERO,
};
use crate::lexer::token::Token;
use crate::parser::grammar::{Closing, Lexeme};
use crate::parser::instanceof::TypeRest;
use crate::parser::modifiers::{Annotation, Modifier};
use crate::parser::syntax::{Element, Node, NodeKind};
use crate::parser::types::{
    Argument, ArgumentType, Base, BaseKind, CreatorArguments, Type, TypeArguments,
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

pub(super) enum Parameters<'a> {
    Listed(&'a dyn TypedArguments<'a>, &'a Node),
    Diamond(&'a Lexeme, &'a Lexeme),
}

pub(super) trait TypedArguments<'a> {
    fn typed_arguments(
        &'a self,
        visitor: &mut Visitor<'a>,
        arguments_node: &'a Node,
    ) -> Result<(), Unformatted>;
}

impl<'a, X: TypedArgument<'a>> TypedArguments<'a> for TypeArguments<X> {
    fn typed_arguments(
        &'a self,
        visitor: &mut Visitor<'a>,
        arguments_node: &'a Node,
    ) -> Result<(), Unformatted> {
        visitor.typed_type_arguments(self, arguments_node)
    }
}

pub(super) trait ClassArguments<'a> {
    fn parameters(
        &'a self,
        arguments_node: impl FnOnce() -> Option<&'a Node>,
    ) -> Result<Parameters<'a>, Unformatted>;
}

impl<'a, X: TypedArgument<'a> + 'a> ClassArguments<'a> for TypeArguments<X> {
    fn parameters(
        &'a self,
        arguments_node: impl FnOnce() -> Option<&'a Node>,
    ) -> Result<Parameters<'a>, Unformatted> {
        Ok(Parameters::Listed(
            self,
            arguments_node().ok_or(Unformatted::Deferred)?,
        ))
    }
}

impl<'a, X: TypedArgument<'a> + 'a> ClassArguments<'a> for CreatorArguments<X> {
    fn parameters(
        &'a self,
        arguments_node: impl FnOnce() -> Option<&'a Node>,
    ) -> Result<Parameters<'a>, Unformatted> {
        match self {
            CreatorArguments::Diamond { open, close } => Ok(Parameters::Diamond(open, close)),
            CreatorArguments::Arguments(arguments) => arguments.parameters(arguments_node),
        }
    }
}

pub(super) fn annotated_start<'t>(annotations: &'t [Annotation], first: &'t Lexeme) -> &'t Token {
    match annotations.first() {
        Some(annotation) => &annotation.at.token,
        None => &first.token,
    }
}

pub(super) fn base_start<A>(base: &Base<A>) -> &Token {
    match &base.kind {
        BaseKind::Primitive(keyword) => annotated_start(&base.annotations, keyword),
        BaseKind::Class(class) => annotated_start(&base.annotations, &class.name.lexeme),
    }
}

impl<'a> Visitor<'a> {
    pub(super) fn typed_type(&mut self, ty: &'a Type, node: &'a Node) -> Result<(), Unformatted> {
        self.builder.add(Op::Sync(base_start(&ty.base).start))?;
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

    pub(super) fn typed_base<A: ClassArguments<'a>>(
        &mut self,
        base: &'a Base<A>,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        self.builder.add(Op::Sync(base_start(base).start))?;
        self.typed_base_annotated_by(TypeAnnotations::Own(&base.annotations), &base.kind, node)
    }

    fn typed_base_annotated_by<A: ClassArguments<'a>>(
        &mut self,
        annotations: TypeAnnotations<'a>,
        kind: &'a BaseKind<A>,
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
                self.builder
                    .add(Op::Sync(annotated_start(annotations, question).start))?;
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
        let ArgumentType { ty, rest } = argument;
        self.typed_type_or_void(DeclaredType::selected(ty, rest), node)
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
                self.builder
                    .add(Op::Sync(annotated_start(annotations, keyword).start))?;
                self.type_annotations(TypeAnnotations::Own(annotations), node)?;
                self.token(&keyword.token, ZERO, None)
            }
            DeclaredType::Selected(DeclaredHead::Tested {
                ty,
                arguments,
                rest,
            }) => self.typed_tested_type(Vec::new(), ty, arguments, rest, node),
            DeclaredType::Referenced { head, referenced } => {
                self.typed_expression((head, referenced), node)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ANNOTATION, annotated_start};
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

    #[test]
    fn when_annotated_start_with_and_without_annotations_then_returns_its_first_token() {
        let cases = [
            ("<T> void m() {}", "T"),
            ("<T extends B> void m() {}", "T"),
            ("<@A T> void m() {}", "@"),
            ("<@A @B T> void m() {}", "@"),
        ];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).expect("the source parses");
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{source}");
            };
            let crate::parser::declarations::Member::Method(method) = member.as_ref() else {
                panic!("{source}");
            };
            let Some(parameters) = &method.parameters else {
                panic!("{source}");
            };

            let start = annotated_start(&parameters.first.annotations, &parameters.first.name);

            assert_eq!(&source[start.start..start.end], expected, "{source}");
        }
    }
}
