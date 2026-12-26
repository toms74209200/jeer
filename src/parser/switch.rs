use super::Parser;
use super::blocks::{
    Block, BlockGrammar, BlockStatement, BlockStatementGrammar, Embedded, EmbeddedStatement,
    Executable, StatementExpression, Unclosed,
};
use super::case_labels::{CaseLabel, CaseLabels, CaseLabelsGrammar};
use super::control::{Condition, ParExpression, Simple, ThrowStatement, Thrown};
use super::grammar::{
    Accept, Any, Cut, Failure, Grammar, Input, Is, Lexeme, Many, Map, Message, Miss, Opt, Peek,
    Proposition, Ran, Reason, Rule, SEMICOLON, Seq, Word,
};
use super::operators::{Assigned, Assignment, Expression, NO_LAMBDA_UNARY};
use crate::lexer::token::{Keyword, Punct, TokenKind};

pub(crate) enum Yielding {
    Statement,
    Expression,
}

pub(super) fn yielding(input: Input) -> Yielding {
    let parser = Parser {
        scan: input.scan,
        pos: input.pos,
        raw: 0,
        severed: input.severed,
    };
    match parser.kind(1) {
        TokenKind::Punct(
            Punct::Plus | Punct::Minus | Punct::Bang | Punct::Tilde | Punct::Semicolon,
        )
        | TokenKind::StringLiteral
        | TokenKind::TextBlock
        | TokenKind::CharLiteral
        | TokenKind::IntegerLiteral
        | TokenKind::FloatingLiteral
        | TokenKind::Null
        | TokenKind::Identifier
        | TokenKind::True
        | TokenKind::False
        | TokenKind::Keyword(
            Keyword::Underscore
            | Keyword::New
            | Keyword::Switch
            | Keyword::This
            | Keyword::Super
            | Keyword::Byte
            | Keyword::Char
            | Keyword::Short
            | Keyword::Int
            | Keyword::Long
            | Keyword::Float
            | Keyword::Double
            | Keyword::Void
            | Keyword::Boolean,
        ) => Yielding::Statement,
        TokenKind::Punct(Punct::PlusPlus | Punct::MinusMinus) => match parser.kind(2) {
            TokenKind::Punct(Punct::Semicolon) => Yielding::Expression,
            _ => Yielding::Statement,
        },
        TokenKind::Punct(Punct::LParen) => parenthesized(&parser, 2, 1, (false, false)),
        _ => Yielding::Expression,
    }
}

fn parenthesized(
    parser: &Parser,
    lookahead: usize,
    balance: usize,
    (comma, arguments): (bool, bool),
) -> Yielding {
    match (parser.kind(lookahead), balance) {
        (TokenKind::Eof, _) | (_, 0) => match (comma, lookahead, parser.kind(lookahead)) {
            (false, lookahead, _) if lookahead != 3 => Yielding::Statement,
            (_, _, TokenKind::Punct(Punct::Arrow)) => Yielding::Statement,
            (_, _, _) => Yielding::Expression,
        },
        (TokenKind::Punct(Punct::LParen), _) => {
            parenthesized(parser, lookahead + 1, balance + 1, (comma, arguments))
        }
        (TokenKind::Punct(Punct::RParen), _) => {
            parenthesized(parser, lookahead + 1, balance - 1, (comma, arguments))
        }
        (TokenKind::Punct(Punct::Comma), 1) => parenthesized(
            parser,
            lookahead + 1,
            balance,
            (comma || !arguments, arguments),
        ),
        (TokenKind::Punct(Punct::Lt), _) => {
            parenthesized(parser, lookahead + 1, balance, (comma, true))
        }
        (TokenKind::Punct(Punct::Gt), _) => {
            parenthesized(parser, lookahead + 1, balance, (comma, false))
        }
        (_, _) => parenthesized(parser, lookahead + 1, balance, (comma, arguments)),
    }
}

#[derive(Clone)]
pub(crate) struct Yield {
    pub(crate) keyword: Lexeme,
    pub(crate) value: Box<Assigned>,
    pub(crate) semicolon: Lexeme,
}

#[derive(Clone, Copy)]
pub(super) struct YieldStatement;

impl Grammar for YieldStatement {
    type Output = Yield;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Yield> {
        Map(
            Seq(Any, Seq(Expression, SEMICOLON)),
            |(keyword, (value, semicolon))| Yield {
                keyword,
                value: Box::new(value),
                semicolon,
            },
        )
        .run(input)
    }
}

