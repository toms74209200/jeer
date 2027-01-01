use std::marker::PhantomData;

use super::blocks::{
    Block, BlockGrammar, Embedded, EmbeddedStatement, ForInit, ForInitGrammar, ForStart, ForUpdate,
    ForUpdateGrammar, LAX_IDENTIFIER, LocalVariable, Resource, ResourceGrammar,
};
use super::declarations::{DimensionsOrQualifier, Identified, NameOrReceiver};
use super::grammar::{
    Accept, Ahead, Alt, Any, Cut, Fail, Failure, Grammar, Input, Is, Lexeme, Many, Map, Message,
    Name, Not, OneOf, Opt, Peek, Proposition, Ran, Reason, Rule, SEMICOLON, Seq, Underscore,
};
use super::modifiers::{Modifiers, OptFinalGrammar};
use super::operators::{Assigned, Expression};
use super::switch::{Switch, SwitchGrammar, Switching, Yield, YieldStatement};
use super::types::{DIMENSIONS, TypeOrVoid, UNRESTRICTED_TYPE_OR_VOID, Unrestricted};
use crate::lexer::token::{Keyword, Punct, TokenKind};

type Else = (Lexeme, EmbeddedStatement);

type IfRead = (Lexeme, (Condition, (EmbeddedStatement, Option<((), Else)>)));

#[derive(Clone)]
pub(crate) struct Condition {
    pub(crate) open: Lexeme,
    pub(crate) expression: Box<Assigned>,
    pub(crate) close: Lexeme,
}

#[derive(Clone)]
pub(crate) struct If {
    pub(crate) keyword: Lexeme,
    pub(crate) condition: Condition,
    pub(crate) then: EmbeddedStatement,
    pub(crate) otherwise: Option<Else>,
}

#[derive(Clone)]
pub(crate) struct Do {
    pub(crate) keyword: Lexeme,
    pub(crate) body: EmbeddedStatement,
    pub(crate) until: Lexeme,
    pub(crate) condition: Condition,
    pub(crate) semicolon: Lexeme,
}

#[derive(Clone)]
pub(crate) struct For {
    pub(crate) keyword: Lexeme,
    pub(crate) open: Lexeme,
    pub(crate) init: ForInit,
    pub(crate) first: Lexeme,
    pub(crate) condition: Option<Box<Assigned>>,
    pub(crate) second: Lexeme,
    pub(crate) update: ForUpdate,
    pub(crate) close: Lexeme,
    pub(crate) body: EmbeddedStatement,
}

#[derive(Clone)]
pub(crate) struct ForEach {
    pub(crate) keyword: Lexeme,
    pub(crate) open: Lexeme,
    pub(crate) variable: LocalVariable,
    pub(crate) colon: Lexeme,
    pub(crate) expression: Box<Assigned>,
    pub(crate) close: Lexeme,
    pub(crate) body: EmbeddedStatement,
}

#[derive(Clone)]
pub(crate) struct Resources {
    pub(crate) open: Lexeme,
    pub(crate) first: Resource,
    pub(crate) rest: Vec<(Lexeme, Resource)>,
    pub(crate) trailing: Option<Lexeme>,
    pub(crate) close: Lexeme,
}

#[derive(Clone)]
pub(crate) struct Catch {
    pub(crate) keyword: Lexeme,
    pub(crate) open: Lexeme,
    pub(crate) modifiers: Modifiers,
    pub(crate) first: Unrestricted<TypeOrVoid>,
    pub(crate) rest: Vec<(Lexeme, Unrestricted<TypeOrVoid>)>,
    pub(crate) name: Lexeme,
    pub(crate) dimensions: DimensionsOrQualifier,
    pub(crate) close: Lexeme,
    pub(crate) body: Block,
}

pub(super) type Finally = (Lexeme, Block);

#[derive(Clone)]
pub(crate) enum Handled {
    Resources {
        resources: Resources,
        catches: Vec<Catch>,
        finally: Option<Finally>,
    },
    Caught {
        first: Box<Catch>,
        rest: Vec<Catch>,
        finally: Option<Finally>,
    },
    Finally(Finally),
}

#[derive(Clone)]
pub(crate) struct Try {
    pub(crate) keyword: Lexeme,
    pub(crate) body: Block,
    pub(crate) handled: Handled,
}

