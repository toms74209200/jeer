use super::grammar::{
    Alt, Failure, Grammar, Input, Lexeme, Many, Map, Miss, OneOf, Opt, Peek, Ran, Seq,
};
use super::instanceof::{Target, TypeTestTarget};
use super::literals::{Logged, LoggingOverflow, Negative};
use super::operators::{
    ASSIGN, Assigned, Assignment, Branches as Forks, COLON, Conditional, Conditioned, INSTANCEOF,
    INSTANCEOF_PRECEDENCE, Mode, Operand, Operation, Operator, PREFIX, QUESTION, Step as Stepping,
    Stepped, UNARY, resolve,
};
use super::parens::{Grouping, RIGHT_PAREN};
use super::recovered::{IdentLoop, RecoveredQualident, Recovering, Tail};
use super::selectors::CallGrammar;
use crate::lexer::token::{Keyword, Punct, TokenKind};

#[derive(Clone)]
pub(super) enum Term {
    Read(Operand),
    Prefixed(Lexeme, Box<Term>),
    Logged(Tail),
    Qualified(Box<IdentLoop>, Tail),
    Parenthesized(Box<Expression>, Tail),
    Erroneous,
}

#[derive(Clone)]
pub(super) struct Branches {
    pub(super) then: Box<Expression>,
    pub(super) otherwise: Box<Ternary>,
}

#[derive(Clone)]
pub(super) struct Infix {
    pub(super) steps: Vec<Stepped<Term, Target>>,
    pub(super) branches: Option<Branches>,
}

#[derive(Clone)]
pub(super) struct Ternary {
    pub(super) head: Term,
    pub(super) infix: Infix,
}

#[derive(Clone)]
pub(super) struct Expression {
    pub(super) target: Ternary,
    pub(super) value: Option<(Lexeme, Box<Expression>)>,
}

#[derive(Clone)]
pub(super) struct Continued {
    pub(super) infix: Infix,
    pub(super) value: Option<(Lexeme, Box<Expression>)>,
}

#[derive(Clone)]
pub(crate) enum Enclosing {
    Binary(Lexeme, Box<Operation>),
    TypeTest(Lexeme, Target),
}

#[derive(Clone)]
pub(crate) enum Conditioning {
    Stepped(Enclosing, Vec<Enclosing>, Option<Forks>),
    Branched(Forks),
}

#[derive(Clone)]
pub(crate) enum Operated {
    Conditioned(Conditioning, Option<(Lexeme, Box<Assigned>)>),
    Assigned((Lexeme, Box<Assigned>)),
}

type Read = (Lexeme, (Expression, (Option<Lexeme>, Ternary)));

type Branched = (Lexeme, (Assigned, (Lexeme, Conditioned)));

fn enclosed(step: Stepped, steps: Vec<Stepped>) -> (Enclosing, Vec<Enclosing>) {
    let (innermost, outer) = match step {
        Stepped::TypeTest(keyword, target) => (Enclosing::TypeTest(keyword, target), steps),
        Stepped::Binary((operator, level), operand) => {
            let bound = steps
                .iter()
                .position(|step| match step {
                    Stepped::Binary((_, binding), _) => *binding <= level,
                    Stepped::TypeTest(..) => INSTANCEOF_PRECEDENCE <= level,
                })
                .unwrap_or(steps.len());
            let mut right = steps;
            let outer = right.split_off(bound);
            (
                Enclosing::Binary(
                    operator,
                    Box::new(resolve(Operation::Operand(operand), right)),
                ),
                outer,
            )
        }
    };
    let mut outer = outer.into_iter();
    (
        innermost,
        match outer.next() {
            None => Vec::new(),
            Some(next) => {
                let (enclosing, enclosings) = enclosed(next, outer.collect());
                std::iter::once(enclosing).chain(enclosings).collect()
            }
        },
    )
}

