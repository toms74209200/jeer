use std::marker::PhantomData;

use super::grammar::{
    AT, Accept, Ahead, Alt, DOT, Fail, Fails, Failure, Grammar, Here, Input, Is, LEADING_NAME,
    LEFT_BRACKET, Lexeme, Many, Map, Message, Miss, Name, OneOf, Opt, Peek, Proposition, PushBack,
    RIGHT_BRACKET, Ran, Reason, Route, Rule, Seq,
};
use super::operators::Term;
use super::selectors::{
    COLON_COLON, ClassLiteral, End, OPEN_BRACKET, OpenIndex, Qualident, Qualified, Qualify, Rest,
    RestSelectors, Segment,
};
use super::spelling::Spelling;
use super::types::{
    ACCEPTED_TYPE_ARGUMENTS, ANNOTATIONS, DIMENSIONS, Dimension, PRIMITIVE, TYPE_ARGUMENTS,
    TypeArguments,
};
use super::{Parser, Scan};
use crate::lexer::token::{Keyword, Punct, TokenKind};

type Fields = Vec<(Lexeme, Lexeme)>;

#[derive(Clone)]
pub(crate) struct Arrayed {
    pub(crate) first: Dimension,
    pub(crate) dimensions: Vec<Dimension>,
    pub(crate) suffix: Option<ClassLiteral>,
}

#[derive(Clone)]
pub(crate) struct Generic {
    pub(crate) arguments: TypeArguments,
    pub(crate) members: Vec<(Lexeme, (Lexeme, Option<TypeArguments>))>,
    pub(crate) dimensions: Vec<Dimension>,
}

#[derive(Clone)]
pub(crate) enum Typed {
    Array(Arrayed),
    Generic(Generic),
}

#[derive(Clone)]
pub(crate) enum Read {
    Typed {
        fields: Fields,
        typed: Typed,
    },
    ClassLiteral {
        fields: Fields,
        literal: ClassLiteral,
    },
    Referenced {
        fields: Fields,
    },
    Qualified(Qualident),
}

enum Reading {
    Decided(Read),
    Plain {
        segments: Vec<(Lexeme, Segment)>,
        fields: Fields,
    },
}

#[derive(Clone)]
pub(crate) struct Named {
    pub(crate) name: Lexeme,
    pub(crate) read: Read,
    pub(crate) rest: Vec<Rest>,
}

#[derive(Clone)]
pub(crate) enum BasicTerm {
    Primitive {
        keyword: Lexeme,
        dimensions: Vec<Dimension>,
        suffix: Option<ClassLiteral>,
        rest: Vec<Rest>,
    },
    Void {
        keyword: Lexeme,
        literal: ClassLiteral,
        rest: Vec<Rest>,
    },
}

enum Unbound {
    Member,
    Expression,
}

fn unbound(parser: &Parser, at: usize, depth: isize) -> Unbound {
    match parser.kind(at) {
        TokenKind::Identifier
        | TokenKind::Keyword(
            Keyword::Underscore
            | Keyword::Extends
            | Keyword::Super
            | Keyword::Byte
            | Keyword::Short
            | Keyword::Int
            | Keyword::Long
            | Keyword::Float
            | Keyword::Double
            | Keyword::Boolean
            | Keyword::Char,
        )
        | TokenKind::Punct(
            Punct::Question
            | Punct::Dot
            | Punct::RBracket
            | Punct::LBracket
            | Punct::Comma
            | Punct::At,
        ) => unbound(parser, at + 1, depth),
        TokenKind::Punct(Punct::LParen) => skipped(parser, at, 0, depth),
        TokenKind::Punct(Punct::Lt) => unbound(parser, at + 1, depth + 1),
        TokenKind::Punct(closer @ (Punct::Gt | Punct::GtGt | Punct::GtGtGt)) => {
            let closed = depth
                - match closer {
                    Punct::GtGtGt => 3,
                    Punct::GtGt => 2,
                    _ => 1,
                };
            match (closed, parser.kind(at + 1)) {
                (0, TokenKind::Punct(Punct::Dot | Punct::LBracket | Punct::ColonColon)) => {
                    Unbound::Member
                }
                (0, _) => Unbound::Expression,
                _ => unbound(parser, at + 1, closed),
            }
        }
        _ => Unbound::Expression,
    }
}

