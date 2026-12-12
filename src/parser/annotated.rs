use super::grammar::{
    AT, Ahead, Alt, DOT, Failure, Grammar, Here, IDENTIFIER, Input, Lexeme, Many, Map, Message,
    Miss, Name, Opt, Peek, Proposition, Ran, Reason, Rule, Seq,
};
use super::lambdas::Lambda;
use super::modifiers::{Annotation, AnnotationGrammar};
use super::names::{BasicTerm, LoopAnnotations, Named, Read, Typed};
use super::operators::{Mode, Operand, Unary};
use super::parens::Parenthesized;
use super::projection::Tree;
use super::selectors::{
    ClassLiteral, End, Head, Qualident, Qualified, Qualify, Reference, Rest, RestSelector, Segment,
    SuperSuffix,
};
use super::syntax::NodeKind;
use super::types::ANNOTATIONS;
use crate::lexer::token::Token;

#[derive(Clone)]
pub(crate) struct AnnotatedReference {
    pub(crate) annotations: (Annotation, Vec<Annotation>),
    pub(crate) qualifier: Qualifier,
    pub(crate) reference: Reference,
}

#[derive(Clone)]
pub(crate) enum Qualifier {
    Names {
        name: Lexeme,
        fields: Vec<(Lexeme, Lexeme)>,
    },
    Super(Lexeme),
    QualifiedSuper {
        name: Lexeme,
        segments: Vec<(Lexeme, Segment)>,
        dot: Lexeme,
        keyword: Lexeme,
    },
    Selected(Selected),
}

#[derive(Clone)]
pub(crate) enum Selected {
    Lambda(Box<Lambda>, Vec<Rest>),
    Named {
        name: Lexeme,
        read: Box<Unreferenced>,
        rest: Vec<Rest>,
    },
    Referenced {
        name: Lexeme,
        fields: Vec<(Lexeme, Lexeme)>,
        reference: Reference,
        rest: Vec<Rest>,
    },
    Basic(Box<BasicTerm>),
    Parenthesized(Box<Parenthesized>, Vec<Rest>),
    Headed(Box<Head>, Vec<Rest>),
}

#[derive(Clone)]
pub(crate) enum Unreferenced {
    Typed {
        fields: Vec<(Lexeme, Lexeme)>,
        typed: Typed,
    },
    ClassLiteral {
        fields: Vec<(Lexeme, Lexeme)>,
        literal: ClassLiteral,
    },
    Qualified(Qualident),
}

enum Tag {
    Reference(Box<Operand>, Box<(Qualifier, Reference)>),
    ClassSelect,
    Select,
    Other,
}