const TERM3: OneOf = OneOf(&[
    TokenKind::Punct(Punct::PlusPlus),
    TokenKind::Punct(Punct::MinusMinus),
    TokenKind::Punct(Punct::Bang),
    TokenKind::Punct(Punct::Tilde),
    TokenKind::Punct(Punct::Plus),
    TokenKind::Punct(Punct::Minus),
    TokenKind::Punct(Punct::LParen),
    TokenKind::Punct(Punct::At),
    TokenKind::Punct(Punct::Lt),
    TokenKind::Keyword(Keyword::This),
    TokenKind::Keyword(Keyword::Super),
    TokenKind::Keyword(Keyword::New),
    TokenKind::Keyword(Keyword::Underscore),
    TokenKind::Keyword(Keyword::Assert),
    TokenKind::Keyword(Keyword::Enum),
    TokenKind::Keyword(Keyword::Byte),
    TokenKind::Keyword(Keyword::Short),
    TokenKind::Keyword(Keyword::Char),
    TokenKind::Keyword(Keyword::Int),
    TokenKind::Keyword(Keyword::Long),
    TokenKind::Keyword(Keyword::Float),
    TokenKind::Keyword(Keyword::Double),
    TokenKind::Keyword(Keyword::Boolean),
    TokenKind::Keyword(Keyword::Void),
    TokenKind::Keyword(Keyword::Switch),
    TokenKind::Identifier,
    TokenKind::True,
    TokenKind::False,
    TokenKind::Null,
    TokenKind::IntegerLiteral,
    TokenKind::FloatingLiteral,
    TokenKind::CharLiteral,
    TokenKind::StringLiteral,
    TokenKind::TextBlock,
]);

#[derive(Clone, Copy)]
struct InvalidYield;

impl Grammar for InvalidYield {
    type Output = ();
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (), Miss> {
        let called = Input {
            pos: input.pos + 1,
            split: None,
            ..input
        };
        match (
            input.current().map(|lexeme| (lexeme, lexeme.token.kind)),
            called.current().map(|lexeme| lexeme.token.kind),
        ) {
            (Some((name, TokenKind::Identifier)), Some(TokenKind::Punct(Punct::LParen)))
                if &input.scan.source[name.token.start..name.token.end] == "yield" =>
            {
                Ok(((), CallGrammar(super::operators::Expression).run(called)?.1))
            }
            _ => Err(Miss::Declined),
        }
    }
}

#[derive(Clone, Copy)]
struct ReadGrammar;

impl Grammar for ReadGrammar {
    type Output = Term;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Term> {
        match UNARY.run(input) {
            Ok((operand, rest)) => Ok((Term::Read(operand), rest)),
            Err(failure) => match Seq(RecoveredQualident, Recovering).run(input) {
                Ok(((qualified, tail), rest)) => {
                    Ok((Term::Qualified(Box::new(qualified), tail), rest))
                }
                Err(_) => Err(failure),
            },
        }
    }
}

#[derive(Clone, Copy)]
struct TermGrammar;

impl Grammar for TermGrammar {
    type Output = Term;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Term> {
        match (
            Alt(Logged, InvalidYield).run(input),
            Peek(Negative).run(input),
            Peek(TERM3).run(input),
        ) {
            (Ok(((), rest)), _, _) => Map(Recovering, Term::Logged).run(rest),
            (Err(_), Ok(_), _) => Map(UNARY, Term::Read).run(input),
            (Err(_), Err(_), Ok(_)) => Alt(
                Map(Seq(PREFIX, TermGrammar), |(operator, term)| {
                    Term::Prefixed(operator, Box::new(term))
                }),
                Alt(
                    Map(
                        Seq(
                            Grouping(Mode::Lambdas),
                            Seq(ExpressionGrammar, Seq(RIGHT_PAREN, Recovering)),
                        ),
                        |(_, (expression, (_, tail)))| {
                            Term::Parenthesized(Box::new(expression), tail)
                        },
                    ),
                    ReadGrammar,
                ),
            )
            .run(input),
            (Err(_), Err(_), Err(_)) => Ok((Term::Erroneous, input)),
        }
    }
}

