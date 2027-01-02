use super::super::builder::{Op, Unformatted, rejected};
use super::super::doc::{BreakMode, Indent};
use super::super::escapes;
use super::declarations::Declaration;
use super::ends::{named_end, type_end};
use super::types::{annotated_start, base_start};
use super::{CLOSE, Direction, FILL_SPACE, OPEN_PLUS_FOUR, OPEN_ZERO, PLUS_FOUR, Visitor, ZERO};
use crate::lexer::token::Token;
use crate::parser::declarations::{DimensionsOrQualifier, Returns};
use crate::parser::grammar::{Closing, Lexeme};
use crate::parser::instanceof::{Referenced, TestedType, TypeRest};
use crate::parser::modifiers::{Annotation, Modifier};
use crate::parser::types::{
    ArgumentType, Base, BaseKind, ClassType, Dimension, NameKind, Type, TypeArguments, TypeName,
    TypeOrVoid,
};

const UNNAMED: &str = "<error>";

#[derive(Clone, Copy)]
pub(in crate::gjf) enum DeclaredHead<'a> {
    Type(&'a Type),
    Tested {
        ty: &'a Type,
        arguments: Option<&'a TypeArguments>,
        rest: &'a TypeRest,
    },
}

#[derive(Clone, Copy)]
pub(in crate::gjf) enum DeclaredType<'a> {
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
            TypeOrVoid::Type(ty) => ty.into(),
        }
    }
}

impl<'a> From<&'a Type> for DeclaredType<'a> {
    fn from(ty: &'a Type) -> Self {
        DeclaredType::Selected(DeclaredHead::Type(ty))
    }
}