fn tag(operand: Operand) -> Tag {
    let selected = |selected: Selected, reference: &Reference| {
        Some((Qualifier::Selected(selected), reference.clone()))
    };
    let split = match &operand {
        Operand::Lambda(lambda, rest) => match rest.as_slice() {
            [before @ .., Rest::Reference(reference)] => {
                selected(Selected::Lambda(lambda.clone(), before.to_vec()), reference)
            }
            _ => None,
        },
        Operand::Parenthesized(parenthesized, rest) => match rest.as_slice() {
            [before @ .., Rest::Reference(reference)] => selected(
                Selected::Parenthesized(parenthesized.clone(), before.to_vec()),
                reference,
            ),
            _ => None,
        },
        Operand::Headed(head, rest) => match (head.as_ref(), rest.as_slice()) {
            (Head::Super(keyword, SuperSuffix::Reference(reference)), []) => {
                Some((Qualifier::Super(*keyword), reference.clone()))
            }
            (_, [before @ .., Rest::Reference(reference)]) => {
                selected(Selected::Headed(head.clone(), before.to_vec()), reference)
            }
            _ => None,
        },
        Operand::Basic(basic) => match basic.as_ref() {
            BasicTerm::Primitive {
                keyword,
                dimensions,
                suffix,
                rest,
            } => match rest.as_slice() {
                [before @ .., Rest::Reference(reference)] => selected(
                    Selected::Basic(Box::new(BasicTerm::Primitive {
                        keyword: *keyword,
                        dimensions: dimensions.clone(),
                        suffix: suffix.clone(),
                        rest: before.to_vec(),
                    })),
                    reference,
                ),
                _ => None,
            },
            BasicTerm::Void {
                keyword,
                literal,
                rest,
            } => match rest.as_slice() {
                [before @ .., Rest::Reference(reference)] => selected(
                    Selected::Basic(Box::new(BasicTerm::Void {
                        keyword: *keyword,
                        literal: literal.clone(),
                        rest: before.to_vec(),
                    })),
                    reference,
                ),
                _ => None,
            },
        },
        Operand::Named(named) => {
            let Named { name, read, rest } = named.as_ref();
            let unreferenced = |read: Unreferenced, before: &[Rest], reference: &Reference| {
                selected(
                    Selected::Named {
                        name: *name,
                        read: Box::new(read),
                        rest: before.to_vec(),
                    },
                    reference,
                )
            };
            match (read, rest.as_slice()) {
                (Read::Referenced { fields }, [Rest::Reference(reference)]) => Some((
                    Qualifier::Names {
                        name: *name,
                        fields: fields.clone(),
                    },
                    reference.clone(),
                )),
                (
                    Read::Referenced { fields },
                    [
                        Rest::Reference(first),
                        before @ ..,
                        Rest::Reference(reference),
                    ],
                ) => selected(
                    Selected::Referenced {
                        name: *name,
                        fields: fields.clone(),
                        reference: first.clone(),
                        rest: before.to_vec(),
                    },
                    reference,
                ),
                (
                    Read::Qualified(Qualident {
                        segments,
                        end: Some(End::Dotted(dot, qualified)),
                    }),
                    [],
                ) => match qualified.as_ref() {
                    Qualified::Super(keyword, SuperSuffix::Reference(reference)) => Some((
                        Qualifier::QualifiedSuper {
                            name: *name,
                            segments: segments.clone(),
                            dot: *dot,
                            keyword: *keyword,
                        },
                        reference.clone(),
                    )),
                    _ => None,
                },
                (Read::Typed { fields, typed }, [before @ .., Rest::Reference(reference)]) => {
                    unreferenced(
                        Unreferenced::Typed {
                            fields: fields.clone(),
                            typed: typed.clone(),
                        },
                        before,
                        reference,
                    )
                }
                (
                    Read::ClassLiteral { fields, literal },
                    [before @ .., Rest::Reference(reference)],
                ) => unreferenced(
                    Unreferenced::ClassLiteral {
                        fields: fields.clone(),
                        literal: literal.clone(),
                    },
                    before,
                    reference,
                ),
                (Read::Qualified(qualident), [before @ .., Rest::Reference(reference)]) => {
                    unreferenced(
                        Unreferenced::Qualified(qualident.clone()),
                        before,
                        reference,
                    )
                }
                _ => None,
            }
        }
        Operand::Cast(_)
        | Operand::Annotated(..)
        | Operand::AnnotatedName(_)
        | Operand::Prefix(..)
        | Operand::Postfix(..) => None,
    };
    match split {
        Some(split) => Tag::Reference(Box::new(operand), Box::new(split)),
        None => match Tree::from(operand) {
            Tree {
                kind: NodeKind::ClassLiteral,
                ..
            } => Tag::ClassSelect,
            Tree {
                kind: NodeKind::FieldAccess | NodeKind::Super,
                ..
            } => Tag::Select,
            Tree {
                kind: NodeKind::This,
                children,
            } => match children.len() {
                1 => Tag::Other,
                _ => Tag::Select,
            },
            _ => Tag::Other,
        },
    }
}

#[derive(Clone, Copy)]
pub(super) struct Monkeys(pub(super) Mode);