#[derive(Clone)]
pub(crate) struct Guard {
    pub(crate) keyword: Lexeme,
    pub(crate) condition: Box<Assigned>,
}

#[derive(Clone)]
pub(crate) enum Label {
    Default(Lexeme),
    Case {
        keyword: Lexeme,
        labels: Box<CaseLabels>,
        guard: Option<Guard>,
    },
}

#[derive(Clone, Copy)]
struct GuardGrammar;

impl Grammar for GuardGrammar {
    type Output = Guard;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Guard, Miss> {
        Map(
            Seq(
                Peek(Word("when")),
                Seq(Any, Assignment(NO_LAMBDA_UNARY, NO_LAMBDA_UNARY)),
            ),
            |((), (keyword, condition))| Guard {
                keyword,
                condition: Box::new(condition),
            },
        )
        .run(input)
    }
}

#[derive(Clone, Copy)]
struct SwitchLabel;

impl Grammar for SwitchLabel {
    type Output = Label;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Label> {
        let refused = |guard: &Guard, after: Input<'a>| Failure {
            reason: Reason::Failed(Proposition {
                message: Message::GuardNotAllowed,
                rule: Rule::Earlier(guard.keyword.at),
                at: after.pos,
                severed: after.severed,
            }),
            committed: true,
        };
        match input.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Keyword(Keyword::Default)) => {
                let ((keyword, guard), rest) = Seq(Any, Opt(GuardGrammar)).run(input)?;
                match guard {
                    Some(guard) => Err(refused(&guard, rest)),
                    None => Ok((Label::Default(keyword), rest)),
                }
            }
            _ => {
                let (keyword, after) = Any.run(input)?;
                let (labels, after) = CaseLabelsGrammar.run(after)?;
                let (guard, rest) = Opt(GuardGrammar).run(after)?;
                let last = labels.rest.last().map_or(&labels.first, |(_, label)| label);
                match (last, guard) {
                    (
                        CaseLabel::Default(_) | CaseLabel::Null(_) | CaseLabel::Constant(_),
                        Some(guard),
                    ) => Err(refused(&guard, rest)),
                    (_, guard) => Ok((
                        Label::Case {
                            keyword,
                            labels,
                            guard,
                        },
                        rest,
                    )),
                }
            }
        }
    }
}

#[derive(Clone)]
pub(crate) enum RuleBody {
    Block(Block),
    Throw(Thrown),
    Expression {
        expression: StatementExpression,
        semicolon: Lexeme,
    },
    Value {
        value: Box<Assigned>,
        semicolon: Lexeme,
    },
}

#[derive(Clone)]
pub(crate) enum Entry {
    Rule {
        label: Label,
        arrow: Lexeme,
        body: RuleBody,
    },
    Group {
        label: Label,
        colon: Lexeme,
        statements: Vec<BlockStatement>,
    },
}

#[derive(Clone, Copy)]
pub(crate) enum Switching {
    Statement,
    Expression,
}

#[derive(Clone, Copy)]
struct RuleGrammar(Switching);

impl Grammar for RuleGrammar {
    type Output = RuleBody;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, RuleBody> {
        let unexpected = Failure {
            reason: Reason::Failed(Proposition {
                message: Message::UnexpectedCaseStatement,
                rule: Rule::Current,
                at: input.pos,
                severed: input.severed,
            }),
            committed: true,
        };
        match (self.0, input.current().map(|lexeme| lexeme.token.kind)) {
            (Switching::Expression, Some(TokenKind::Punct(Punct::LBrace))) => {
                Map(BlockGrammar, RuleBody::Block).run(input)
            }
            (Switching::Expression, Some(TokenKind::Keyword(Keyword::Throw))) => {
                Map(ThrowStatement, RuleBody::Throw).run(input)
            }
            (Switching::Expression, _) => Map(Seq(Expression, SEMICOLON), |(value, semicolon)| {
                RuleBody::Value {
                    value: Box::new(value),
                    semicolon,
                }
            })
            .run(input),
            (Switching::Statement, _) => match Embedded.run(input)? {
                (EmbeddedStatement::Simple(simple), rest) => match *simple {
                    Simple::Block(block) => Ok((RuleBody::Block(block), rest)),
                    Simple::Throw(thrown) => Ok((RuleBody::Throw(thrown), rest)),
                    _ => Err(unexpected),
                },
                (
                    EmbeddedStatement::Executable(Executable::Expression {
                        expression,
                        semicolon,
                    }),
                    rest,
                ) => Ok((
                    RuleBody::Expression {
                        expression,
                        semicolon,
                    },
                    rest,
                )),
                (EmbeddedStatement::Executable(Executable::Labeled(_)), _) => Err(unexpected),
            },
        }
    }
}

