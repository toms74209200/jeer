use super::Parser;
use super::grammar::{
    Accept, Failure, Grammar, Input, Is, Lexeme, Many, Map, Miss, OneOf, Ran, Seq,
};
use super::lambdas::LambdaTerm;
use super::modifiers::annotation_end;
use super::operators::{Assigned, Assignment, Mode, Operand, Unary};
use super::selectors::{Rest, RestSelector};
use super::types::{ArgumentType, UNRESTRICTED_SELECTED_TYPE_OR_VOID, Unrestricted};
use crate::lexer::token::{Keyword, Punct, TokenKind};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Explicitly(());

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Implicitly(());

#[derive(Debug, Clone, Copy, PartialEq)]
enum Parens {
    Cast,
    ExplicitLambda(Explicitly),
    ImplicitLambda(Implicitly),
    Parenthesized,
}

#[derive(Clone)]
pub(crate) struct Cast {
    pub(crate) open: Lexeme,
    pub(crate) ty: Unrestricted<ArgumentType>,
    pub(crate) bounds: Vec<(Lexeme, Unrestricted<ArgumentType>)>,
    pub(crate) close: Lexeme,
    pub(crate) operand: Operand,
}

#[derive(Clone)]
pub(crate) struct Parenthesized {
    pub(crate) open: Lexeme,
    pub(crate) expression: Assigned,
    pub(crate) close: Lexeme,
}