fn skipped(parser: &Parser, at: usize, nesting: usize, depth: isize) -> Unbound {
    match (parser.kind(at), nesting) {
        (TokenKind::Eof, _) => Unbound::Expression,
        (TokenKind::Punct(Punct::LParen), _) => skipped(parser, at + 1, nesting + 1, depth),
        (TokenKind::Punct(Punct::RParen), 1) => unbound(parser, at + 1, depth),
        (TokenKind::Punct(Punct::RParen), _) => {
            skipped(parser, at + 1, nesting.saturating_sub(1), depth)
        }
        _ => skipped(parser, at + 1, nesting, depth),
    }
}

#[derive(Clone, Copy)]
struct UnboundMemberRef;

impl Grammar for UnboundMemberRef {
    type Output = ();
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (), Miss> {
        let parser = Parser {
            scan: input.scan,
            pos: input.pos,
            raw: 0,
            severed: input.severed,
        };
        match parser.kind(0) {
            TokenKind::Punct(Punct::Lt) => match unbound(&parser, 0, 0) {
                Unbound::Member => Ok(((), input)),
                Unbound::Expression => Err(Miss::Declined),
            },
            _ => Err(Miss::Declined),
        }
    }
}

const CLASS: Is = Is(Accept::Class);

pub(super) const CLOSE_BRACKET: OneOf = OneOf(&[TokenKind::Punct(Punct::RBracket)]);

const VOID: OneOf = OneOf(&[TokenKind::Keyword(Keyword::Void)]);

type SuffixGrammar = Alt<
    Map<Seq<Is, Is>, fn((Lexeme, Lexeme)) -> Option<ClassLiteral>>,
    Alt<Map<Peek<OneOf>, fn(()) -> Option<ClassLiteral>>, Fail<Option<ClassLiteral>>>,
>;

const SUFFIX: SuffixGrammar = Alt(
    Map(Seq(DOT, CLASS), |(dot, keyword)| {
        Some(ClassLiteral { dot, keyword })
    }),
    Alt(
        Map(Peek(COLON_COLON), |()| None),
        Fail(Message::DotClassExpected, Rule::Current, PhantomData),
    ),
);

#[derive(Clone, Copy)]
struct AnnotatedSuffix;

