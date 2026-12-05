use super::Parser;
use super::blocks::{
    Block, BlockGrammar, Embedded, EmbeddedStatement, ForInit, ForInitGrammar, ForStart, ForUpdate,
    ForUpdateGrammar, LAX_IDENTIFIER, LocalVariable, Resource, ResourceGrammar,
};
use super::grammar::{
    Accept, Ahead, Any, Bridged, Cut, Earlier, Failure, Grammar, Input, Is, Lexeme, Many, Map,
    Message, Name, Not, OneOf, Opt, Peek, Proposition, Ran, Reason, Rule, SEMICOLON, Seq, bridged,
};
use super::modifiers::{Modifiers, PatternModifiersGrammar};
use super::operators::Expression;
use super::projection::Term;
use super::switch::{Switch, SwitchGrammar, Switching, Yield, YieldStatement};
use super::syntax::Element;
use super::types::{TypeOrVoid, UNRESTRICTED_TYPE_OR_VOID, Unrestricted};
use crate::lexer::token::{Keyword, Punct, TokenKind};

type Else = (Lexeme, EmbeddedStatement);

type IfRead = (Lexeme, (Condition, (EmbeddedStatement, Option<((), Else)>)));

pub(super) struct Condition {
    pub(super) open: Lexeme,
    pub(super) expression: Term,
    pub(super) close: Lexeme,
}

pub(super) struct If {
    pub(super) keyword: Lexeme,
    pub(super) condition: Condition,
    pub(super) then: EmbeddedStatement,
    pub(super) otherwise: Option<Else>,
}

pub(super) struct Do {
    pub(super) keyword: Lexeme,
    pub(super) body: EmbeddedStatement,
    pub(super) until: Lexeme,
    pub(super) condition: Condition,
    pub(super) semicolon: Lexeme,
}

pub(super) struct For {
    pub(super) keyword: Lexeme,
    pub(super) open: Lexeme,
    pub(super) init: ForInit,
    pub(super) first: Lexeme,
    pub(super) condition: Option<Term>,
    pub(super) second: Lexeme,
    pub(super) update: ForUpdate,
    pub(super) close: Lexeme,
    pub(super) body: EmbeddedStatement,
}

pub(super) struct ForEach {
    pub(super) keyword: Lexeme,
    pub(super) open: Lexeme,
    pub(super) variable: LocalVariable,
    pub(super) colon: Lexeme,
    pub(super) expression: Term,
    pub(super) close: Lexeme,
    pub(super) body: EmbeddedStatement,
}

pub(super) struct Resources {
    pub(super) open: Lexeme,
    pub(super) first: Resource,
    pub(super) rest: Vec<(Lexeme, Resource)>,
    pub(super) trailing: Option<Lexeme>,
    pub(super) close: Lexeme,
}

pub(super) struct Catch {
    pub(super) keyword: Lexeme,
    pub(super) open: Lexeme,
    pub(super) modifiers: Modifiers,
    pub(super) first: Unrestricted<TypeOrVoid>,
    pub(super) rest: Vec<(Lexeme, Unrestricted<TypeOrVoid>)>,
    pub(super) name: Bridged<Vec<Element>>,
    pub(super) close: Lexeme,
    pub(super) body: Block,
}

pub(super) type Finally = (Lexeme, Block);

pub(super) enum Handled {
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

pub(super) struct Try {
    pub(super) keyword: Lexeme,
    pub(super) body: Block,
    pub(super) handled: Handled,
}

pub(super) enum Simple {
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
        value: Option<Term>,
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
        condition: Term,
        message: Option<(Lexeme, Term)>,
        semicolon: Lexeme,
    },
}

pub(super) struct Thrown {
    pub(super) keyword: Lexeme,
    pub(super) value: Term,
    pub(super) semicolon: Lexeme,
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
                value: Term::from(value),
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
                expression: Term::from(expression),
                close,
            },
        )
        .run(input)
    }
}

#[derive(Clone, Copy)]
struct CatchClause;

impl Grammar for CatchClause {
    type Output = Catch;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Catch> {
        let ((keyword, (open, ((_, modifiers), (first, rest)))), after) = Seq(
            Any,
            Seq(
                LEFT_PAREN,
                Seq(
                    PatternModifiersGrammar,
                    Seq(
                        UNRESTRICTED_TYPE_OR_VOID,
                        Many(Seq(BAR, UNRESTRICTED_TYPE_OR_VOID)),
                    ),
                ),
            ),
        )
        .run(input)?;
        let (name, after) = bridged(after, |parser| {
            let mut name = Vec::new();
            parser.expect_identifier(&mut name, Parser::missing)?;
            parser.declarator_dimensions(&mut name)?;
            Ok(name)
        })?;
        let ((close, body), remaining) = Seq(RIGHT_PAREN, BlockGrammar).run(after)?;
        Ok((
            Catch {
                keyword,
                open,
                modifiers,
                first,
                rest,
                name,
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
                rule: Rule::Earlier(Earlier::Lexeme(keyword.at)),
                at: input.pos,
                split: input.split,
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
                        expression: Term::from(expression),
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
                            |((), condition)| Term::from(condition),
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
        let refused = |message: Message, at: Lexeme| Failure {
            reason: Reason::Failed(Proposition {
                message,
                rule: Rule::Earlier(Earlier::Lexeme(at.at)),
                at: input.pos,
                split: input.split,
            }),
            committed: true,
        };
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
                            |((), value)| Term::from(value),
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
                                |((), (colon, message))| (colon, Term::from(message)),
                            )),
                            SEMICOLON,
                        ),
                    ),
                ),
                |(keyword, (condition, (message, semicolon)))| Simple::Assert {
                    keyword,
                    condition: Term::from(condition),
                    message,
                    semicolon,
                },
            )
            .run(input),
            Some(TokenKind::Keyword(Keyword::Else)) => {
                let ((keyword, _), _) = Seq(Any, Embedded).run(input)?;
                Err(refused(Message::ElseWithoutIf, keyword))
            }
            Some(TokenKind::Keyword(Keyword::Finally)) => {
                let ((keyword, _), _) = Seq(Any, Embedded).run(input)?;
                Err(refused(Message::FinallyWithoutTry, keyword))
            }
            Some(TokenKind::Keyword(Keyword::Catch)) => {
                let (catch, _) = CatchClause.run(input)?;
                Err(refused(Message::CatchWithoutTry, catch.keyword))
            }
            _ => Map(YieldStatement, Simple::Yield).run(input),
        }
    }
}

#[cfg(test)]
mod tests {

    use crate::parser::{Parser, Scanned};

    type Case<'c> = (&'c str, Result<&'c str, (usize, &'c str)>);

    #[test]
    fn when_block_with_each_kind_of_control_statement_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 34] = [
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
                .read(crate::parser::blocks::BlockGrammar)
                .map(|block| {
                    parser
                        .weave(crate::parser::projection::project(
                            crate::parser::projection::Construct::Block(block),
                        ))
                        .to_string()
                })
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
