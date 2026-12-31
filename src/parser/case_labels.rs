use super::Parser;
use super::deprecation::Deprecation;
use super::grammar::{
    Any, COMMA, Failure, Grammar, Here, Input, Lexeme, Map, Message, Opt, Proposition, Ran, Reason,
    Rule, Seq,
};
use super::literals::Constant;
use super::modifiers::{PatternModifiers, PatternModifiersGrammar, annotation_end};
use super::operators::{Assigned, Conditioned, NO_LAMBDA, Operand, Operation};
use super::patterns::{Modified, Pattern, PatternPosition, patterned};
use super::selectors::Head;
use super::spelling::Spelling;
use crate::lexer::token::{Keyword, Punct, Token, TokenKind};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Analyzed {
    Pattern,
    Expression,
}

#[derive(Clone)]
pub(crate) enum CaseLabel {
    Default(Lexeme),
    Null(Assigned),
    Pattern(Box<Pattern>),
    Constant(Assigned),
}

#[derive(Clone)]
pub(crate) struct CaseLabels {
    pub(crate) first: CaseLabel,
    pub(crate) rest: Vec<(Lexeme, CaseLabel)>,
}

#[derive(Clone, Copy)]
enum Allowing {
    Default,
    NoDefault,
}

impl From<&CaseLabel> for Allowing {
    fn from(previous: &CaseLabel) -> Self {
        match previous {
            CaseLabel::Null(_) => Allowing::Default,
            CaseLabel::Default(_) | CaseLabel::Pattern(_) | CaseLabel::Constant(_) => {
                Allowing::NoDefault
            }
        }
    }
}

#[derive(Clone, Copy)]
struct CaseLabelGrammar(Allowing);