impl Grammar for Monkeys {
    type Output = Operand;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Operand, Miss> {
        let ((), input) = Peek(AT).run(input)?;
        let failed = |message: Message, at: Input<'a>| {
            Miss::Failed(Failure {
                reason: Reason::Failed(Proposition {
                    message,
                    rule: Rule::Current,
                    at: at.pos,
                    split: at.split,
                }),
                committed: true,
            })
        };
        let (((first, more), operand), rest) =
            Seq(Seq(AnnotationGrammar, ANNOTATIONS), Unary(self.0))
                .run(input)
                .map_err(|failure| {
                    Miss::Failed(Failure {
                        committed: true,
                        ..failure
                    })
                })?;
        match tag(operand) {
            Tag::Reference(operand, split) => Ok((
                Operand::Annotated(
                    std::iter::once(first.clone()).chain(more.clone()).collect(),
                    operand,
                    Box::new({
                        let (qualifier, reference) = *split;
                        AnnotatedReference {
                            annotations: (first, more),
                            qualifier,
                            reference,
                        }
                    }),
                ),
                rest,
            )),
            Tag::ClassSelect => Err(failed(Message::NoAnnotationsOnDotClass, rest)),
            Tag::Select => Err(failed(Message::IllegalStartOfExpression, rest)),
            Tag::Other => Err(failed(Message::IllegalStartOfExpression, input)),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct AnnotatedAfterArguments;

impl Grammar for AnnotatedAfterArguments {
    type Output = Lexeme;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Lexeme, Miss> {
        let ((), input) = Peek(AT).run(input)?;
        let failed = |message: Message, at: Input<'a>| {
            Miss::Failed(Failure {
                reason: Reason::Failed(Proposition {
                    message,
                    rule: Rule::Current,
                    at: at.pos,
                    split: at.split,
                }),
                committed: true,
            })
        };
        let ((_, operand), rest) =
            Seq(ANNOTATIONS, Unary(Mode::Lambdas))
                .run(input)
                .map_err(|failure| {
                    Miss::Failed(Failure {
                        committed: true,
                        ..failure
                    })
                })?;
        match tag(operand) {
            Tag::ClassSelect => Err(failed(Message::NoAnnotationsOnDotClass, rest)),
            Tag::Select | Tag::Reference(..) => {
                Err(failed(Message::IllegalStartOfExpression, rest))
            }
            Tag::Other => Err(failed(Message::IllegalStartOfExpression, input)),
        }
    }
}

type Annotated = (Lexeme, (Vec<Annotation>, Lexeme));

type Ended = (Annotated, (usize, Option<Token>));

#[derive(Clone)]
pub(crate) struct AnnotatedName {
    pub(crate) name: Lexeme,
    pub(crate) class: Vec<Annotated>,
    pub(crate) qualident: Qualident,
    pub(crate) rest: Vec<Rest>,
}

#[derive(Clone, Copy)]
pub(super) struct AnnotatedHead(pub(super) Mode);

impl Grammar for AnnotatedHead {
    type Output = AnnotatedName;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, AnnotatedName, Miss> {
        let settle = |failure: Failure| match failure.committed {
            true => Miss::Failed(failure),
            false => Miss::Declined,
        };
        let ((name, mut class), read): ((Lexeme, Vec<Ended>), _) = Seq(
            Name,
            Many(Map(
                Seq(
                    Peek(Ahead(DOT, Alt(AT, IDENTIFIER))),
                    Seq(Seq(DOT, Seq(ANNOTATIONS, Name)), Here),
                ),
                |((), segment)| segment,
            )),
        )
        .run(input)
        .map_err(settle)?;
        let last = class
            .iter()
            .rposition(|((_, (annotations, _)), _)| !annotations.is_empty())
            .ok_or(Miss::Declined)?;
        class.truncate(last + 1);
        let (pos, split) = class[last].1;
        let severed = {
            let log = input.scan.severed.borrow();
            std::iter::successors(read.severed, |&at| log[at].earlier)
                .find(|&at| log[at].piece.at < pos)
        };
        let commit = |failure: Failure| {
            Miss::Failed(Failure {
                committed: true,
                ..failure
            })
        };
        let (qualident, after) = Qualify(self.0)
            .run(Input {
                pos,
                split,
                severed,
                ..input
            })
            .map_err(commit)?;
        let after = match &qualident.end {
            None => Opt(LoopAnnotations(self.0)).run(after).map_err(commit)?.1,
            Some(_) => after,
        };
        let (rest_selectors, rest) = Many(RestSelector(self.0)).run(after).map_err(commit)?;
        Ok((
            AnnotatedName {
                name,
                class: class.into_iter().map(|(segment, _)| segment).collect(),
                qualident,
                rest: rest_selectors,
            },
            rest,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{AnnotatedReference, Qualifier, Selected, Unreferenced};
    use crate::parser::grammar::Lexeme;
    use crate::parser::operators::{Assignment, Expression, Operand, STATEMENT_OPERAND, UNARY};
    use crate::parser::projection::Tree;
    use crate::parser::selectors::Segment;
    use crate::parser::{Diagnostic, ParseError};

    use crate::parser::{Parser, Scanned};

    type Case<'c> = (&'c str, Result<&'c str, (usize, &'c str)>);

    #[test]
    fn when_expression_with_type_annotations_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 43] = [
            (
                "@A B::m",
                Ok("(MethodReference (ClassType (Annotation (QualifiedName))))"),
            ),
            (
                "@A int[]::new",
                Ok(
                    "(MethodReference (ArrayType (PrimitiveType (Annotation (QualifiedName))) (Dimension)))",
                ),
            ),
            (
                "@A this::m",
                Ok("(MethodReference (Annotation (QualifiedName)) (This))"),
            ),
            (
                "@A String.class;",
                Err((
                    15,
                    "no annotations are allowed in the type of a class literal",
                )),
            ),
            (
                "@A int.class;",
                Err((
                    12,
                    "no annotations are allowed in the type of a class literal",
                )),
            ),
            (
                "@A void.class;",
                Err((
                    13,
                    "no annotations are allowed in the type of a class literal",
                )),
            ),
            ("@A a.b;", Err((6, "illegal start of expression"))),
            ("@A a.this;", Err((9, "illegal start of expression"))),
            ("@A super.f;", Err((10, "illegal start of expression"))),
            ("@A f()", Err((0, "illegal start of expression"))),
            (
                "<T>@A String.class;",
                Err((
                    18,
                    "no annotations are allowed in the type of a class literal",
                )),
            ),
            ("<T>@A f.g;", Err((9, "illegal start of expression"))),
            ("<T>@A A::f;", Err((10, "illegal start of expression"))),
            ("<T>@A f();", Err((3, "illegal start of expression"))),
            (
                "f() @A [0]",
                Ok("(ArrayAccess (MethodCall (Name) (Arguments)) (Literal))"),
            ),
            (
                "f() @A() .g()",
                Ok("(MethodCall (MethodCall (Name) (Arguments)) (Arguments))"),
            ),
            (
                "f() @A() .g",
                Ok("(FieldAccess (MethodCall (Name) (Arguments)))"),
            ),
            (
                "f() @A() .new B()",
                Ok("(NewClass (MethodCall (Name) (Arguments)) (ClassType) (Arguments))"),
            ),
            ("f() @A .g();", Err((4, "illegal start of expression"))),
            (
                "f() @A ::g",
                Ok("(MethodReference (MethodCall (Name) (Arguments)))"),
            ),
            ("f() @A;", Err((4, "illegal start of expression"))),
            ("f() @A [b c]", Err((9, "']' expected"))),
            ("@A f().g;", Err((8, "illegal start of expression"))),
            (
                "@A f() @B ::g",
                Ok(
                    "(MethodReference (Annotation (QualifiedName)) (MethodCall (Name) (Arguments)))",
                ),
            ),
            ("@A this;", Err((0, "illegal start of expression"))),
            ("<T>@A this;", Err((3, "illegal start of expression"))),
            ("@A f()[0]", Err((0, "illegal start of expression"))),
            (
                "@A void.class.getName()",
                Err((0, "illegal start of expression")),
            ),
            ("<T>@A f(;", Err((8, "illegal start of expression"))),
            (
                "@A a.<T>b.class;",
                Err((
                    15,
                    "no annotations are allowed in the type of a class literal",
                )),
            ),
            (
                "@A a.super::m",
                Ok("(MethodReference (Annotation (QualifiedName)) (Super (Name)))"),
            ),
            ("@A x -> y", Err((0, "illegal start of expression"))),
            (
                "@A x -> {}::m",
                Ok(
                    "(MethodReference (Annotation (QualifiedName)) (Lambda (LambdaParameters) (Block)))",
                ),
            ),
            (
                "@A super::m",
                Ok("(MethodReference (Annotation (QualifiedName)) (Super))"),
            ),
            (
                "@A a.B::m",
                Ok("(MethodReference (ClassType (Annotation (QualifiedName))))"),
            ),
            (
                "@A a::m::n",
                Ok("(MethodReference (Annotation (QualifiedName)) (MethodReference (ClassType)))"),
            ),
            (
                "@A f().g::m",
                Ok(
                    "(MethodReference (Annotation (QualifiedName)) (FieldAccess (MethodCall (Name) (Arguments))))",
                ),
            ),
            (
                "@A B<T>::m",
                Ok(
                    "(MethodReference (ClassType (Annotation (QualifiedName)) (TypeArguments (ClassType))))",
                ),
            ),
            (
                "@A B.class::m",
                Ok("(MethodReference (Annotation (QualifiedName)) (ClassLiteral (ClassType)))"),
            ),
            (
                "@A void.class::m",
                Ok("(MethodReference (Annotation (QualifiedName)) (ClassLiteral (VoidType)))"),
            ),
            (
                "@A() (a)::m",
                Ok(
                    "(MethodReference (Annotation (QualifiedName) (AnnotationArguments)) (Parenthesized (Name)))",
                ),
            ),
            ("@A() (a);", Err((0, "illegal start of expression"))),
            ("@A -a::m;", Err((0, "illegal start of expression"))),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect(source);
            let mut parser = Parser::from(&scanned);

            let result = parser.read(Expression).map(|read| {
                parser
                    .weave(Tree::from(read), parser.scan.tokens)
                    .to_string()
            });

            assert_eq!(
                result,
                expected
                    .map(str::to_owned)
                    .map_err(|(offset, message): (usize, &str)| {
                        ParseError::Diagnostic(Diagnostic {
                            offset,
                            message: message.to_owned(),
                        })
                    }),
                "{source}"
            );
        }
    }

