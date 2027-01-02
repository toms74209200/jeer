use super::super::builder::{Op, Unformatted};
use super::annotations::AnnotationKind;
use super::declared::{DeclaredHead, DeclaredType};
use super::{
    BREAK, CLOSE, FILL_SPACE, OPEN_PLUS_FOUR, OPEN_ZERO, SPACE, SPACE_BREAK, Visitor, ZERO,
};
use crate::lexer::token::Token;
use crate::parser::grammar::{Closing, Lexeme};
use crate::parser::instanceof::TypeRest;
use crate::parser::modifiers::{Annotation, Modifier};
use crate::parser::types::{
    Argument, ArgumentType, Base, BaseKind, CreatorArguments, Type, TypeArguments,
};

pub(super) const ANNOTATION: for<'m> fn(&'m Modifier) -> Option<&'m Annotation> =
    |modifier| match modifier {
        Modifier::Annotation(annotation) => Some(annotation),
        Modifier::Keyword(_) => None,
    };

pub(super) trait TypedArgument<'a> {
    fn typed(&'a self, visitor: &mut Visitor<'a>) -> Result<(), Unformatted>;
}

impl<'a> TypedArgument<'a> for Argument {
    fn typed(&'a self, visitor: &mut Visitor<'a>) -> Result<(), Unformatted> {
        visitor.typed_argument(self)
    }
}

impl<'a> TypedArgument<'a> for ArgumentType {
    fn typed(&'a self, visitor: &mut Visitor<'a>) -> Result<(), Unformatted> {
        visitor.typed_type_or_void(self)
    }
}

pub(super) enum Parameters<'a> {
    Listed(&'a dyn TypedArguments<'a>),
    Diamond(&'a Lexeme, &'a Lexeme),
}

pub(super) trait TypedArguments<'a> {
    fn typed_arguments(&'a self, visitor: &mut Visitor<'a>) -> Result<(), Unformatted>;
}

impl<'a, X: TypedArgument<'a>> TypedArguments<'a> for TypeArguments<X> {
    fn typed_arguments(&'a self, visitor: &mut Visitor<'a>) -> Result<(), Unformatted> {
        visitor.typed_type_arguments(self)
    }
}

pub(super) trait ClassArguments<'a> {
    fn parameters(&'a self) -> Parameters<'a>;
}

impl<'a, X: TypedArgument<'a> + 'a> ClassArguments<'a> for TypeArguments<X> {
    fn parameters(&'a self) -> Parameters<'a> {
        Parameters::Listed(self)
    }
}

impl<'a, X: TypedArgument<'a> + 'a> ClassArguments<'a> for CreatorArguments<X> {
    fn parameters(&'a self) -> Parameters<'a> {
        match self {
            CreatorArguments::Diamond { open, close } => Parameters::Diamond(open, close),
            CreatorArguments::Arguments(arguments) => arguments.parameters(),
        }
    }
}

pub(in crate::gjf) fn annotated_start<'t>(
    annotations: &'t [Annotation],
    first: &'t Lexeme,
) -> &'t Token {
    match annotations.first() {
        Some(annotation) => &annotation.at.token,
        None => &first.token,
    }
}

pub(super) fn base_start<A>(base: &Base<A>) -> &Token {
    match base.annotations.first() {
        Some(annotation) => &annotation.at.token,
        None => base_name(base),
    }
}

pub(super) fn base_name<A>(base: &Base<A>) -> &Token {
    match &base.kind {
        BaseKind::Primitive(keyword) => &keyword.token,
        BaseKind::Class(class) => &class.name.lexeme.token,
    }
}

impl<'a> Visitor<'a> {
    pub(super) fn typed_type(&mut self, ty: &'a Type) -> Result<(), Unformatted> {
        self.builder.add(Op::Sync(base_start(&ty.base).start))?;
        self.typed_type_annotated_by(ty.base.annotations.iter().collect(), ty)
    }

    pub(super) fn typed_type_annotated_by(
        &mut self,
        annotations: Vec<&'a Annotation>,
        ty: &'a Type,
    ) -> Result<(), Unformatted> {
        match ty.dimensions.is_empty() {
            true => self.typed_base_annotated_by(annotations, &ty.base.kind),
            false => {
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.typed_base_annotated_by(annotations, &ty.base.kind)?;
                self.typed_dimensions(&ty.dimensions)?;
                self.builder.add(CLOSE)
            }
        }
    }