impl<'a> From<&'a ArgumentType> for DeclaredType<'a> {
    fn from(ArgumentType { ty, rest }: &'a ArgumentType) -> Self {
        DeclaredType::selected(ty, rest)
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

    pub(super) fn returned(returns: &'a Returns) -> Option<Self> {
        match returns {
            Returns::Constructor => None,
            Returns::Void {
                annotations,
                keyword,
            } => Some(DeclaredType::Void {
                annotations,
                keyword,
            }),
            Returns::Value(ty) => Some(ty.into()),
        }
    }

    pub(super) fn annotations(self) -> &'a [Annotation] {
        match self {
            DeclaredType::Void { annotations, .. } => annotations,
            DeclaredType::Selected(DeclaredHead::Type(ty) | DeclaredHead::Tested { ty, .. })
            | DeclaredType::Referenced {
                head: DeclaredHead::Type(ty) | DeclaredHead::Tested { ty, .. },
                ..
            } => &ty.base.annotations,
        }
    }

    pub(super) fn var(self) -> Option<&'a Lexeme> {
        match self {
            DeclaredType::Selected(
                DeclaredHead::Type(Type {
                    base:
                        Base {
                            kind:
                                BaseKind::Class(ClassType {
                                    name:
                                        TypeName {
                                            lexeme,
                                            kind: NameKind::Var,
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
                                                    lexeme,
                                                    kind: NameKind::Var,
                                                },
                                            ..
                                        }),
                                    ..
                                },
                            ..
                        },
                    ..
                },
            ) => Some(lexeme),
            DeclaredType::Void { .. }
            | DeclaredType::Selected(_)
            | DeclaredType::Referenced { .. } => None,
        }
    }

    pub(super) fn dimensions(self) -> impl Iterator<Item = &'a Dimension> {
        let (dimensions, bracketed) = match self {
            DeclaredType::Void { .. } | DeclaredType::Referenced { .. } => (&[][..], None),
            DeclaredType::Selected(DeclaredHead::Type(ty)) => (ty.dimensions.as_slice(), None),
            DeclaredType::Selected(DeclaredHead::Tested { rest, .. }) => {
                (&[][..], rest.bracketed.as_ref())
            }
        };
        dimensions.iter().chain(
            bracketed.into_iter().flat_map(|bracketed| {
                std::iter::once(&bracketed.first).chain(&bracketed.dimensions)
            }),
        )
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
pub(in crate::gjf) enum DeclaredTree<'a> {
    Kept(DeclaredType<'a>),
    Dropped(DeclaredHead<'a>),
}

impl<'a> DeclaredTree<'a> {
    pub(in crate::gjf) fn variable(ty: DeclaredType<'a>) -> Self {
        match ty {
            DeclaredType::Selected(
                head @ DeclaredHead::Type(Type {
                    base:
                        Base {
                            kind:
                                BaseKind::Class(ClassType {
                                    name:
                                        TypeName {
                                            kind: NameKind::Var,
                                            ..
                                        },
                                    arguments: None,
                                    members,
                                }),
                            ..
                        },
                    ..
                }),
            ) if members.is_empty() => DeclaredTree::Dropped(head),
            ty => DeclaredTree::Kept(ty),
        }
    }

    pub(in crate::gjf) fn pattern(ty: &'a TypeOrVoid, rest: &'a TypeRest) -> Self {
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

pub(super) type Varargs<'a> = Option<&'a [Annotation]>;

pub(super) enum Typing<'a> {
    Inferred,
    Split {
        ty: DeclaredType<'a>,
        varargs: Varargs<'a>,
    },
    Whole(DeclaredType<'a>),
    Union(DeclaredType<'a>),
    Pattern(DeclaredTree<'a>),
}

#[derive(Clone, Copy)]
enum Written<'a> {
    Split(Varargs<'a>),
    Whole,
    Union,
}

#[derive(Clone, Copy)]
pub(super) enum DeclaredName<'a> {
    Simple(&'a Lexeme),
    Receiver(&'a [(Lexeme, Lexeme)], &'a Lexeme),
}

pub(super) struct Declared<'a> {
    pub(super) kind: Declaration,
    pub(super) modifiers: Option<(&'a [Modifier], Direction)>,
    pub(super) ty: Typing<'a>,
    pub(super) name: Option<DeclaredName<'a>>,
    pub(super) dimensions: &'a [Dimension],
    pub(super) comma: Option<&'a Lexeme>,
}

impl<'a> From<&'a DimensionsOrQualifier> for &'a [Dimension] {
    fn from(read: &'a DimensionsOrQualifier) -> Self {
        match read {
            DimensionsOrQualifier::Dimensions(dimensions) => dimensions,
            DimensionsOrQualifier::Qualifier(_) => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Var {
    Written,
    Unwritten,
}

impl<'a> Visitor<'a> {
    pub(super) fn var(&self, name: Option<&Lexeme>) -> Var {
        let peek = |skip: usize| {
            let token = self.builder.input.tokens.get(self.builder.next + skip)?;
            Some(token.tok.text)
        };
        let named = name.map(|Lexeme { token, .. }| {
            escapes::name(
                &self.source[token.start..token.end],
                token.start,
                self.decoded,
            )
        });
        match (peek(0), named.as_deref(), peek(1)) {
            (Some("var"), Some("var"), Some("var")) => Var::Written,
            (Some("var"), Some("var"), _) => Var::Unwritten,
            (Some("var"), _, _) => Var::Written,
            _ => Var::Unwritten,
        }
    }

    pub(super) fn typed_declared(&mut self, declared: Declared<'a>) -> Result<(), Unformatted> {
        if let (Typing::Inferred, [_, ..]) = (&declared.ty, declared.dimensions) {
            return Err(rejected(
                self.builder.input_position,
                "java.lang.NullPointerException: Cannot invoke \"com.sun.source.tree.Tree.getKind()\" because \"node\" is null (...)"
                    .to_owned(),
            ));
        }
        {
            let type_break = self.builder.tag();
            let annotation_break = self.builder.tag();
            let annotated = declared.modifiers.is_some_and(|(typed, _)| {
                self.split_modifiers(typed)
                    .0
                    .iter()
                    .any(|modifier| matches!(modifier, Modifier::Annotation(_)))
            });
            match (declared.kind, annotated) {
                (Declaration::Parameter, true) => self.builder.add(OPEN_PLUS_FOUR)?,
                (Declaration::Parameter | Declaration::Local, _) => {
                    self.builder.add(OPEN_ZERO)?;
                }
            }
            let annotations = match declared.modifiers {
                Some((typed, direction)) => {
                    self.typed_modifiers(typed, direction, Some(annotation_break))?
                }
                None => Vec::new(),
            };
            let var = self.var(
                declared
                    .name
                    .map(|(DeclaredName::Simple(name) | DeclaredName::Receiver(_, name))| name),
            );
            let (typed, trailing) = match (declared.ty, var) {
                (Typing::Inferred, _) => (None, declared.dimensions),
                (Typing::Split { ty, varargs }, _) => {
                    (Some((ty, Written::Split(varargs))), declared.dimensions)
                }
                (Typing::Whole(ty) | Typing::Pattern(DeclaredTree::Kept(ty)), _) => {
                    (Some((ty, Written::Whole)), declared.dimensions)
                }
                (Typing::Union(first), _) => (Some((first, Written::Union)), declared.dimensions),
                (Typing::Pattern(DeclaredTree::Dropped(head)), Var::Written) => (
                    Some((DeclaredType::Selected(head), Written::Whole)),
                    declared.dimensions,
                ),
                (
                    Typing::Pattern(DeclaredTree::Dropped(
                        DeclaredHead::Type(dropped) | DeclaredHead::Tested { ty: dropped, .. },
                    )),
                    Var::Unwritten,
                ) => {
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
                    (None, leading)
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
            match (typed, typed.and_then(|(ty, _)| ty.var()), var) {
                (None, _, _) => {}
                (Some(_), Some(lexeme), Var::Written) => self.token(&lexeme.token, ZERO, None)?,
                (Some((_, Written::Union)), _, _) => {
                    return Err(rejected(
                        self.builder.input_position,
                        "java.lang.IllegalStateException: expected manual descent into union types (...)"
                            .to_owned(),
                    ));
                }
                (Some((ty, Written::Split(None))), _, Var::Unwritten)
                    if matches!(DeclaredTree::variable(ty), DeclaredTree::Dropped(_))
                        && ty.dimensions().next().is_none()
                        && declared.dimensions.is_empty() => {}
                (Some((ty, Written::Whole)), _, _) => self.typed_type_or_void(ty)?,
                (Some((ty, Written::Split(varargs))), _, _) => {
                    self.typed_element(ty)?;
                    self.split_dimensions(ty.dimensions(), varargs)?;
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
            match declared.name {
                Some(DeclaredName::Simple(name)) => self.token(&name.token, ZERO, None)?,
                Some(DeclaredName::Receiver(qualifier, this)) => {
                    let first = qualifier.first().map_or(this, |(name, _)| name);
                    let names = qualifier.iter().map(|(name, _)| name).chain([this]);
                    let dots = qualifier.iter().map(|(_, dot)| dot);
                    self.typed_names(&first.token, dots.zip(names.skip(1)))?;
                }
                None => self.builder.add(Op::Token {
                    text: UNNAMED,
                    comments_indent: ZERO,
                    trailing: None,
                })?,
            }
            self.typed_dimensions(trailing)?;
            self.builder.add(CLOSE)?;
            self.builder.add(CLOSE)?;
            if let Some(comma) = declared.comma {
                self.token(&comma.token, ZERO, None)?;
            }
            self.builder.add(CLOSE)?;
            self.builder.add(CLOSE)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{DeclaredHead, DeclaredTree, DeclaredType};
    use crate::parser::blocks::{BlockStatement, Statement};
    use crate::parser::compilation_unit::Item;
    use crate::parser::declarations::{Body, Initializer, Member};
    use crate::parser::instanceof::Target;
    use crate::parser::operators::Operation;
    use crate::parser::patterns::Pattern;
    use crate::parser::type_declarations::Form;
    use crate::parser::types::{Argument, BaseKind};

    #[test]
    fn when_variable_with_each_type_then_returns_the_type_var_alone_dropped() {
        let cases = [
            ("var", "dropped"),
            ("\\u0076ar", "dropped"),
            ("var @A []", "dropped"),
            ("var<B>", "kept"),
            ("var.B", "kept"),
            ("a.var", "kept"),
            ("Var", "kept"),
            ("int", "kept"),
        ];
        for (ty, expected) in cases {
            let source = format!("void f() {{ {ty} x; }}");
            let unit = crate::parser::parse(&source).expect("the source parses");
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{source}");
            };
            let Member::Method(method) = member.as_ref() else {
                panic!("{source}");
            };
            let Body::Block(block) = &method.body else {
                panic!("{source}");
            };
            let [BlockStatement::Read(Statement::Variable { variable, .. })] =
                block.statements.as_slice()
            else {
                panic!("{source}");
            };

            let tree = match DeclaredTree::variable((&variable.ty).into()) {
                DeclaredTree::Kept(_) => "kept",
                DeclaredTree::Dropped(_) => "dropped",
            };

            assert_eq!(tree, expected, "{source}");
        }
    }
    #[test]
    fn when_returned_with_each_member_then_returns_the_type_before_its_name() {
        let cases = [
            ("class A { A() {} }", None),
            ("class A { void m() {} }", Some("void")),
            ("class A { <T> @B void m() {} }", Some("@")),
            ("class A { int[] m() {} }", Some("int")),
            ("class A { <T> @B C.D m() {} }", Some("@")),
        ];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).expect("the source parses");
            let [Item::Declaration(declaration)] = unit.unit.items.as_slice() else {
                panic!("{source}");
            };
            let Form::Class { body, .. } = &declaration.form else {
                panic!("{source}");
            };
            let [Member::Method(method)] = body.members.as_slice() else {
                panic!("{source}");
            };

            let returned = DeclaredType::returned(&method.returns);

            let start = returned.map(DeclaredType::start);
            assert_eq!(
                start.map(|start| &source[start.start..start.end]),
                expected,
                "{source}"
            );
        }
    }

    #[test]
    fn when_annotations_with_each_type_argument_then_returns_those_before_its_first_name() {
        let cases: [(&str, &[&str]); 8] = [
            ("B", &[]),
            ("@C B", &["C"]),
            ("@C @D B @E []", &["C", "D"]),
            ("a.@C B", &[]),
            ("void", &[]),
            ("@C void", &["C"]),
            ("@C int.@D B", &["C"]),
            ("@C B @D [].@E F", &["C"]),
        ];
        for (ty, expected) in cases {
            let source = format!("A<{ty}> x;");
            let unit = crate::parser::parse(&source).expect("the source parses");
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{source}");
            };
            let Member::Field(field) = member.as_ref() else {
                panic!("{source}");
            };
            let DeclaredType::Selected(DeclaredHead::Type(declared)) =
                DeclaredType::from(&field.ty)
            else {
                panic!("{source}");
            };
            let BaseKind::Class(class) = &declared.base.kind else {
                panic!("{source}");
            };
            let Some(Argument::Type(argument)) = class
                .arguments
                .as_ref()
                .map(|arguments| arguments.first.as_ref())
            else {
                panic!("{source}");
            };

            let annotations = DeclaredType::from(argument).annotations();

            let names: Vec<&str> = annotations
                .iter()
                .map(|annotation| &annotation.name.first.token)
                .map(|name| &source[name.start..name.end])
                .collect();
            assert_eq!(names, expected, "{source}");
        }
    }

    #[test]
    fn when_var_with_each_component_type_then_returns_its_first_name_if_it_is_var() {
        let cases = [
            ("var", Some("var")),
            ("var @A []", Some("var")),
            ("var<B>", Some("var")),
            ("var.B", Some("var")),
            ("var[].B", Some("var")),
            ("a.var", None),
            ("a[].var", None),
            ("Var", None),
            ("int", None),
            ("int.var", None),
            ("void", None),
        ];
        for (ty, expected) in cases {
            let source = format!("Object o = p instanceof R({ty} x);");
            let unit = crate::parser::parse(&source).expect("the source parses");
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{source}");
            };
            let Member::Field(field) = member.as_ref() else {
                panic!("{source}");
            };
            let Some((_, Initializer::Expression(assigned))) = &field.declarators.first.initializer
            else {
                panic!("{source}");
            };
            let Operation::TypeTest(_, _, Target::Record(_, components)) =
                &assigned.target.condition
            else {
                panic!("{source}");
            };
            let Some((Pattern::Binding { ty, rest, .. }, _)) = &components.listed else {
                panic!("{source}");
            };

            let var = DeclaredType::selected(ty, rest).var();

            assert_eq!(
                var.map(|name| &source[name.token.start..name.token.end]),
                expected,
                "{source}"
            );
        }
    }

    #[test]
    fn when_dimensions_with_each_tested_type_then_returns_the_annotations_of_those_at_its_end() {
        let cases: [(&str, &[usize]); 10] = [
            ("B", &[]),
            ("B[]", &[0]),
            ("int @C [] @D @E []", &[1, 2]),
            ("void", &[]),
            ("int.B", &[]),
            ("int.B @C []", &[1]),
            ("B @C [].D[] @E @F [] @G []", &[0, 2, 1]),
            ("B @C []<D>", &[]),
            ("B<C>[]::m", &[]),
            ("B<C>[]::m[0]", &[]),
        ];
        for (ty, expected) in cases {
            let source = format!("Object o = p instanceof {ty};");
            let unit = crate::parser::parse(&source).expect("the source parses");
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{source}");
            };
            let Member::Field(field) = member.as_ref() else {
                panic!("{source}");
            };
            let Some((_, Initializer::Expression(assigned))) = &field.declarators.first.initializer
            else {
                panic!("{source}");
            };
            let Operation::TypeTest(_, _, Target::Type(tested)) = &assigned.target.condition else {
                panic!("{source}");
            };

            let dimensions = DeclaredType::tested(&tested.ty).dimensions();

            let annotations: Vec<usize> = dimensions
                .map(|dimension| dimension.annotations.len())
                .collect();
            assert_eq!(annotations, expected, "{source}");
        }
    }
}