#[derive(Clone)]
pub(crate) enum Simple {
    Block(Block),
    If(Box<If>),
    While {
        keyword: Lexeme,
        condition: Condition,
        body: EmbeddedStatement,
    },
    Do(Box<Do>),
    For(Box<For>),
    ForEach(Box<ForEach>),
    Try(Box<Try>),
    Synchronized {
        keyword: Lexeme,
        lock: Condition,
        body: Block,
    },
    Return {
        keyword: Lexeme,
        value: Option<Box<Assigned>>,
        semicolon: Lexeme,
    },
    Throw(Thrown),
    Switch(Box<Switch>),
    Yield(Yield),
    Break {
        keyword: Lexeme,
        label: Option<Lexeme>,
        semicolon: Lexeme,
    },
    Continue {
        keyword: Lexeme,
        label: Option<Lexeme>,
        semicolon: Lexeme,
    },
    Empty(Lexeme),
    Assert {
        keyword: Lexeme,
        condition: Box<Assigned>,
        message: Option<(Lexeme, Box<Assigned>)>,
        semicolon: Lexeme,
    },
}

#[derive(Clone)]
pub(crate) struct Thrown {
    pub(crate) keyword: Lexeme,
    pub(crate) value: Box<Assigned>,
    pub(crate) semicolon: Lexeme,
}

#[derive(Clone, Copy)]
pub(super) struct ThrowStatement;

impl Grammar for ThrowStatement {
    type Output = Thrown;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Thrown> {
        Map(
            Seq(Any, Seq(Expression, SEMICOLON)),
            |(keyword, (value, semicolon))| Thrown {
                keyword,
                value: Box::new(value),
                semicolon,
            },
        )
        .run(input)
    }
}

const ELSE: OneOf = OneOf(&[TokenKind::Keyword(Keyword::Else)]);

const CATCH: OneOf = OneOf(&[TokenKind::Keyword(Keyword::Catch)]);

const FINALLY: OneOf = OneOf(&[TokenKind::Keyword(Keyword::Finally)]);

const BAR: OneOf = OneOf(&[TokenKind::Punct(Punct::Pipe)]);

const LEFT_PAREN: Is = Is(Accept::LeftParen);

const RIGHT_PAREN: Is = Is(Accept::RightParen);

const COLON: Is = Is(Accept::Colon);

const WHILE: Is = Is(Accept::While);

#[derive(Clone, Copy)]
pub(super) struct ParExpression;

impl Grammar for ParExpression {
    type Output = Condition;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Condition> {
        Map(
            Seq(LEFT_PAREN, Seq(Expression, RIGHT_PAREN)),
            |(open, (expression, close))| Condition {
                open,
                expression: Box::new(expression),
                close,
            },
        )
        .run(input)
    }
}

#[derive(Clone, Copy)]
struct CatchName;

impl Grammar for CatchName {
    type Output = (Lexeme, DimensionsOrQualifier);
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (Lexeme, DimensionsOrQualifier)> {
        let variable = Map(Underscore, Identified::Variable);
        let (named, rest) = Alt(variable, NameOrReceiver(None)).run(input)?;
        match named {
            Identified::Variable(name) => {
                let (dimensions, rest) = DIMENSIONS.run(rest)?;
                let dimensions = DimensionsOrQualifier::Dimensions(dimensions);
                Ok(((name, dimensions), rest))
            }
            Identified::Receiver { qualifier, this } => match qualifier.into() {
                dimensions @ DimensionsOrQualifier::Dimensions(_) => Ok(((this, dimensions), rest)),
                DimensionsOrQualifier::Qualifier(_) => {
                    let refused = Fail(
                        Message::Expected(Accept::RightParen),
                        Rule::PreviousEnd,
                        PhantomData,
                    )
                    .run(rest);
                    match rest.current().map(|lexeme| lexeme.token.kind) {
                        Some(TokenKind::Punct(Punct::RParen)) => {
                            refused.map_err(|failure| Failure {
                                committed: failure.committed,
                                reason: Reason::ReadPast(rest.scan.error(failure)),
                            })
                        }
                        _ => refused,
                    }
                }
            },
        }
    }
}

#[derive(Clone, Copy)]
struct CatchClause;

