use super::grammar::{
    AT, Ahead, Alt, DOT, Failure, Grammar, Here, IDENTIFIER, Input, Lexeme, Many, Map, Message,
    Miss, Name, Opt, Peek, Proposition, Ran, Reason, Rule, Seq,
};
use super::modifiers::Annotation;
use super::names::LoopAnnotations;
use super::operators::{Mode, Operand, Unary};
use super::projection::Tree;
use super::selectors::{Qualident, Qualify, Rest, RestSelector};
use super::syntax::NodeKind;
use super::types::ANNOTATIONS;
use crate::lexer::token::Token;

enum Tag {
    Reference(Box<Operand>),
    ClassSelect,
    Select,
    Other,
}

fn tag(operand: Operand) -> Tag {
    match Tree::from(operand.clone()) {
        Tree {
            kind: NodeKind::MethodReference,
            ..
        } => Tag::Reference(Box::new(operand)),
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
        let ((annotations, operand), rest) =
            Seq(ANNOTATIONS, Unary(self.0))
                .run(input)
                .map_err(|failure| {
                    Miss::Failed(Failure {
                        committed: true,
                        ..failure
                    })
                })?;
        match tag(operand) {
            Tag::Reference(reference) => Ok((Operand::Annotated(annotations, reference), rest)),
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
            Tag::Select | Tag::Reference(_) => Err(failed(Message::IllegalStartOfExpression, rest)),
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
        let ((name, mut class), _): ((Lexeme, Vec<Ended>), _) = Seq(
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
    use crate::parser::operators::{Assignment, Expression, STATEMENT_OPERAND, UNARY};
    use crate::parser::projection::Tree;

    use crate::parser::{Parser, Scanned};

    type Case<'c> = (&'c str, Result<&'c str, (usize, &'c str)>);

    #[test]
    fn when_expression_with_type_annotations_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 34] = [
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
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect(source);
            let mut parser = Parser::from(&scanned);

            let result = parser
                .read(Expression)
                .map(|read| parser.weave(Tree::from(read)).to_string())
                .map_err(|error| (error.offset, error.message));

            assert_eq!(
                result,
                expected
                    .map(str::to_owned)
                    .map_err(|(offset, message)| (offset, message.to_owned())),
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
                .map(|read| parser.weave(Tree::from(read)).to_string())
                .map_err(|error| (error.offset, error.message));

            assert_eq!(
                result,
                expected
                    .map(str::to_owned)
                    .map_err(|(offset, message)| (offset, message.to_owned())),
                "{source}"
            );
        }
    }
}