fn analyze(
    parser: &Parser,
    at: usize,
    depth: isize,
    typed: bool,
    default: Parens,
    mode: Mode,
) -> Parens {
    match parser.kind(at) {
        TokenKind::Punct(Punct::Comma) => analyze(parser, at + 1, depth, true, default, mode),
        TokenKind::Keyword(Keyword::Extends | Keyword::Super)
        | TokenKind::Punct(Punct::Dot | Punct::Amp) => {
            analyze(parser, at + 1, depth, typed, default, mode)
        }
        TokenKind::Punct(Punct::Question) => match parser.kind(at + 1) {
            TokenKind::Keyword(Keyword::Extends | Keyword::Super) => {
                analyze(parser, at + 1, depth, true, default, mode)
            }
            _ => analyze(parser, at + 1, depth, typed, default, mode),
        },
        TokenKind::Keyword(
            Keyword::Byte
            | Keyword::Short
            | Keyword::Int
            | Keyword::Long
            | Keyword::Float
            | Keyword::Double
            | Keyword::Boolean
            | Keyword::Char
            | Keyword::Void,
        ) => match parser.kind(at + 1) {
            TokenKind::Punct(Punct::RParen) => Parens::Cast,
            TokenKind::Identifier
            | TokenKind::Keyword(Keyword::Underscore | Keyword::Assert | Keyword::Enum) => {
                Parens::ExplicitLambda(Explicitly(()))
            }
            _ => analyze(parser, at + 1, depth, typed, default, mode),
        },
        TokenKind::Punct(Punct::LParen) => match (at, parser.kind(at + 1)) {
            (0, TokenKind::Punct(Punct::RParen)) => Parens::ExplicitLambda(Explicitly(())),
            (0, _) => analyze(parser, at + 1, depth, typed, default, mode),
            _ => Parens::Parenthesized,
        },
        TokenKind::Punct(Punct::RParen) => match (typed, parser.kind(at + 1)) {
            (true, _)
            | (
                false,
                TokenKind::Punct(Punct::Bang | Punct::Tilde | Punct::LParen)
                | TokenKind::IntegerLiteral
                | TokenKind::FloatingLiteral
                | TokenKind::CharLiteral
                | TokenKind::StringLiteral
                | TokenKind::TextBlock
                | TokenKind::True
                | TokenKind::False
                | TokenKind::Null
                | TokenKind::Identifier
                | TokenKind::Keyword(
                    Keyword::This
                    | Keyword::Super
                    | Keyword::New
                    | Keyword::Assert
                    | Keyword::Enum
                    | Keyword::Underscore
                    | Keyword::Switch
                    | Keyword::Byte
                    | Keyword::Short
                    | Keyword::Char
                    | Keyword::Int
                    | Keyword::Long
                    | Keyword::Float
                    | Keyword::Double
                    | Keyword::Boolean
                    | Keyword::Void,
                ),
            ) => Parens::Cast,
            _ => default,
        },
        TokenKind::Identifier
        | TokenKind::Keyword(Keyword::Underscore | Keyword::Assert | Keyword::Enum) => {
            match (parser.kind(at + 1), parser.kind(at + 2), depth, mode) {
                (
                    TokenKind::Identifier
                    | TokenKind::Keyword(Keyword::Underscore | Keyword::Assert | Keyword::Enum),
                    _,
                    _,
                    _,
                ) => Parens::ExplicitLambda(Explicitly(())),
                (
                    TokenKind::Punct(Punct::RParen),
                    TokenKind::Punct(Punct::Arrow),
                    _,
                    Mode::Lambdas,
                ) => Parens::ImplicitLambda(Implicitly(())),
                (
                    TokenKind::Punct(Punct::RParen),
                    TokenKind::Punct(Punct::Arrow),
                    _,
                    Mode::NoLambda,
                ) => Parens::Parenthesized,
                (TokenKind::Punct(Punct::Comma), _, 0, _) => analyze(
                    parser,
                    at + 1,
                    depth,
                    false,
                    Parens::ImplicitLambda(Implicitly(())),
                    mode,
                ),
                _ => analyze(parser, at + 1, depth, false, default, mode),
            }
        }
        TokenKind::Keyword(Keyword::Final) | TokenKind::Punct(Punct::Ellipsis) => {
            Parens::ExplicitLambda(Explicitly(()))
        }
        TokenKind::Punct(Punct::At) => analyze(
            parser,
            annotation_end(parser, at + 1) + 1,
            depth,
            true,
            default,
            mode,
        ),
        TokenKind::Punct(Punct::LBracket) => match (parser.kind(at + 1), parser.kind(at + 2)) {
            (
                TokenKind::Punct(Punct::RBracket),
                TokenKind::Identifier
                | TokenKind::Keyword(Keyword::Underscore | Keyword::Assert | Keyword::Enum),
            ) => Parens::ExplicitLambda(Explicitly(())),
            (TokenKind::Punct(Punct::RBracket), TokenKind::Punct(Punct::RParen | Punct::Amp)) => {
                Parens::Cast
            }
            (TokenKind::Punct(Punct::RBracket), _) => {
                analyze(parser, at + 2, depth, true, default, mode)
            }
            _ => Parens::Parenthesized,
        },
        TokenKind::Punct(Punct::Lt) => analyze(parser, at + 1, depth + 1, typed, default, mode),
        TokenKind::Punct(closer @ (Punct::Gt | Punct::GtGt | Punct::GtGtGt)) => {
            let closed = depth
                - match closer {
                    Punct::GtGtGt => 3,
                    Punct::GtGt => 2,
                    _ => 1,
                };
            match (
                closed,
                parser.kind(at + 1),
                parser.kind(at + 2),
                parser.kind(at + 3),
            ) {
                (0, TokenKind::Punct(Punct::RParen | Punct::Amp), _, _) => Parens::Cast,
                (
                    0,
                    TokenKind::Identifier
                    | TokenKind::Keyword(Keyword::Underscore | Keyword::Assert | Keyword::Enum),
                    TokenKind::Punct(Punct::Comma),
                    _,
                )
                | (
                    0,
                    TokenKind::Identifier
                    | TokenKind::Keyword(Keyword::Underscore | Keyword::Assert | Keyword::Enum),
                    TokenKind::Punct(Punct::RParen),
                    TokenKind::Punct(Punct::Arrow),
                )
                | (0, TokenKind::Punct(Punct::Ellipsis), _, _) => {
                    Parens::ExplicitLambda(Explicitly(()))
                }
                (0, _, _, _) => analyze(parser, at + 1, closed, true, default, mode),
                (..0, _, _, _) => Parens::Parenthesized,
                _ => analyze(parser, at + 1, closed, typed, default, mode),
            }
        }
        _ => default,
    }
}