impl Grammar for CatchClause {
    type Output = Catch;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Catch> {
        let ((keyword, (open, (modifiers, (first, rest)))), after) = Seq(
            Any,
            Seq(
                LEFT_PAREN,
                Seq(
                    OptFinalGrammar,
                    Seq(
                        UNRESTRICTED_TYPE_OR_VOID,
                        Many(Seq(BAR, UNRESTRICTED_TYPE_OR_VOID)),
                    ),
                ),
            ),
        )
        .run(input)?;
        let (((name, dimensions), (close, body)), remaining) =
            Cut(Seq(CatchName, Seq(RIGHT_PAREN, BlockGrammar))).run(after)?;
        Ok((
            Catch {
                keyword,
                open,
                modifiers,
                first,
                rest,
                name,
                dimensions,
                close,
                body,
            },
            remaining,
        ))
    }
}

#[derive(Clone, Copy)]
struct TryStatement;

impl Grammar for TryStatement {
    type Output = Try;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Try> {
        let resources = Map(
            Seq(
                Peek(LEFT_PAREN),
                Seq(
                    LEFT_PAREN,
                    Seq(
                        ResourceGrammar,
                        Seq(
                            Many(Map(
                                Seq(
                                    Peek(Ahead(SEMICOLON, Not(TokenKind::Punct(Punct::RParen)))),
                                    Seq(SEMICOLON, ResourceGrammar),
                                ),
                                |((), resource)| resource,
                            )),
                            Seq(Opt(SEMICOLON), RIGHT_PAREN),
                        ),
                    ),
                ),
            ),
            |((), (open, (first, (rest, (trailing, close)))))| Resources {
                open,
                first,
                rest,
                trailing,
                close,
            },
        );
        let ((keyword, (resources, (body, (catches, finally)))), rest) = Seq(
            Any,
            Seq(
                Opt(resources),
                Seq(
                    BlockGrammar,
                    Seq(
                        Many(Map(Seq(Peek(CATCH), CatchClause), |((), catch)| catch)),
                        Opt(Seq(FINALLY, BlockGrammar)),
                    ),
                ),
            ),
        )
        .run(input)?;
        let refused = Failure {
            reason: Reason::Failed(Proposition {
                message: Message::TryWithoutCatch,
                rule: Rule::Earlier(keyword.at),
                at: input.pos,
                severed: input.severed,
            }),
            committed: true,
        };
        let handled = match (resources, finally) {
            (Some(resources), finally) => Handled::Resources {
                resources,
                catches,
                finally,
            },
            (None, finally) => {
                let mut caught = catches.into_iter();
                match (caught.next(), finally) {
                    (Some(first), finally) => Handled::Caught {
                        first: Box::new(first),
                        rest: caught.collect(),
                        finally,
                    },
                    (None, Some(finally)) => Handled::Finally(finally),
                    (None, None) => return Err(refused),
                }
            }
        };
        Ok((
            Try {
                keyword,
                body,
                handled,
            },
            rest,
        ))
    }
}

#[derive(Clone, Copy)]
struct ForStatement;