impl Grammar for CaseLabelGrammar {
    type Output = CaseLabel;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, CaseLabel> {
        let refused = Failure {
            reason: Reason::Failed(Proposition {
                message: Message::DefaultLabelNotAllowed,
                rule: Rule::Current,
                at: input.pos,
                severed: input.severed,
            }),
            committed: true,
        };
        match (input.current().map(|lexeme| lexeme.token.kind), self.0) {
            (Some(TokenKind::Keyword(Keyword::Default)), Allowing::Default) => {
                Map(Any, CaseLabel::Default).run(input)
            }
            (Some(TokenKind::Keyword(Keyword::Default)), Allowing::NoDefault) => Err(refused),
            (_, _) => {
                let (modified, after): (Modified, _) =
                    Seq(Here, PatternModifiersGrammar).run(input)?;
                let parser = Parser {
                    scan: after.scan,
                    pos: after.pos,
                    raw: 0,
                    severed: after.severed,
                };
                match (&modified.1.0, Deprecation::from(&input)) {
                    (PatternModifiers::None, Deprecation::Undeprecated)
                        if analyze(&parser, 0, 0, 0, Analyzed::Expression)
                            == Analyzed::Expression =>
                    {
                        let (constant, rest) = NO_LAMBDA.run(after)?;
                        match &constant {
                            Assigned {
                                target:
                                    Conditioned {
                                        condition:
                                            Operation::Operand(Operand::Headed(head, selectors)),
                                        branches: None,
                                    },
                                value: None,
                            } if selectors.is_empty()
                                && matches!(
                                    **head,
                                    Head::Literal(Constant {
                                        lexeme: Lexeme {
                                            token: Token {
                                                kind: TokenKind::Null,
                                                ..
                                            },
                                            ..
                                        },
                                        ..
                                    })
                                ) =>
                            {
                                Ok((CaseLabel::Null(constant), rest))
                            }
                            _ => Ok((CaseLabel::Constant(constant), rest)),
                        }
                    }
                    _ => {
                        let (pattern, rest) = patterned(modified, PatternPosition::Top, after)?;
                        Ok((CaseLabel::Pattern(Box::new(pattern)), rest))
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct CaseLabelsGrammar;

impl Grammar for CaseLabelsGrammar {
    type Output = Box<CaseLabels>;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Box<CaseLabels>> {
        let (first, after) = CaseLabelGrammar(Allowing::NoDefault).run(input)?;
        let (rest, after) = following(Vec::new(), Allowing::from(&first), after)?;
        Ok((Box::new(CaseLabels { first, rest }), after))
    }
}

fn following<'a>(
    mut read: Vec<(Lexeme, CaseLabel)>,
    allowing: Allowing,
    input: Input<'a>,
) -> Ran<'a, Vec<(Lexeme, CaseLabel)>> {
    match Opt(COMMA).run(input)? {
        (Some(comma), after) => {
            let (label, rest) = CaseLabelGrammar(allowing).run(after)?;
            let next = Allowing::from(&label);
            read.push((comma, label));
            following(read, next, rest)
        }
        (None, rest) => Ok((read, rest)),
    }
}

pub(super) fn analyze(
    parser: &Parser,
    at: usize,
    types: i32,
    parens: i32,
    pending: Analyzed,
) -> Analyzed {
    let lax = |n: usize| {
        matches!(
            parser.kind(n),
            TokenKind::Identifier
                | TokenKind::Keyword(Keyword::Underscore | Keyword::Assert | Keyword::Enum)
        )
    };
    match parser.kind(at) {
        TokenKind::Keyword(
            Keyword::Byte
            | Keyword::Short
            | Keyword::Int
            | Keyword::Long
            | Keyword::Float
            | Keyword::Double
            | Keyword::Boolean
            | Keyword::Char
            | Keyword::Void
            | Keyword::Assert
            | Keyword::Enum,
        )
        | TokenKind::Identifier => match (types, parens, lax(at + 1), parser.kind(at + 1)) {
            (0, 0, true, _) => Analyzed::Pattern,
            (0, _, true, _) => analyze(parser, at + 1, types, parens, Analyzed::Pattern),
            (0, 0, false, TokenKind::Punct(Punct::Arrow | Punct::Comma)) => Analyzed::Expression,
            _ => analyze(parser, at + 1, types, parens, pending),
        },
        TokenKind::Keyword(Keyword::Underscore) => {
            match (types, parens, parser.kind(at + 1), lax(at + 1)) {
                (0, _, TokenKind::Punct(Punct::RParen | Punct::Comma), _) | (0, 0, _, true) => {
                    Analyzed::Pattern
                }
                (0, _, _, true) => analyze(parser, at + 1, types, parens, Analyzed::Pattern),
                _ => analyze(parser, at + 1, types, parens, pending),
            }
        }
        TokenKind::Punct(Punct::Dot | Punct::Question | Punct::Comma)
        | TokenKind::Keyword(Keyword::Extends | Keyword::Super) => {
            analyze(parser, at + 1, types, parens, pending)
        }
        TokenKind::Punct(Punct::Lt) => analyze(parser, at + 1, types + 1, parens, pending),
        TokenKind::Punct(closing @ (Punct::Gt | Punct::GtGt | Punct::GtGtGt)) => {
            let closed = match closing {
                Punct::GtGtGt => 3,
                Punct::GtGt => 2,
                _ => 1,
            };
            match types - closed {
                0 => match (lax(at + 1), parser.kind(at + 1)) {
                    (false, TokenKind::Punct(Punct::Dot)) => {
                        analyze(parser, at + 1, 0, parens, pending)
                    }
                    (true, _) | (false, TokenKind::Punct(Punct::LParen)) => Analyzed::Pattern,
                    (false, _) => Analyzed::Expression,
                },
                ..0 => Analyzed::Expression,
                depth => analyze(parser, at + 1, depth, parens, pending),
            }
        }
        TokenKind::Punct(Punct::At) => analyze(
            parser,
            annotation_end(parser, at + 1) + 1,
            types,
            parens,
            pending,
        ),
        TokenKind::Punct(Punct::LBracket) => match parser.kind(at + 1) {
            TokenKind::Punct(Punct::RBracket) => match lax(at + 2) {
                true => Analyzed::Pattern,
                false => analyze(parser, at + 2, types, parens, pending),
            },
            _ => pending,
        },
        TokenKind::Punct(Punct::LParen) => match (parser.kind(at + 1), parens) {
            (TokenKind::Punct(Punct::RParen), 0) => Analyzed::Pattern,
            (TokenKind::Punct(Punct::RParen), _) => match parser.kind(at + 2) {
                TokenKind::Punct(Punct::Arrow) => Analyzed::Expression,
                _ => Analyzed::Pattern,
            },
            (_, _) => analyze(parser, at + 1, types, parens + 1, pending),
        },
        TokenKind::Punct(Punct::RParen) => match (parens - 1, types, parser.token(at + 1)) {
            (0, 0, Some(word)) if Spelling(word, parser.scan.scanned) == "when" => {
                Analyzed::Pattern
            }
            (depth, _, _) => analyze(parser, at + 1, types, depth, pending),
        },
        TokenKind::Punct(Punct::Arrow) => match parens {
            1.. => Analyzed::Expression,
            _ => pending,
        },
        TokenKind::Keyword(Keyword::Final) => match parens {
            1.. => Analyzed::Pattern,
            _ => pending,
        },
        _ => pending,
    }
}

#[cfg(test)]
mod tests {
    use crate::parser::blocks::BlockGrammar;
    use crate::parser::projection::{Construct, project};
    use crate::parser::{Diagnostic, ParseError};
    use crate::parser::{Parser, Scanned};

    type Case<'c> = (&'c str, Result<&'c str, (usize, &'c str)>);

    #[test]
    fn when_block_with_each_case_label_or_pattern_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 49] = [
            (
                "{ switch (o) { case 1, 2 -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (Literal) (Literal)) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case String s -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (TypePattern (Modifiers) (ClassType))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case final @A String s -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (TypePattern (Modifiers (Annotation (QualifiedName))) (ClassType))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case R(int x, var y, _) -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (PrimitiveType)) (TypePattern (Modifiers) (ClassType)) (MatchAllPattern))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case R(S(var a), _) when a -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (RecordPattern (Modifiers) (ClassType) (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (ClassType))) (MatchAllPattern)) (Guard (Name))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case R() -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (RecordPattern (Modifiers) (ClassType))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case _ -> {} } }",
                Err((20, "underscore not allowed here")),
            ),
            (
                "{ switch (o) { case null, default -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (Literal)) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case 1, A, a[0], B b, -1 -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (Literal) (Name) (ArrayAccess (Name) (Literal)) (TypePattern (Modifiers) (ClassType)) (Unary (Literal))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case 1, null, default -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (Literal) (Literal)) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case null, default, default -> {} } }",
                Err((35, "default label not allowed here")),
            ),
            (
                "{ switch (o) { case null, 1, default -> {} } }",
                Err((29, "default label not allowed here")),
            ),
            (
                "{ switch (o) { case null, A a, default -> {} } }",
                Err((31, "default label not allowed here")),
            ),
            (
                "{ switch (o) { case null, default when b -> {} } }",
                Err((34, "guards are only allowed for case with a pattern")),
            ),
            (
                "{ switch (o) { case null when b -> {} } }",
                Err((25, "guards are only allowed for case with a pattern")),
            ),
            (
                "{ switch (o) { case 1, default -> {} } }",
                Err((23, "default label not allowed here")),
            ),
            (
                "{ switch (o) { case var x -> {} } }",
                Err((20, "'var' is not allowed here")),
            ),
            (
                "{ switch (o) { case var[] x -> {} } }",
                Err((23, "'var' is not allowed here")),
            ),
            (
                "{ switch (o) { case var[].x y -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (TypePattern (Modifiers) (ClassType (ArrayType (ClassType) (Dimension))))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case var[].x(int y) -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (RecordPattern (Modifiers) (ClassType (ArrayType (ClassType) (Dimension))) (TypePattern (Modifiers) (PrimitiveType)))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case @A R(int x) -> {} } }",
                Err((20, "annotations not allowed on record patterns")),
            ),
            (
                "{ switch (o) { case final R(int x) -> {} } }",
                Err((20, "modifier final not allowed here")),
            ),
            (
                "{ switch (o) { case R(B.@A C x) -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (ClassType (Annotation (QualifiedName)))))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case B.@A C(int x) -> {} } }",
                Err((22, "annotations not allowed on record patterns")),
            ),
            (
                "{ switch (o) { case R(final _) -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (RecordPattern (Modifiers) (ClassType) (MatchAllPattern))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case R(@A _) -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (RecordPattern (Modifiers) (ClassType) (MatchAllPattern))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case R(final @A _) -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (RecordPattern (Modifiers) (ClassType) (MatchAllPattern))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case final _ -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (MatchAllPattern)) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case @A _ -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (MatchAllPattern)) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case String -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (Name)) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case yield y -> {} } }",
                Err((20, "'yield' is not allowed here")),
            ),
            (
                "{ if (o instanceof R(var x, S(int y))) {} }",
                Ok(
                    "(Block (IfStmt (Parenthesized (InstanceOf (Name) (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (ClassType)) (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (PrimitiveType)))))) (Block)))",
                ),
            ),
            (
                "{ if (o instanceof R(@A B b)) {} }",
                Ok(
                    "(Block (IfStmt (Parenthesized (InstanceOf (Name) (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers (Annotation (QualifiedName))) (ClassType))))) (Block)))",
                ),
            ),
            (
                "{ switch (o) { case int.x y -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (TypePattern (Modifiers) (ClassType))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case int.x(var y) -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (ClassType)))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case R(int.x y) -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (ClassType)))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case int.x[] y -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (TypePattern (Modifiers) (ArrayType (ClassType) (Dimension)))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case int.x.y y -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (TypePattern (Modifiers) (ClassType (ClassType)))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case int.x<T> y -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (TypePattern (Modifiers) (ClassType (TypeArguments (ClassType))))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case int.x<T>(var y) -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (RecordPattern (Modifiers) (ClassType (TypeArguments (ClassType))) (TypePattern (Modifiers) (ClassType)))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case int.x.y(var y) -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (RecordPattern (Modifiers) (ClassType (ClassType)) (TypePattern (Modifiers) (ClassType)))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case R(int.x[] y) -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (ArrayType (ClassType) (Dimension))))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case R(int.x.y y) -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (ClassType (ClassType))))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case R(int.x<T> y) -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (ClassType (TypeArguments (ClassType)))))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case R(int.x(var z)) -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (RecordPattern (Modifiers) (ClassType) (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (ClassType))))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case int[].x y -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (TypePattern (Modifiers) (ClassType (ArrayType (PrimitiveType) (Dimension))))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case A[].x y -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (TypePattern (Modifiers) (ClassType (ArrayType (ClassType) (Dimension))))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case R(int[].x y) -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (ClassType (ArrayType (PrimitiveType) (Dimension)))))) (Block)))))",
                ),
            ),
            (
                "{ switch (o) { case int.x[].y y -> {} } }",
                Err((27, "<identifier> expected")),
            ),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect(source);
            let mut parser = Parser::from(&scanned);

            let result = parser
                .read(BlockGrammar)
                .map(|block| parser.weave(project(Construct::Block(block))).to_string());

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
    fn when_parse_with_a_deprecated_comment_at_a_case_label_then_returns_a_pattern_or_javac_s_error()
     {
        let cases: Vec<Case> = vec![
            (
                "class A { void f() { switch (a) { case /** @deprecated */ 1: } } }",
                Err((58, "illegal start of type")),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ 1 -> g(); } } }",
                Err((58, "illegal start of type")),
            ),
            (
                "class A { int x = switch (a) { case /** @deprecated */ 1 -> 2; default -> 3; }; }",
                Err((55, "illegal start of type")),
            ),
            (
                "class A { void f() { switch (a) { case 1, /** @deprecated */ 2: } } }",
                Err((61, "illegal start of type")),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ B: } } }",
                Err((59, "<identifier> expected")),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ B.C: } } }",
                Err((61, "<identifier> expected")),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ B.c + 1: } } }",
                Err((61, "<identifier> expected")),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ f(1): } } }",
                Err((60, "illegal start of type")),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ null: } } }",
                Err((58, "illegal start of type")),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ \"a\": } } }",
                Err((58, "illegal start of type")),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ -1: } } }",
                Err((58, "illegal start of type")),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ (1): } } }",
                Err((58, "illegal start of type")),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ /** d */ 1: } } }",
                Err((67, "illegal start of type")),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ /* c */ 1: } } }",
                Err((66, "illegal start of type")),
            ),
            (
                "class A { void f() { switch (a) { case /** d */ /** @deprecated */ 1: } } }",
                Err((67, "illegal start of type")),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ B b: } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchGroup (SwitchLabel (TypePattern (Modifiers) (ClassType)))))))))))",
                ),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ R(int b): } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchGroup (SwitchLabel (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (PrimitiveType))))))))))))",
                ),
            ),
            (
                "class A { void f() { switch (a) { case /* @deprecated */ 1: } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchGroup (SwitchLabel (Literal))))))))))",
                ),
            ),
            (
                "class A { void f() { switch (a) { case /** a @deprecated */ 1: } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchGroup (SwitchLabel (Literal))))))))))",
                ),
            ),
            (
                "class A { void f() { switch (a) { case /** d */ 1: } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchGroup (SwitchLabel (Literal))))))))))",
                ),
            ),
            (
                "class A { void f() { switch (a) { case B, /** @deprecated */ default: } } }",
                Err((61, "default label not allowed here")),
            ),
            (
                "class A { void f() { switch (a) { /** @deprecated */ case 1: } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchGroup (SwitchLabel (Literal))))))))))",
                ),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ _: } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchGroup (SwitchLabel (MatchAllPattern))))))))))",
                ),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ R(1): } } }",
                Err((60, "illegal start of type")),
            ),
            (
                "class A { void f() { switch (a) { case R(/** @deprecated */ int a): } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchGroup (SwitchLabel (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (PrimitiveType))))))))))))",
                ),
            ),
            (
                "class A { void f() { switch (a) { case null, /** @deprecated */ 1: } } }",
                Err((64, "illegal start of type")),
            ),
            (
                "class A { void f() { switch (a) { case null, /** @deprecated */ default: } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchGroup (SwitchLabel (Literal))))))))))",
                ),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ default: } } }",
                Err((58, "default label not allowed here")),
            ),
            (
                "class A { void f() { switch (a) { case final /** @deprecated */ 1: } } }",
                Err((64, "illegal start of type")),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ B b when b: } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchGroup (SwitchLabel (TypePattern (Modifiers) (ClassType)) (Guard (Name)))))))))))",
                ),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ x when b: } } }",
                Err((64, ": or -> expected")),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ _ -> g(); } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (MatchAllPattern)) (ExpressionStmt (MethodCall (Name) (Arguments)))))))))))",
                ),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ x -> 1: } } }",
                Err((59, "<identifier> expected")),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ 1",
                Err((58, "illegal start of type")),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ ",
                Err((58, "reached end of file while parsing")),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ 1 #",
                Err((58, "illegal start of type")),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ a.b.c #",
                Err((64, "illegal character: '#'")),
            ),
            (
                "class A { void f() { switch (a) { case /** @deprecated */ a.b(1, #",
                Err((62, "illegal start of type")),
            ),
        ];
        for (source, expected) in cases {
            let result = crate::parser::parse(source)
                .map(|unit| crate::parser::syntax::Node::from(&unit).to_string());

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
}