const LEFT_PAREN: Is = Is(Accept::LeftParen);

pub(super) const RIGHT_PAREN: Is = Is(Accept::RightParen);

const AMP: OneOf = OneOf(&[TokenKind::Punct(Punct::Amp)]);

#[derive(Clone, Copy)]
struct CastTerm(Mode);

impl Grammar for CastTerm {
    type Output = Operand;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Operand> {
        let ((open, (ty, (bounds, (close, operand)))), rest) = Seq(
            LEFT_PAREN,
            Seq(
                UNRESTRICTED_SELECTED_TYPE_OR_VOID,
                Seq(
                    Many(Seq(AMP, UNRESTRICTED_SELECTED_TYPE_OR_VOID)),
                    Seq(RIGHT_PAREN, Unary(self.0)),
                ),
            ),
        )
        .run(input)?;
        Ok((
            Operand::Cast(Box::new(Cast {
                open,
                ty,
                bounds,
                close,
                operand,
            })),
            rest,
        ))
    }
}

type Read = (Lexeme, (Assigned, (Lexeme, Vec<Rest>)));

#[derive(Clone, Copy)]
struct ParenthesizedTerm(Mode);

impl Grammar for ParenthesizedTerm {
    type Output = Operand;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Operand> {
        let ((open, (expression, (close, selectors))), rest): (Read, _) = Seq(
            LEFT_PAREN,
            Seq(
                Assignment(Unary(self.0), Unary(self.0)),
                Seq(RIGHT_PAREN, Many(RestSelector(self.0))),
            ),
        )
        .run(input)?;
        Ok((
            Operand::Parenthesized(
                Box::new(Parenthesized {
                    open,
                    expression,
                    close,
                }),
                selectors,
            ),
            rest,
        ))
    }
}

#[derive(Clone, Copy)]
pub(super) struct Parenthesis(pub(super) Mode);

impl Grammar for Parenthesis {
    type Output = Operand;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Operand, Miss> {
        let lambda = |term: LambdaTerm, input: Input<'a>| {
            Map(term, |(lambda, rest)| Operand::Lambda(lambda, rest)).run(input)
        };
        let (parens, _) = Analyzed(self.0).run(input)?;
        match parens {
            Parens::Cast => CastTerm(self.0).run(input),
            Parens::ExplicitLambda(explicitly) => lambda(explicitly.into(), input),
            Parens::ImplicitLambda(implicitly) => lambda(implicitly.into(), input),
            Parens::Parenthesized => ParenthesizedTerm(self.0).run(input),
        }
        .map_err(|failure| {
            Miss::Failed(Failure {
                committed: true,
                ..failure
            })
        })
    }
}

#[derive(Clone, Copy)]
struct Analyzed(Mode);