impl Grammar for ForStatement {
    type Output = Simple;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Simple> {
        let ((keyword, (open, start)), after) =
            Seq(Any, Seq(LEFT_PAREN, ForInitGrammar)).run(input)?;
        match start {
            ForStart::Each(variable) => {
                let ((colon, (expression, (close, body))), rest) =
                    Seq(COLON, Seq(Expression, Seq(RIGHT_PAREN, Embedded))).run(after)?;
                Ok((
                    Simple::ForEach(Box::new(ForEach {
                        keyword,
                        open,
                        variable: *variable,
                        colon,
                        expression: Box::new(expression),
                        close,
                        body,
                    })),
                    rest,
                ))
            }
            ForStart::Init(init) => {
                let ((first, (condition, (second, (update, (close, body))))), rest) = Seq(
                    SEMICOLON,
                    Seq(
                        Opt(Map(
                            Seq(Peek(Not(TokenKind::Punct(Punct::Semicolon))), Expression),
                            |((), condition)| Box::new(condition),
                        )),
                        Seq(SEMICOLON, Seq(ForUpdateGrammar, Seq(RIGHT_PAREN, Embedded))),
                    ),
                )
                .run(after)?;
                Ok((
                    Simple::For(Box::new(For {
                        keyword,
                        open,
                        init,
                        first,
                        condition,
                        second,
                        update,
                        close,
                        body,
                    })),
                    rest,
                ))
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct SimpleStatement;

impl Grammar for SimpleStatement {
    type Output = Simple;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Simple> {
        let label = Opt(Map(Seq(Peek(LAX_IDENTIFIER), Cut(Name)), |((), name)| name));
        match input.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Punct(Punct::LBrace)) => Map(BlockGrammar, Simple::Block).run(input),
            Some(TokenKind::Keyword(Keyword::If)) => Map(
                Seq(
                    Any,
                    Seq(
                        ParExpression,
                        Seq(Embedded, Opt(Seq(Peek(ELSE), Seq(Any, Embedded)))),
                    ),
                ),
                |(keyword, (condition, (then, otherwise))): IfRead| {
                    Simple::If(Box::new(If {
                        keyword,
                        condition,
                        then,
                        otherwise: otherwise.map(|((), otherwise)| otherwise),
                    }))
                },
            )
            .run(input),
            Some(TokenKind::Keyword(Keyword::For)) => ForStatement.run(input),
            Some(TokenKind::Keyword(Keyword::While)) => Map(
                Seq(Any, Seq(ParExpression, Embedded)),
                |(keyword, (condition, body))| Simple::While {
                    keyword,
                    condition,
                    body,
                },
            )
            .run(input),
            Some(TokenKind::Keyword(Keyword::Do)) => Map(
                Seq(
                    Any,
                    Seq(Embedded, Seq(WHILE, Seq(ParExpression, SEMICOLON))),
                ),
                |(keyword, (body, (until, (condition, semicolon))))| {
                    Simple::Do(Box::new(Do {
                        keyword,
                        body,
                        until,
                        condition,
                        semicolon,
                    }))
                },
            )
            .run(input),
            Some(TokenKind::Keyword(Keyword::Try)) => {
                Map(TryStatement, |statement| Simple::Try(Box::new(statement))).run(input)
            }
            Some(TokenKind::Keyword(Keyword::Synchronized)) => Map(
                Seq(Any, Seq(ParExpression, BlockGrammar)),
                |(keyword, (lock, body))| Simple::Synchronized {
                    keyword,
                    lock,
                    body,
                },
            )
            .run(input),
            Some(TokenKind::Keyword(Keyword::Return)) => Map(
                Seq(
                    Any,
                    Seq(
                        Opt(Map(
                            Seq(Peek(Not(TokenKind::Punct(Punct::Semicolon))), Expression),
                            |((), value)| Box::new(value),
                        )),
                        SEMICOLON,
                    ),
                ),
                |(keyword, (value, semicolon))| Simple::Return {
                    keyword,
                    value,
                    semicolon,
                },
            )
            .run(input),
            Some(TokenKind::Keyword(Keyword::Throw)) => {
                Map(ThrowStatement, Simple::Throw).run(input)
            }
            Some(TokenKind::Keyword(Keyword::Switch)) => {
                Map(SwitchGrammar(Switching::Statement), |switch| {
                    Simple::Switch(Box::new(switch))
                })
                .run(input)
            }
            Some(TokenKind::Keyword(Keyword::Break)) => Map(
                Seq(Any, Seq(label, SEMICOLON)),
                |(keyword, (label, semicolon))| Simple::Break {
                    keyword,
                    label,
                    semicolon,
                },
            )
            .run(input),
            Some(TokenKind::Keyword(Keyword::Continue)) => Map(
                Seq(Any, Seq(label, SEMICOLON)),
                |(keyword, (label, semicolon))| Simple::Continue {
                    keyword,
                    label,
                    semicolon,
                },
            )
            .run(input),
            Some(TokenKind::Punct(Punct::Semicolon)) => Map(Any, Simple::Empty).run(input),
            Some(TokenKind::Keyword(Keyword::Assert)) => Map(
                Seq(
                    Any,
                    Seq(
                        Expression,
                        Seq(
                            Opt(Map(
                                Seq(Peek(COLON), Seq(COLON, Expression)),
                                |((), (colon, message))| (colon, Box::new(message)),
                            )),
                            SEMICOLON,
                        ),
                    ),
                ),
                |(keyword, (condition, (message, semicolon)))| Simple::Assert {
                    keyword,
                    condition: Box::new(condition),
                    message,
                    semicolon,
                },
            )
            .run(input),
            Some(TokenKind::Keyword(Keyword::Else)) => {
                let ((keyword, _), rest) = Seq(Any, Embedded).run(input)?;
                Cut(Fail(
                    Message::ElseWithoutIf,
                    Rule::Earlier(keyword.at),
                    PhantomData,
                ))
                .run(rest)
            }
            Some(TokenKind::Keyword(Keyword::Finally)) => {
                let ((keyword, _), rest) = Seq(Any, Embedded).run(input)?;
                Cut(Fail(
                    Message::FinallyWithoutTry,
                    Rule::Earlier(keyword.at),
                    PhantomData,
                ))
                .run(rest)
            }
            Some(TokenKind::Keyword(Keyword::Catch)) => {
                let (catch, rest) = CatchClause.run(input)?;
                Cut(Fail(
                    Message::CatchWithoutTry,
                    Rule::Earlier(catch.keyword.at),
                    PhantomData,
                ))
                .run(rest)
            }
            _ => Map(YieldStatement, Simple::Yield).run(input),
        }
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
    fn when_block_with_each_kind_of_control_statement_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 48] = [
            (
                "{ if (a) b(); else c(); }",
                Ok(
                    "(Block (IfStmt (Parenthesized (Name)) (ExpressionStmt (MethodCall (Name) (Arguments))) (ExpressionStmt (MethodCall (Name) (Arguments)))))",
                ),
            ),
            (
                "{ if (a) {} }",
                Ok("(Block (IfStmt (Parenthesized (Name)) (Block)))"),
            ),
            (
                "{ while (a) b(); }",
                Ok(
                    "(Block (WhileStmt (Parenthesized (Name)) (ExpressionStmt (MethodCall (Name) (Arguments)))))",
                ),
            ),
            (
                "{ do b(); while (a); }",
                Ok(
                    "(Block (DoStmt (ExpressionStmt (MethodCall (Name) (Arguments))) (Parenthesized (Name))))",
                ),
            ),
            (
                "{ for (int i = 0; i < n; i++) {} }",
                Ok(
                    "(Block (ForStmt (ForInit (LocalVariableDecl (Modifiers) (PrimitiveType) (VariableDeclarator (Literal)))) (Binary (Name) (Name)) (ForUpdate (Postfix (Name))) (Block)))",
                ),
            ),
            (
                "{ for (;;) {} }",
                Ok("(Block (ForStmt (ForInit) (ForUpdate) (Block)))"),
            ),
            (
                "{ for (A a : b) c(); }",
                Ok(
                    "(Block (ForEachStmt (LocalVariableDecl (Modifiers) (ClassType)) (Name) (ExpressionStmt (MethodCall (Name) (Arguments)))))",
                ),
            ),
            (
                "{ try (A a = b; c;) {} catch (E | F e) {} finally {} }",
                Ok(
                    "(Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ClassType) (Name)) (Resource (Name))) (Block) (CatchClause (Modifiers) (CatchType (ClassType) (ClassType)) (Block)) (FinallyClause (Block))))",
                ),
            ),
            (
                "{ try {} catch (final @A E e[]) {} }",
                Ok(
                    "(Block (TryStmt (Block) (CatchClause (Modifiers (Annotation (QualifiedName))) (CatchType (ClassType)) (Dimension) (Block))))",
                ),
            ),
            (
                "{ try {} finally {} }",
                Ok("(Block (TryStmt (Block) (FinallyClause (Block))))"),
            ),
            (
                "{ try (a) {} }",
                Ok("(Block (TryStmt (ResourceSpecification (Resource (Name))) (Block)))"),
            ),
            (
                "{ synchronized (a) {} }",
                Ok("(Block (SynchronizedStmt (Parenthesized (Name)) (Block)))"),
            ),
            (
                "{ return; return a; }",
                Ok("(Block (ReturnStmt) (ReturnStmt (Name)))"),
            ),
            ("{ throw a; }", Ok("(Block (ThrowStmt (Name)))")),
            (
                "{ break; break a; continue; continue a; }",
                Ok("(Block (BreakStmt) (BreakStmt) (ContinueStmt) (ContinueStmt))"),
            ),
            ("{ ; }", Ok("(Block (EmptyStmt))")),
            (
                "{ assert a; assert a : b; }",
                Ok("(Block (AssertStmt (Name)) (AssertStmt (Name) (Name)))"),
            ),
            (
                "{ switch (a) { default -> {} } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel) (Block)))))",
                ),
            ),
            ("{ yield a; }", Ok("(Block (YieldStmt (Name)))")),
            (
                "{ try {} }",
                Err((
                    2,
                    "'try' without 'catch', 'finally' or resource declarations",
                )),
            ),
            ("{ else a(); }", Err((2, "'else' without 'if'"))),
            ("{ finally {} }", Err((2, "'finally' without 'try'"))),
            ("{ catch (E e) {} }", Err((2, "'catch' without 'try'"))),
            ("{ try {} catch (E e[) {} }", Err((20, "']' expected"))),
            ("{ try {} catch (E e[][) {} }", Err((22, "']' expected"))),
            (
                "{ try {} catch (E e @A) {} }",
                Err((20, "illegal start of type")),
            ),
            (
                "{ try {} catch (E this) {} }",
                Err((
                    18,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "{ try {} catch (E b.this) {} }",
                Err((
                    20,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            ("{ try {} catch (E b.C[]) {} }", Err((21, "')' expected"))),
            ("{ try {} catch (E _.b) {} }", Err((19, "')' expected"))),
            (
                "{ try {} catch (A _[]) {} }",
                Err((
                    18,
                    "the underscore keyword '_' is not allowed to be followed by brackets",
                )),
            ),
            (
                "{ try {} catch (@A var b) {} }",
                Err((19, "'var' is not allowed here")),
            ),
            (
                "{ try {} catch (A | @B var c) {} }",
                Err((23, "'var' is not allowed here")),
            ),
            (
                "{ try {} catch (A | @B yield[] c) {} }",
                Err((28, "'yield' is not allowed here")),
            ),
            (
                "{ try {} catch (E assert) {} }",
                Err((
                    18,
                    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "{ try {} catch (E b._) {} }",
                Err((20, "underscore not allowed here")),
            ),
            ("{ case 1: }", Err((2, "orphaned case"))),
            ("{ default: }", Err((2, "orphaned default"))),
            ("{ if (a) }", Err((9, "illegal start of statement"))),
            ("{ if (a) case 1: }", Err((9, "illegal start of statement"))),
            ("{ break _; }", Err((8, "underscore not allowed here"))),
            (
                "{ try {} catch (static E e) {} }",
                Err((23, "modifier static not allowed here")),
            ),
            ("{ do a(); b(); }", Err((9, "while expected"))),
            ("{ try () {} }", Err((7, "illegal start of expression"))),
            (
                "{ try (A a @B = b) {} }",
                Err((11, "illegal start of type")),
            ),
            ("{ if a {} }", Err((4, "'(' expected"))),
            (
                "{ while (a) int b; }",
                Err((16, "variable declaration not allowed here")),
            ),
            (
                "{ switch (a) { case 1 -> throw b; } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (Literal)) (ThrowStmt (Name))))))",
                ),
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
    fn when_parse_with_a_file_that_ends_behind_a_handler_without_its_try_or_if_then_returns_javac_s_error()
     {
        let cases: [(&str, usize, &str); 7] = [
            (
                "class A { void f() { catch (E e) { }",
                21,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { catch (E e) { } }",
                21,
                "'catch' without 'try'",
            ),
            (
                "class A { void f() { finally { }",
                21,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { finally { } }",
                21,
                "'finally' without 'try'",
            ),
            (
                "class A { void f() { else { }",
                21,
                "reached end of file while parsing",
            ),
            ("class A { void f() { else { } }", 21, "'else' without 'if'"),
            (
                "class A { void f() { else { } #",
                30,
                "illegal character: '#'",
            ),
        ];
        for (source, offset, message) in cases {
            let result = crate::parser::parse(source);

            assert_eq!(
                result.map(|_| "accepted"),
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned(),
                })),
                "{source}"
            );
        }
    }
}