impl Grammar for AnnotatedSuffix {
    type Output = Option<ClassLiteral>;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Option<ClassLiteral>> {
        match Seq(SUFFIX, Here).run(input)? {
            ((Some(_), (at, split)), _) => Err(Failure {
                reason: Reason::Failed(Proposition {
                    message: Message::NoAnnotationsOnDotClass(Route::Reported),
                    rule: Rule::Current,
                    at,
                    severed: split,
                }),
                committed: true,
            }),
            ((None, _), rest) => Ok((None, rest)),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct TypedStart;

impl Grammar for TypedStart {
    type Output = ();
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (), Miss> {
        Alt(
            Peek(Ahead(ANNOTATIONS, Ahead(OPEN_BRACKET, CLOSE_BRACKET))),
            UnboundMemberRef,
        )
        .run(input)
    }
}

#[derive(Clone, Copy)]
struct ArrayEnd;

impl Grammar for ArrayEnd {
    type Output = Typed;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Typed, Miss> {
        let ((), input) =
            Peek(Ahead(ANNOTATIONS, Ahead(OPEN_BRACKET, CLOSE_BRACKET))).run(input)?;
        let commit = |failure: Failure| {
            Miss::Failed(Failure {
                committed: true,
                ..failure
            })
        };
        let ((annotations, (open, close)), rest) =
            Seq(ANNOTATIONS, Seq(LEFT_BRACKET, RIGHT_BRACKET))
                .run(input)
                .map_err(commit)?;
        let (dimensions, rest) = DIMENSIONS.run(rest).map_err(commit)?;
        let first = Dimension {
            annotations,
            open,
            close,
        };
        let annotated = std::iter::once(&first)
            .chain(&dimensions)
            .any(|dimension| !dimension.annotations.is_empty());
        let (suffix, rest) = match annotated {
            true => AnnotatedSuffix.run(rest),
            false => SUFFIX.run(rest),
        }
        .map_err(commit)?;
        Ok((
            Typed::Array(Arrayed {
                first,
                dimensions,
                suffix,
            }),
            rest,
        ))
    }
}

type Members = Vec<(Lexeme, (Lexeme, Option<TypeArguments>))>;

#[derive(Clone, Copy)]
struct GenericEnd;

impl Grammar for GenericEnd {
    type Output = Typed;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Typed, Miss> {
        let ((), input) = UnboundMemberRef.run(input)?;
        let commit = |failure: Failure| {
            Miss::Failed(Failure {
                committed: true,
                ..failure
            })
        };
        let ((arguments, members), rest): ((TypeArguments, Members), _) = Seq(
            ACCEPTED_TYPE_ARGUMENTS,
            Many(Seq(DOT, Seq(Name, Opt(TYPE_ARGUMENTS)))),
        )
        .run(input)
        .map_err(|miss| miss.settle().map_or(Miss::Declined, commit))?;
        let mode = match members.is_empty() {
            true => rest.scan.mode,
            false => rest.scan.mode.selected_type(),
        };
        let (dimensions, rest) = Term(mode, DIMENSIONS).run(rest).map_err(commit)?;
        match rest.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Punct(Punct::ColonColon)) => Ok((
                Typed::Generic(Generic {
                    arguments,
                    members,
                    dimensions,
                }),
                rest,
            )),
            _ => Err(commit(Failure {
                reason: Reason::Failed(Proposition {
                    message: Message::from(mode),
                    rule: Rule::Current,
                    at: rest.pos,
                    severed: rest.severed,
                }),
                committed: true,
            })),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct LoopAnnotations;

impl Grammar for LoopAnnotations {
    type Output = ();
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (), Miss> {
        let commit = |failure: Failure| {
            Miss::Failed(Failure {
                committed: true,
                ..failure
            })
        };
        let ((), annotated) = Peek(AT).run(input)?;
        let (_, indexed) = ANNOTATIONS.run(annotated).map_err(commit)?;
        match (
            indexed.current().map(|lexeme| lexeme.token.kind),
            indexed.scan.pushback,
        ) {
            (Some(TokenKind::Punct(Punct::Ellipsis)), PushBack::Permitted) => Ok((
                (),
                Input {
                    scan: Scan {
                        pushed: Some(input.pos),
                        ..indexed.scan
                    },
                    ..indexed
                },
            )),
            _ => {
                let (_, stood) = Opt(OpenIndex).run(indexed).map_err(commit)?;
                Fail(
                    Message::IllegalStartOfExpression,
                    Rule::Earlier(input.pos),
                    PhantomData,
                )
                .run(stood)
                .map_err(commit)
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct NameTerm;

impl Grammar for NameTerm {
    type Output = Named;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Named> {
        let ((name, Qualident { segments, end }), rest) = Seq(LEADING_NAME, Qualify).run(input)?;
        let commit = |failure: Failure| Failure {
            committed: true,
            ..failure
        };
        if segments.is_empty()
            && let Some(End::Call(_)) = &end
            && Spelling(name.token, input.scan.scanned) == "yield"
        {
            return Fail(Message::InvalidYield, Rule::Earlier(name.at), PhantomData)
                .run(rest)
                .map_err(commit);
        }
        let illegal = |at: usize, split| Failure {
            reason: Reason::Failed(Proposition {
                message: Message::IllegalStartOfExpression,
                rule: Rule::Current,
                at,
                severed: split,
            }),
            committed: true,
        };
        let fields: Option<Fields> = segments
            .iter()
            .map(|(dot, segment)| match segment {
                Segment::Field(field) => Some((*dot, *field)),
                Segment::Typed(..) => None,
            })
            .collect();
        let ends = Opt(Alt(ArrayEnd, GenericEnd));
        let (reading, rest) = match (end, fields) {
            (None, Some(fields)) => match ends.run(rest).map_err(commit)? {
                (Some(typed), rest) => (Reading::Decided(Read::Typed { fields, typed }), rest),
                (None, rest) => (Reading::Plain { segments, fields }, rest),
            },
            (None, None) => {
                let (_, after) = Alt(
                    Alt(ArrayEnd, GenericEnd),
                    Fail::<Typed>(
                        Message::IllegalStartOfExpression,
                        Rule::Current,
                        PhantomData,
                    ),
                )
                .run(rest)
                .map_err(commit)?;
                return Err(illegal(after.pos, after.severed));
            }
            (Some(End::Dotted(dot, qualified)), Some(fields)) => match *qualified {
                Qualified::Class(keyword) => (
                    Reading::Decided(Read::ClassLiteral {
                        fields,
                        literal: ClassLiteral { dot, keyword },
                    }),
                    rest,
                ),
                qualified => (
                    Reading::Decided(Read::Qualified(Qualident {
                        segments,
                        end: Some(End::Dotted(dot, Box::new(qualified))),
                    })),
                    rest,
                ),
            },
            (end, _) => (
                Reading::Decided(Read::Qualified(Qualident { segments, end })),
                rest,
            ),
        };
        let looping = matches!(
            reading,
            Reading::Plain { .. } | Reading::Decided(Read::Qualified(Qualident { end: None, .. }))
        );
        let rest = match looping {
            true => Opt(LoopAnnotations).run(rest).map_err(commit)?.1,
            false => rest,
        };
        let (rest_selectors, rest) = RestSelectors.run(rest).map_err(commit)?;
        let read = match (reading, rest_selectors.first()) {
            (Reading::Plain { fields, .. }, Some(Rest::Reference(_))) => {
                Read::Referenced { fields }
            }
            (Reading::Plain { segments, .. }, _) => Read::Qualified(Qualident {
                segments,
                end: None,
            }),
            (Reading::Decided(read), _) => read,
        };
        Ok((
            Named {
                name,
                read,
                rest: rest_selectors,
            },
            rest,
        ))
    }
}

#[derive(Clone, Copy)]
pub(super) struct BasicTermGrammar;

impl Grammar for BasicTermGrammar {
    type Output = BasicTerm;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, BasicTerm, Miss> {
        let commit = |failure: Failure| {
            Miss::Failed(Failure {
                committed: true,
                ..failure
            })
        };
        let (keyword, rest) = match VOID.run(input) {
            Ok(void) => void,
            Err(_) => PRIMITIVE.run(input)?,
        };
        match (
            keyword.token.kind,
            rest.current().map(|lexeme| lexeme.token.kind),
        ) {
            (TokenKind::Keyword(Keyword::Void), Some(TokenKind::Punct(Punct::Dot))) => {
                let ((dot, class), rest) = Seq(DOT, CLASS).run(rest).map_err(commit)?;
                let (rest_selectors, rest) = RestSelectors.run(rest).map_err(commit)?;
                Ok((
                    BasicTerm::Void {
                        keyword,
                        literal: ClassLiteral {
                            dot,
                            keyword: class,
                        },
                        rest: rest_selectors,
                    },
                    rest,
                ))
            }
            (TokenKind::Keyword(Keyword::Void), _) => Fail(
                Message::IllegalStartOfExpression,
                Rule::Earlier(keyword.at),
                PhantomData,
            )
            .run(rest)
            .map_err(commit),
            (_, _) => {
                let (dimensions, rest) = DIMENSIONS.run(rest).map_err(commit)?;
                let (suffix, rest) = match dimensions
                    .iter()
                    .any(|dimension| !dimension.annotations.is_empty())
                {
                    true => AnnotatedSuffix.run(rest),
                    false => SUFFIX.run(rest),
                }
                .map_err(commit)?;
                let (rest_selectors, rest) = RestSelectors.run(rest).map_err(commit)?;
                Ok((
                    BasicTerm::Primitive {
                        keyword,
                        dimensions,
                        suffix,
                        rest: rest_selectors,
                    },
                    rest,
                ))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::NameTerm;
    use crate::parser::grammar::{Any, Pushing};
    use crate::parser::operators::{Expression, Mode, NO_LAMBDA, Term};
    use crate::parser::projection::Tree;
    use crate::parser::{Diagnostic, ParseError};

    use crate::parser::syntax::Element;
    use crate::parser::{Parser, Scanned};

    type Case<'c> = (&'c str, Result<&'c str, (usize, &'c str)>);

    #[test]
    fn when_expression_with_a_name_or_basic_type_that_starts_a_type_then_returns_its_tree_or_javac_s_error()
     {
        let cases: [Case; 36] = [
            ("a.class", Ok("(ClassLiteral (ClassType))")),
            ("a.b.class", Ok("(ClassLiteral (ClassType))")),
            ("a.b::m", Ok("(MethodReference (ClassType))")),
            (
                "A::<T>f",
                Ok("(MethodReference (ClassType) (TypeArguments (ClassType)))"),
            ),
            (
                "a[].class",
                Ok("(ClassLiteral (ArrayType (ClassType) (Dimension)))"),
            ),
            (
                "a.b[][]::new",
                Ok("(MethodReference (ArrayType (ClassType) (Dimension) (Dimension)))"),
            ),
            (
                "a.B<C>.D::m",
                Ok("(MethodReference (ClassType (TypeArguments (ClassType))))"),
            ),
            (
                "A<B>[]::new",
                Ok(
                    "(MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension)))",
                ),
            ),
            ("a < b > c", Ok("(Binary (Binary (Name) (Name)) (Name))")),
            (
                "int[].class",
                Ok("(ClassLiteral (ArrayType (PrimitiveType) (Dimension)))"),
            ),
            (
                "int[]::new",
                Ok("(MethodReference (ArrayType (PrimitiveType) (Dimension)))"),
            ),
            ("void.class", Ok("(ClassLiteral (VoidType))")),
            ("a.b[0]", Ok("(ArrayAccess (FieldAccess (Name)) (Literal))")),
            ("a.this", Ok("(This (Name))")),
            (
                "a[].class.getName()",
                Ok("(MethodCall (ClassLiteral (ArrayType (ClassType) (Dimension))) (Arguments))"),
            ),
            ("a[].x", Err((4, "class expected"))),
            ("a[]", Err((3, "reached end of file while parsing"))),
            ("int.x", Err((4, "class expected"))),
            ("void[]", Err((0, "illegal start of expression"))),
            (
                "a @A [].class;",
                Err((
                    13,
                    "no annotations are allowed in the type of a class literal",
                )),
            ),
            ("a<b>.c;", Err((6, "illegal start of type"))),
            ("a<b>[];", Err((6, "illegal start of expression"))),
            ("int @A;", Err((4, "illegal start of expression"))),
            ("a @A x", Err((2, "illegal start of expression"))),
            ("A<B>[0]::m", Err((5, "']' expected"))),
            ("a<b,>::m", Err((4, "illegal start of type"))),
            ("a<b c>::m", Err((3, "> expected"))),
            ("a.<T>b[];", Err((8, "'.class' expected"))),
            ("a.<T>b[].class;", Err((14, "illegal start of expression"))),
            ("a.<T>b<c>::m", Err((9, "illegal start of expression"))),
            ("a @A [b c];", Err((2, "illegal start of expression"))),
            ("a @A [b];", Err((2, "illegal start of expression"))),
            ("a[] @A ::new", Err((4, "illegal start of expression"))),
            ("int[] @A ::new", Err((6, "illegal start of expression"))),
            ("a<b>[] @A ::new", Err((7, "illegal start of expression"))),
            ("a<b>.c[] @A ::new", Err((9, "illegal start of type"))),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect(source);
            let mut parser = Parser::from(&scanned);

            let result = parser
                .read(Expression)
                .map(|read| parser.weave(Tree::from(read)).to_string());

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
    fn when_case_constant_with_a_lambda_in_an_index_after_a_name_then_returns_javac_s_error() {
        let (scanned, _) = Scanned::new("a[(b) -> c] -> 1").expect("the source lexes");
        let mut parser = Parser::from(&scanned);

        let result = parser.read(NO_LAMBDA).map(|read| {
            let tree = Tree::from(read);
            Element::Node(parser.weave(tree))
        });

        assert_eq!(
            result.err(),
            Some(ParseError::Diagnostic(Diagnostic {
                offset: 5,
                message: "']' expected".to_owned()
            }))
        );
    }

    #[test]
    fn when_name_with_annotations_that_no_dimension_follows_then_returns_their_place_or_javac_s_error()
     {
        let permitted = |parser: &mut Parser| {
            parser
                .read(Pushing(Term(Mode::Lambdas, NameTerm)))
                .map(|(_, pushed)| pushed)
        };
        let refused = |parser: &mut Parser| {
            parser
                .read(Term(Mode::Lambdas, NameTerm))
                .map(|_| None::<usize>)
        };
        type Take<'c> = &'c dyn Fn(&mut Parser) -> Result<Option<usize>, ParseError>;
        let cases: [(&str, Take, _); 9] = [
            ("a @A ... c", &permitted, Ok((Some(2), "..."))),
            ("a.b @A @B(1) ... c", &permitted, Ok((Some(4), "..."))),
            ("a ... c", &permitted, Ok((None, "..."))),
            (
                "a @A c",
                &permitted,
                Err((2, "illegal start of expression")),
            ),
            (
                "a @A [0] ...",
                &permitted,
                Err((2, "illegal start of expression")),
            ),
            (
                "a.<T>b @A ... c",
                &permitted,
                Err((10, "illegal start of expression")),
            ),
            ("a @A(1 2) ... c", &permitted, Err((6, "')' expected"))),
            (
                "a @A ... c",
                &refused,
                Err((2, "illegal start of expression")),
            ),
            ("a ... c", &refused, Ok((None, "..."))),
        ];
        for (source, take, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let read = take(&mut parser).map(|pushed| {
                let next = parser.read(Any).expect("a token follows");
                (
                    pushed
                        .and_then(|at| scanned.lexeme(at))
                        .map(|lexeme| lexeme.token.start),
                    &source[next.token.start..next.token.end],
                )
            });

            assert_eq!(
                read,
                expected.map_err(|(offset, message): (usize, &str)| {
                    ParseError::Diagnostic(Diagnostic {
                        offset,
                        message: message.to_owned(),
                    })
                }),
                "{source}"
            );
        }
    }
}