impl Grammar for Analyzed {
    type Output = Parens;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Parens, Miss> {
        let parser = Parser {
            scan: input.scan,
            pos: input.pos,
            raw: 0,
            split: input.split,
        };
        match (parser.kind(0), input.split) {
            (TokenKind::Punct(Punct::LParen), None) => Ok((
                analyze(&parser, 0, 0, false, Parens::Parenthesized, self.0),
                input,
            )),
            _ => Err(Miss::Declined),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Grouping(pub(super) Mode);

impl Grammar for Grouping {
    type Output = Lexeme;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Lexeme, Miss> {
        match Analyzed(self.0).run(input)? {
            (Parens::Parenthesized, _) => Ok(LEFT_PAREN.run(input)?),
            (Parens::Cast | Parens::ExplicitLambda(_) | Parens::ImplicitLambda(_), _) => {
                Err(Miss::Declined)
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Casting(pub(super) Mode);

impl Grammar for Casting {
    type Output = ();
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (), Miss> {
        match Analyzed(self.0).run(input)? {
            (Parens::Cast, _) => Ok(Map(
                Seq(
                    LEFT_PAREN,
                    Seq(
                        UNRESTRICTED_SELECTED_TYPE_OR_VOID,
                        Many(Seq(AMP, UNRESTRICTED_SELECTED_TYPE_OR_VOID)),
                    ),
                ),
                |_| (),
            )
            .run(input)?),
            (Parens::Parenthesized | Parens::ExplicitLambda(_) | Parens::ImplicitLambda(_), _) => {
                Err(Miss::Declined)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::Scanned;
    use crate::parser::operators::{Expression, NO_LAMBDA_UNARY};
    use crate::parser::projection::Tree;

    use crate::parser::syntax::Element;

    type Case<'c> = (&'c str, Result<&'c str, (usize, &'c str)>);

    #[test]
    fn when_analyze_parens_with_each_token_it_decides_on_then_returns_javac_s_result() {
        let cases = [
            ("(a,) - 1", Parens::Cast),
            ("(a.B) c", Parens::Cast),
            ("(a & b) c", Parens::Cast),
            ("(A<? extends B>) - 1", Parens::Cast),
            ("(A<? super B>) - 1", Parens::Cast),
            ("(? extends) + 1", Parens::Cast),
            ("(? super) - 1", Parens::Cast),
            ("(a ? extends) + 1", Parens::Cast),
            ("(?) + 1", Parens::Parenthesized),
            ("(A<?>) - 1", Parens::Cast),
            ("(byte) - 1", Parens::Cast),
            ("(short) - 1", Parens::Cast),
            ("(int) - 1", Parens::Cast),
            ("(long) - 1", Parens::Cast),
            ("(float) - 1", Parens::Cast),
            ("(double) - 1", Parens::Cast),
            ("(boolean) - 1", Parens::Cast),
            ("(char) - 1", Parens::Cast),
            ("(void) - 1", Parens::Cast),
            ("(int[]) - 1", Parens::Cast),
            ("(f(a) b) c", Parens::Parenthesized),
            ("(@A) - 1", Parens::Cast),
            ("(a) !b", Parens::Cast),
            ("(a) ~b", Parens::Cast),
            ("(a) (b)", Parens::Cast),
            ("(a) 1", Parens::Cast),
            ("(a) 1.0", Parens::Cast),
            ("(a) 'b'", Parens::Cast),
            ("(a) \"b\"", Parens::Cast),
            ("(a) \"\"\"\nb\"\"\"", Parens::Cast),
            ("(a) true", Parens::Cast),
            ("(a) false", Parens::Cast),
            ("(a) null", Parens::Cast),
            ("(a) b", Parens::Cast),
            ("(a) this", Parens::Cast),
            ("(a) super", Parens::Cast),
            ("(a) new B()", Parens::Cast),
            ("(a) assert", Parens::Cast),
            ("(a) enum", Parens::Cast),
            ("(a) _", Parens::Cast),
            ("(a) switch", Parens::Cast),
            ("(a) byte", Parens::Cast),
            ("(a) short", Parens::Cast),
            ("(a) char", Parens::Cast),
            ("(a) int", Parens::Cast),
            ("(a) long", Parens::Cast),
            ("(a) float", Parens::Cast),
            ("(a) double", Parens::Cast),
            ("(a) boolean", Parens::Cast),
            ("(a) void", Parens::Cast),
            ("(a) + b", Parens::Parenthesized),
            ("(a) - b", Parens::Parenthesized),
            ("(a<b> c) - 1", Parens::Parenthesized),
            ("(@A B) - y", Parens::Parenthesized),
            ("(@a.B(1)) - 1", Parens::Cast),
            ("(@A(", Parens::Parenthesized),
            ("(a[]) - 1", Parens::Cast),
            ("(a[] & B) - 1", Parens::Cast),
            ("(a[]?) - 1", Parens::Cast),
            ("(a[) c", Parens::Parenthesized),
            ("(A<B>) - 1", Parens::Cast),
            ("(A<B> & C) - 1", Parens::Cast),
            ("(A<B>?) - 1", Parens::Cast),
            ("(A<B<C>>) - 1", Parens::Cast),
            ("(A<B<C<D>>>) - 1", Parens::Cast),
            ("(a > b) c", Parens::Parenthesized),
            ("(A<B<C>, D>) - 1", Parens::Cast),
            ("(a + b) c", Parens::Parenthesized),
            ("(int a) -> b", Parens::ExplicitLambda(Explicitly(()))),
            ("() -> b", Parens::ExplicitLambda(Explicitly(()))),
            ("(a b) -> c", Parens::ExplicitLambda(Explicitly(()))),
            ("(a) -> b", Parens::ImplicitLambda(Implicitly(()))),
            ("(a, 1) -> b", Parens::ImplicitLambda(Implicitly(()))),
            ("(a, b) -> c", Parens::ImplicitLambda(Implicitly(()))),
            ("(final a) -> b", Parens::ExplicitLambda(Explicitly(()))),
            ("(a... b) -> c", Parens::ExplicitLambda(Explicitly(()))),
            ("(a[] b) -> c", Parens::ExplicitLambda(Explicitly(()))),
            ("(A<B> c, d) -> e", Parens::ExplicitLambda(Explicitly(()))),
            ("(A<B> c) -> d", Parens::ExplicitLambda(Explicitly(()))),
            ("(A<B>... c) -> d", Parens::ExplicitLambda(Explicitly(()))),
            ("(a, 1", Parens::ImplicitLambda(Implicitly(()))),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect(source);
            let parser = Parser::from(&scanned);

            let result = analyze(&parser, 0, 0, false, Parens::Parenthesized, Mode::Lambdas);

            assert_eq!(result, expected, "{source}");
        }
    }

    #[test]
    fn when_analyze_parens_with_no_lambda_then_returns_parentheses_for_an_identifier_before_an_arrow()
     {
        let cases = [
            ("(a) -> b", Parens::Parenthesized),
            ("(a, b) -> c", Parens::Parenthesized),
            ("(a, b + 1) -> c", Parens::ImplicitLambda(Implicitly(()))),
            ("(int a) -> b", Parens::ExplicitLambda(Explicitly(()))),
            ("(A<B> c) -> d", Parens::ExplicitLambda(Explicitly(()))),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect(source);
            let parser = Parser::from(&scanned);

            let result = analyze(&parser, 0, 0, false, Parens::Parenthesized, Mode::NoLambda);

            assert_eq!(result, expected, "{source}");
        }
    }

    #[test]
    fn when_expression_with_a_cast_or_parentheses_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 38] = [
            ("(int) -a", Ok("(Cast (PrimitiveType) (Unary (Name)))")),
            ("(A & B) x", Ok("(Cast (ClassType) (ClassType) (Name))")),
            (
                "(int[]) x",
                Ok("(Cast (ArrayType (PrimitiveType) (Dimension)) (Name))"),
            ),
            ("(void) x", Ok("(Cast (VoidType) (Name))")),
            (
                "(T) x -> y",
                Ok("(Cast (ClassType) (Lambda (LambdaParameters) (Name)))"),
            ),
            ("(a).b", Ok("(FieldAccess (Parenthesized (Name)))")),
            (
                "(a)[0]",
                Ok("(ArrayAccess (Parenthesized (Name)) (Literal))"),
            ),
            ("(a)::m", Ok("(MethodReference (Parenthesized (Name)))")),
            ("(a)++", Ok("(Postfix (Parenthesized (Name)))")),
            (
                "(a + b) * c",
                Ok("(Binary (Parenthesized (Binary (Name) (Name))) (Name))"),
            ),
            ("((a))", Ok("(Parenthesized (Parenthesized (Name)))")),
            ("(a = b)", Ok("(Parenthesized (Assignment (Name) (Name)))")),
            ("(a", Err((2, "reached end of file while parsing"))),
            ("(var) x", Err((1, "'var' is not allowed here"))),
            ("(record) x", Err((1, "'record' is not allowed here"))),
            ("(yield) x", Err((1, "'yield' is not allowed here"))),
            ("(A & var) x", Err((5, "'var' is not allowed here"))),
            ("(A &) x", Err((4, "illegal start of type"))),
            ("(int) ", Err((6, "reached end of file while parsing"))),
            ("(a).+b", Err((4, "<identifier> expected"))),
            ("(@A) - 1", Err((3, "illegal start of type"))),
            ("(int.x) a", Ok("(Cast (ClassType) (Name))")),
            (
                "(int.x[]) a",
                Ok("(Cast (ArrayType (ClassType) (Dimension)) (Name))"),
            ),
            ("(A & int.x) a", Ok("(Cast (ClassType) (ClassType) (Name))")),
            ("(int.x.y) a", Ok("(Cast (ClassType (ClassType)) (Name))")),
            (
                "(int.x<T>) a",
                Ok("(Cast (ClassType (TypeArguments (ClassType))) (Name))"),
            ),
            (
                "(int.x<T>.y) a",
                Ok("(Cast (ClassType (ClassType (TypeArguments (ClassType)))) (Name))"),
            ),
            (
                "(int.x<T>[]) a",
                Ok("(Cast (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension)) (Name))"),
            ),
            (
                "(int.x[][]) a",
                Ok("(Cast (ArrayType (ClassType) (Dimension) (Dimension)) (Name))"),
            ),
            (
                "(int.x.y[]) a",
                Ok("(Cast (ArrayType (ClassType (ClassType)) (Dimension)) (Name))"),
            ),
            (
                "(A & int.x.y) a",
                Ok("(Cast (ClassType) (ClassType (ClassType)) (Name))"),
            ),
            (
                "(A & int.x<T>) a",
                Ok("(Cast (ClassType) (ClassType (TypeArguments (ClassType))) (Name))"),
            ),
            (
                "(int[].x) a",
                Ok("(Cast (ClassType (ArrayType (PrimitiveType) (Dimension))) (Name))"),
            ),
            (
                "(int[].x[]) a",
                Ok(
                    "(Cast (ArrayType (ClassType (ArrayType (PrimitiveType) (Dimension))) (Dimension)) (Name))",
                ),
            ),
            (
                "(A[].x) a",
                Ok("(Cast (ClassType (ArrayType (ClassType) (Dimension))) (Name))"),
            ),
            ("(void.x) a", Err((5, "')' expected"))),
            ("(void[].x) a", Err((5, "')' expected"))),
            ("(int.x[].y) a", Err((8, "')' expected"))),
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
    fn when_case_constant_with_a_lambda_in_an_index_after_parentheses_then_returns_javac_s_error() {
        let (scanned, _) = Scanned::new("(a)[(b) -> c] -> 1").expect("the source lexes");
        let mut parser = Parser::from(&scanned);

        let result = parser
            .read(Assignment(NO_LAMBDA_UNARY, NO_LAMBDA_UNARY))
            .map(|read| {
                let tree = Tree::from(read);
                Element::Node(parser.weave(tree))
            })
            .map_err(|error| (error.offset, error.message));

        assert_eq!(result.err(), Some((7, "']' expected".to_owned())));
    }

    #[test]
    fn when_case_constant_with_a_parenthesized_name_before_an_arrow_then_returns_the_parentheses() {
        let (scanned, _) = Scanned::new("(b) -> 1").expect("the source lexes");
        let mut parser = Parser::from(&scanned);

        let result = parser
            .read(Assignment(NO_LAMBDA_UNARY, NO_LAMBDA_UNARY))
            .map(|read| {
                let tree = Tree::from(read);
                Element::Node(parser.weave(tree))
            })
            .map(|element| match element {
                Element::Node(node) => node.to_string(),
                Element::Token(_) => String::new(),
            })
            .map_err(|error| (error.offset, error.message))
            .map(|tree| (tree, parser.kind(0)));

        assert_eq!(
            result,
            Ok((
                "(Parenthesized (Name))".to_owned(),
                TokenKind::Punct(Punct::Arrow)
            ))
        );
    }
}