#[derive(Clone, Copy)]
struct SwitchEntry(Switching);

impl Grammar for SwitchEntry {
    type Output = Entry;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Entry, Miss> {
        match input.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Keyword(Keyword::Case | Keyword::Default)) => {
                let (label, after) = Cut(SwitchLabel).run(input)?;
                match after.current().map(|lexeme| lexeme.token.kind) {
                    Some(TokenKind::Punct(Punct::Arrow)) => {
                        let ((arrow, body), rest) =
                            Cut(Seq(Any, RuleGrammar(self.0))).run(after)?;
                        Ok((Entry::Rule { label, arrow, body }, rest))
                    }
                    _ => {
                        let ((colon, statements), rest) = Cut(Seq(
                            Is(Accept::ColonOrArrow),
                            Many(Map(
                                Seq(Unclosed, Cut(BlockStatementGrammar)),
                                |((), statement)| statement,
                            )),
                        ))
                        .run(after)?;
                        Ok((
                            Entry::Group {
                                label,
                                colon,
                                statements,
                            },
                            rest,
                        ))
                    }
                }
            }
            Some(TokenKind::Punct(Punct::RBrace)) | None => Err(Miss::Declined),
            Some(_) => Err(Miss::Failed(Failure {
                reason: Reason::Failed(Proposition {
                    message: Message::CaseDefaultOrBrace,
                    rule: Rule::Earlier(input.pos),
                    at: input.pos + 1,
                    severed: input.severed,
                }),
                committed: true,
            })),
        }
    }
}

#[derive(Clone)]
pub(crate) struct SwitchBlock {
    pub(crate) open: Lexeme,
    pub(crate) entries: Vec<Entry>,
    pub(crate) close: Lexeme,
}

#[derive(Clone)]
pub(crate) struct Switch {
    pub(crate) keyword: Lexeme,
    pub(crate) selector: Condition,
    pub(crate) block: SwitchBlock,
}

#[derive(Clone, Copy)]
pub(super) struct SwitchGrammar(pub(super) Switching);