    pub(super) fn typed_base<A: ClassArguments<'a>>(
        &mut self,
        base: &'a Base<A>,
    ) -> Result<(), Unformatted> {
        self.builder.add(Op::Sync(base_start(base).start))?;
        self.typed_base_annotated_by(base.annotations.iter().collect(), &base.kind)
    }

    fn typed_base_annotated_by<A: ClassArguments<'a>>(
        &mut self,
        annotations: Vec<&'a Annotation>,
        kind: &'a BaseKind<A>,
    ) -> Result<(), Unformatted> {
        match kind {
            BaseKind::Primitive(keyword) => {
                self.type_annotations(annotations)?;
                self.builder.add(Op::Sync(keyword.token.start))?;
                self.token(&keyword.token, ZERO, None)
            }
            BaseKind::Class(class) => self.typed_class(annotations, class),
        }
    }

    pub(super) fn type_annotations(
        &mut self,
        annotations: impl IntoIterator<Item = &'a Annotation>,
    ) -> Result<(), Unformatted> {
        for annotation in annotations {
            self.typed_annotation(annotation, AnnotationKind::Type)?;
            self.builder.add(FILL_SPACE)?;
        }
        Ok(())
    }

    pub(super) fn typed_type_arguments<X: TypedArgument<'a>>(
        &mut self,
        arguments: &'a TypeArguments<X>,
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
        for (comma, argument) in listed {
            if let Some(comma) = comma {
                self.token(&comma.token, ZERO, None)?;
                self.builder.add(SPACE_BREAK)?;
            }
            argument.typed(self)?;
        }
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        match &arguments.close {
            Closing::Whole(close) | Closing::Split(close) => self.token(&close.token, ZERO, None),
        }
    }

    fn typed_argument(&mut self, argument: &'a Argument) -> Result<(), Unformatted> {
        match argument {
            Argument::Type(argument) => self.typed_type_or_void(argument),
            Argument::Wildcard {
                annotations,
                question,
                bound,
            } => {
                self.builder
                    .add(Op::Sync(annotated_start(annotations, question).start))?;
                self.type_annotations(annotations)?;
                self.builder.add(Op::Sync(question.token.start))?;
                self.builder.add(OPEN_ZERO)?;
                self.token(&question.token, ZERO, None)?;
                if let Some((keyword, bound)) = bound {
                    self.builder.add(OPEN_PLUS_FOUR)?;
                    self.builder.add(SPACE)?;
                    self.token(&keyword.token, ZERO, None)?;
                    self.builder.add(SPACE_BREAK)?;
                    self.typed_type_or_void(bound)?;
                    self.builder.add(CLOSE)?;
                }
                self.builder.add(CLOSE)
            }
        }
    }

    pub(super) fn typed_tested_type(
        &mut self,
        annotations: Vec<&'a Annotation>,
        ty: &'a Type,
        arguments: Option<&'a TypeArguments>,
        rest: &'a TypeRest,
    ) -> Result<(), Unformatted> {
        match &rest.bracketed {
            None => self.typed_selected_type(annotations, ty, arguments, &rest.selected),
            Some(bracketed) => {
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.typed_selected_type(annotations, ty, arguments, &rest.selected)?;
                self.typed_dimensions(
                    std::iter::once(&bracketed.first).chain(&bracketed.dimensions),
                )?;
                self.builder.add(CLOSE)
            }
        }
    }

    pub(super) fn typed_type_or_void(
        &mut self,
        ty: impl Into<DeclaredType<'a>>,
    ) -> Result<(), Unformatted> {
        match ty.into() {
            DeclaredType::Selected(DeclaredHead::Type(ty)) => self.typed_type(ty),
            DeclaredType::Selected(DeclaredHead::Tested {
                ty,
                arguments,
                rest,
            }) => self.typed_tested_type(ty.base.annotations.iter().collect(), ty, arguments, rest),
            void @ DeclaredType::Void {
                annotations,
                keyword,
            } => {
                self.builder
                    .add(Op::Sync(annotated_start(annotations, keyword).start))?;
                self.type_annotations(annotations)?;
                self.typed_element(void)
            }
            referenced @ DeclaredType::Referenced { .. } => self.typed_element(referenced),
        }
    }

    pub(super) fn typed_element(&mut self, ty: DeclaredType<'a>) -> Result<(), Unformatted> {
        match ty {
            DeclaredType::Selected(DeclaredHead::Type(ty)) => {
                self.typed_base_annotated_by(Vec::new(), &ty.base.kind)
            }
            DeclaredType::Selected(DeclaredHead::Tested {
                ty,
                arguments,
                rest,
            }) => self.typed_selected_type(Vec::new(), ty, arguments, &rest.selected),
            DeclaredType::Void { keyword, .. } => {
                self.builder.add(Op::Sync(keyword.token.start))?;
                self.token(&keyword.token, ZERO, None)
            }
            DeclaredType::Referenced { head, referenced } => {
                self.typed_expression((head, referenced))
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