#[derive(Clone, Copy)]
struct InfixGrammar;

impl Grammar for InfixGrammar {
    type Output = Infix;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Infix> {
        Map(
            Seq(
                Many(Alt(
                    Map(Seq(INSTANCEOF, TypeTestTarget), |(keyword, target)| {
                        Stepped::TypeTest(keyword, target)
                    }),
                    Map(Seq(Operator, TermGrammar), |(operator, term)| {
                        Stepped::Binary(operator, term)
                    }),
                )),
                Opt(Seq(
                    QUESTION,
                    Seq(ExpressionGrammar, Seq(Opt(COLON), TernaryGrammar)),
                )),
            ),
            |(steps, branches): (Vec<Stepped<Term, Target>>, Option<Read>)| Infix {
                steps,
                branches: branches.map(|(_, (then, (_, otherwise)))| Branches {
                    then: Box::new(then),
                    otherwise: Box::new(otherwise),
                }),
            },
        )
        .run(input)
    }
}

#[derive(Clone, Copy)]
struct TernaryGrammar;

impl Grammar for TernaryGrammar {
    type Output = Ternary;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Ternary> {
        Map(Seq(TermGrammar, InfixGrammar), |(head, infix)| Ternary {
            head,
            infix,
        })
        .run(input)
    }
}

#[derive(Clone, Copy)]
pub(super) struct ExpressionGrammar;

impl Grammar for ExpressionGrammar {
    type Output = Expression;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Expression> {
        Map(
            Seq(TernaryGrammar, Opt(Seq(ASSIGN, ExpressionGrammar))),
            |(target, value): (Ternary, Option<(Lexeme, Expression)>)| Expression {
                target,
                value: value.map(|(operator, value)| (operator, Box::new(value))),
            },
        )
        .run(input)
    }
}

#[derive(Clone, Copy)]
pub(super) struct ContinuedGrammar;

impl Grammar for ContinuedGrammar {
    type Output = Continued;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Continued, Miss> {
        Map(
            LoggingOverflow(Map(
                Seq(
                    Peek(Alt(
                        Map(Operator, |(operator, _)| operator),
                        Alt(INSTANCEOF, Alt(QUESTION, ASSIGN)),
                    )),
                    Seq(InfixGrammar, Opt(Seq(ASSIGN, ExpressionGrammar))),
                ),
                |(_, (infix, value)): ((), (Infix, Option<(Lexeme, Expression)>))| Continued {
                    infix,
                    value: value.map(|(operator, value)| (operator, Box::new(value))),
                },
            )),
            |(continued, _)| continued,
        )
        .run(input)
    }
}

#[derive(Clone, Copy)]
pub(super) struct OperatedGrammar;

impl Grammar for OperatedGrammar {
    type Output = Operated;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Operated, Miss> {
        let forks = Map(
            Seq(
                QUESTION,
                Seq(
                    Assignment(UNARY, UNARY),
                    Seq(COLON, Conditional(UNARY, UNARY)),
                ),
            ),
            |(question, (then, (colon, otherwise))): Branched| Forks {
                question,
                then: Box::new(then),
                colon,
                otherwise: Box::new(otherwise),
            },
        );
        let value = Map(
            Seq(ASSIGN, Assignment(UNARY, UNARY)),
            |(operator, value): (Lexeme, Assigned)| (operator, Box::new(value)),
        );
        Alt(
            Map(
                Seq(
                    Alt(
                        Map(
                            Seq(Stepping(UNARY), Seq(Many(Stepping(UNARY)), Opt(forks))),
                            |(first, (steps, forks))| {
                                let (innermost, enclosings) = enclosed(first, steps);
                                Conditioning::Stepped(innermost, enclosings, forks)
                            },
                        ),
                        Map(forks, Conditioning::Branched),
                    ),
                    Opt(value),
                ),
                |(conditioning, value)| Operated::Conditioned(conditioning, value),
            ),
            Map(value, Operated::Assigned),
        )
        .run(input)
    }
}