impl Grammar for SwitchGrammar {
    type Output = Switch;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Switch> {
        Map(
            Seq(
                Any,
                Seq(
                    ParExpression,
                    Seq(
                        Is(Accept::LeftBrace),
                        Seq(Many(SwitchEntry(self.0)), Is(Accept::RightBrace)),
                    ),
                ),
            ),
            |(keyword, (selector, (open, (entries, close))))| Switch {
                keyword,
                selector,
                block: SwitchBlock {
                    open,
                    entries,
                    close,
                },
            },
        )
        .run(input)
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
    fn when_block_with_a_switch_or_a_yield_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 37] = [
            (
                "{ switch (x) { case 1: a(); b(); case 2: default: c(); } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchGroup (SwitchLabel (Literal)) (ExpressionStmt (MethodCall (Name) (Arguments))) (ExpressionStmt (MethodCall (Name) (Arguments)))) (SwitchGroup (SwitchLabel (Literal))) (SwitchGroup (SwitchLabel) (ExpressionStmt (MethodCall (Name) (Arguments)))))))",
                ),
            ),
            (
                "{ switch (x) { case 1 -> a(); case 2 -> {} default -> throw e; } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (Literal)) (ExpressionStmt (MethodCall (Name) (Arguments)))) (SwitchRule (SwitchLabel (Literal)) (Block)) (SwitchRule (SwitchLabel) (ThrowStmt (Name))))))",
                ),
            ),
            (
                "{ switch (o) { case String s when s.isEmpty() -> a(); } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (TypePattern (Modifiers) (ClassType)) (Guard (MethodCall (Name) (Arguments)))) (ExpressionStmt (MethodCall (Name) (Arguments)))))))",
                ),
            ),
            (
                "{ x = switch (y) { case 1 -> 2; case 2 -> { yield 3; } default -> throw e; }; }",
                Ok(
                    "(Block (ExpressionStmt (Assignment (Name) (SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel (Literal)) (ExpressionStmt (Literal))) (SwitchRule (SwitchLabel (Literal)) (Block (YieldStmt (Literal)))) (SwitchRule (SwitchLabel) (ThrowStmt (Name))))))))",
                ),
            ),
            (
                "{ x = switch (y) { case 1: yield 2; default: yield 3; }; }",
                Ok(
                    "(Block (ExpressionStmt (Assignment (Name) (SwitchExpr (Name) (SwitchBlock (SwitchGroup (SwitchLabel (Literal)) (YieldStmt (Literal))) (SwitchGroup (SwitchLabel) (YieldStmt (Literal))))))))",
                ),
            ),
            (
                "{ x = switch (y) { default -> 1; }.f(); }",
                Err((34, "';' expected")),
            ),
            (
                "{ for (switch (a) { default -> f(); }.g(); ; ) {} }",
                Err((7, "not a statement")),
            ),
            (
                "{ for (; ; switch (a) { default -> f(); }.g()) {} }",
                Err((11, "not a statement")),
            ),
            (
                "{ for (f(), switch (a) { default -> f(); }.g(); ; ) {} }",
                Err((12, "not a statement")),
            ),
            (
                "{ for (; ; switch (a) { default -> f(); }++) {} }",
                Err((11, "not a statement")),
            ),
            (
                "{ x = (A) switch (a) { default -> 1; }++; }",
                Err((38, "';' expected")),
            ),
            (
                "{ x = b ? switch (a) { default -> 1; }.g() : c; }",
                Err((38, ": expected")),
            ),
            (
                "{ f(switch (a) { default -> 1; }.g()); }",
                Err((32, "')' or ',' expected")),
            ),
            (
                "{ x = <T>switch (a) { default -> 1; }.g(); }",
                Err((37, "';' expected")),
            ),
            (
                "{ try (switch (a) { default -> 1; }.g()) {} }",
                Err((
                    7,
                    "the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable",
                )),
            ),
            (
                "{ x = switch (a) { default -> { yield switch (a) { default -> 1; }.g(); } }; }",
                Err((66, "';' expected")),
            ),
            ("{ yield ++x; }", Ok("(Block (YieldStmt (Unary (Name))))")),
            ("{ yield -1; }", Ok("(Block (YieldStmt (Unary (Literal))))")),
            (
                "{ yield (x); }",
                Ok("(Block (YieldStmt (Parenthesized (Name))))"),
            ),
            (
                "{ yield (int) x; }",
                Ok("(Block (YieldStmt (Cast (PrimitiveType) (Name))))"),
            ),
            (
                "{ yield (x) -> y; }",
                Ok("(Block (YieldStmt (Lambda (LambdaParameters) (Name))))"),
            ),
            (
                "{ yield (a, b) -> c; }",
                Ok("(Block (YieldStmt (Lambda (LambdaParameters) (Name))))"),
            ),
            (
                "{ yield ++; }",
                Ok("(Block (ExpressionStmt (Postfix (Name))))"),
            ),
            (
                "{ yield = 1; }",
                Ok("(Block (ExpressionStmt (Assignment (Name) (Literal))))"),
            ),
            (
                "{ yield(); }",
                Err((2, "invalid use of a restricted identifier 'yield' (...)")),
            ),
            (
                "{ yield (x, y); }",
                Err((2, "invalid use of a restricted identifier 'yield' (...)")),
            ),
            (
                "{ yield (a<b, c>) x; }",
                Ok(
                    "(Block (YieldStmt (Cast (ClassType (TypeArguments (ClassType) (ClassType))) (Name))))",
                ),
            ),
            ("{ yield; }", Err((7, "illegal start of expression"))),
            ("{ yield [0]; }", Err((8, "not a statement"))),
            (
                "{ switch (x) { case 1 x(); } }",
                Err((21, ": or -> expected")),
            ),
            (
                "{ switch (x) { x(); } }",
                Err((15, "case, default, or '}' expected")),
            ),
            (
                "{ switch (x) { x",
                Err((15, "reached end of file while parsing")),
            ),
            (
                "{ switch (x) { default when b -> {} } }",
                Err((23, "guards are only allowed for case with a pattern")),
            ),
            (
                "{ switch (x) { case 1 when b -> {} } }",
                Err((22, "guards are only allowed for case with a pattern")),
            ),
            (
                "{ switch (x) { case 1 -> ; } }",
                Err((
                    25,
                    "unexpected statement in case, expected is an expression, a block or a throw statement",
                )),
            ),
            (
                "{ switch (x) { case 1 -> int y = 1; } }",
                Err((29, "variable declaration not allowed here")),
            ),
            (
                "{ x = switch (y) { case 1 -> if (z) {} }; }",
                Err((29, "illegal start of expression")),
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
}