    #[test]
    fn when_statement_expression_with_an_annotated_head_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 10] = [
            (
                "a.@A B.c()",
                Ok("(MethodCall (ClassType (Annotation (QualifiedName))) (Arguments))"),
            ),
            (
                "a.b.@A C.d = 1",
                Ok("(Assignment (FieldAccess (ClassType (Annotation (QualifiedName)))) (Literal))"),
            ),
            (
                "a.@A B.@C D.e()",
                Ok(
                    "(MethodCall (ClassType (Annotation (QualifiedName)) (Annotation (QualifiedName))) (Arguments))",
                ),
            ),
            (
                "a.@A B++",
                Ok("(Postfix (ClassType (Annotation (QualifiedName))))"),
            ),
            ("a.@A b @B [0] = 1", Err((7, "illegal start of expression"))),
            (
                "a.@A b.c @B [0] = 1",
                Err((9, "illegal start of expression")),
            ),
            ("a.@A b @B ::c", Err((7, "illegal start of expression"))),
            (
                "a.@A b[0] @B [1] = 1",
                Ok(
                    "(Assignment (ArrayAccess (ArrayAccess (ClassType (Annotation (QualifiedName))) (Literal)) (Literal)) (Literal))",
                ),
            ),
            ("a.@A b @B [)]", Err((11, "illegal start of expression"))),
            (
                "a.@B this",
                Err((
                    5,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect(source);
            let mut parser = Parser::from(&scanned);

            let result = parser
                .read(Assignment(STATEMENT_OPERAND, UNARY))
                .map(|read| {
                    parser
                        .weave(Tree::from(read), parser.scan.tokens)
                        .to_string()
                });

            assert_eq!(
                result,
                expected
                    .map(str::to_owned)
                    .map_err(|(offset, message): (usize, &str)| {
                        ParseError::Diagnostic(Diagnostic {
                            offset,
                            message: message.to_owned(),
                        })
                    }),
                "{source}"
            );
        }
    }

    #[test]
    fn when_annotated_method_reference_with_each_qualifier_then_returns_its_split() {
        let cases = [
            ("@A a.B::m", "1 names a.B :: m"),
            ("@A @B super::m", "2 super :: m"),
            ("@A a.B.super::m", "1 super after a.B :: m"),
            ("@A f().g::m", "1 qualified named f with 1 selectors :: m"),
            ("@A B<T>::m", "1 typed named B with 0 selectors :: m"),
            (
                "@A B.class::m",
                "1 class literal named B with 0 selectors :: m",
            ),
            ("@A a::m::n", "1 referenced a::m with 0 selectors :: n"),
            ("@A this::m", "1 headed with 0 selectors :: m"),
            ("@A int[]::new", "1 basic :: new"),
            ("@A x -> {}::m", "1 lambda with 0 selectors :: m"),
            ("@A() (a)[0]::m", "1 parenthesized with 1 selectors :: m"),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect(source);
            let mut parser = Parser::from(&scanned);
            let text = |lexeme: Lexeme| &source[lexeme.token.start..lexeme.token.end];
            let names = |name: Lexeme, fields: Vec<(Lexeme, Lexeme)>| {
                std::iter::once(text(name))
                    .chain(fields.into_iter().map(|(_, field)| text(field)))
                    .collect::<Vec<_>>()
                    .join(".")
            };

            let described = match parser.read(UNARY) {
                Ok(Operand::Annotated(_, _, split)) => {
                    let AnnotatedReference {
                        annotations: (_, more),
                        qualifier,
                        reference,
                    } = *split;
                    let qualifier = match qualifier {
                        Qualifier::Names { name, fields } => {
                            format!("names {}", names(name, fields))
                        }
                        Qualifier::Super(_) => "super".to_owned(),
                        Qualifier::QualifiedSuper { name, segments, .. } => format!(
                            "super after {}",
                            std::iter::once(text(name))
                                .chain(segments.into_iter().map(|(_, segment)| match segment {
                                    Segment::Field(name) | Segment::Typed(_, name) => text(name),
                                }))
                                .collect::<Vec<_>>()
                                .join(".")
                        ),
                        Qualifier::Selected(Selected::Named { name, read, rest }) => format!(
                            "{} named {} with {} selectors",
                            match *read {
                                Unreferenced::Typed { .. } => "typed",
                                Unreferenced::ClassLiteral { .. } => "class literal",
                                Unreferenced::Qualified(_) => "qualified",
                            },
                            text(name),
                            rest.len()
                        ),
                        Qualifier::Selected(Selected::Referenced {
                            name,
                            fields,
                            reference,
                            rest,
                        }) => format!(
                            "referenced {}::{} with {} selectors",
                            names(name, fields),
                            text(reference.name),
                            rest.len()
                        ),
                        Qualifier::Selected(Selected::Headed(_, rest)) => {
                            format!("headed with {} selectors", rest.len())
                        }
                        Qualifier::Selected(Selected::Basic(_)) => "basic".to_owned(),
                        Qualifier::Selected(Selected::Lambda(_, rest)) => {
                            format!("lambda with {} selectors", rest.len())
                        }
                        Qualifier::Selected(Selected::Parenthesized(_, rest)) => {
                            format!("parenthesized with {} selectors", rest.len())
                        }
                    };
                    format!("{} {qualifier} :: {}", 1 + more.len(), text(reference.name))
                }
                _ => "no split".to_owned(),
            };

            assert_eq!(described, expected, "{source}");
        }
    }
}
