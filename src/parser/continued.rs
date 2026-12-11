use super::grammar::{
    Alt, Failure, Grammar, Input, Lexeme, Many, Map, Miss, OneOf, Opt, Peek, Ran, Seq,
};
use super::instanceof::{Target, TypeTestTarget};
use super::operators::{
    ASSIGN, Assigned, Assignment, COLON, Conditional, Conditioned, INSTANCEOF, Operand, Operator,
    QUESTION, Step as Stepping, Stepped, UNARY,
};
use crate::lexer::token::{Keyword, Punct, TokenKind};

#[derive(Clone)]
pub(super) enum Term {
    Read(Operand),
    Erroneous,
}

#[derive(Clone)]
pub(super) enum Step {
    Binary(Lexeme, Term),
    TypeTest(Target),
}

#[derive(Clone)]
pub(super) struct Branches {
    pub(super) then: Box<Expression>,
    pub(super) otherwise: Box<Ternary>,
}

#[derive(Clone)]
pub(super) struct Infix {
    pub(super) steps: Vec<Step>,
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
pub(super) struct Operated {
    pub(super) steps: Vec<Stepped>,
    pub(super) branches: Option<super::operators::Branches>,
    pub(super) value: Option<(Lexeme, Box<Assigned>)>,
}

type Read = (Lexeme, (Expression, (Option<Lexeme>, Ternary)));

type Branched = (Lexeme, (Assigned, (Lexeme, Conditioned)));

type Valued = Option<(Lexeme, Assigned)>;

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
struct TermGrammar;

impl Grammar for TermGrammar {
    type Output = Term;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Term> {
        match Peek(TERM3).run(input) {
            Ok(_) => Map(UNARY, Term::Read).run(input),
            Err(_) => Ok((Term::Erroneous, input)),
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
                    Map(Seq(INSTANCEOF, TypeTestTarget), |(_, target)| {
                        Step::TypeTest(target)
                    }),
                    Map(Seq(Operator, TermGrammar), |((operator, _), term)| {
                        Step::Binary(operator, term)
                    }),
                )),
                Opt(Seq(
                    QUESTION,
                    Seq(ExpressionGrammar, Seq(Opt(COLON), TernaryGrammar)),
                )),
            ),
            |(steps, branches): (Vec<Step>, Option<Read>)| Infix {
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
        )
        .run(input)
    }
}

#[derive(Clone, Copy)]
pub(super) struct OperatedGrammar;

impl Grammar for OperatedGrammar {
    type Output = Operated;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Operated> {
        Map(
            Seq(
                Many(Stepping(UNARY)),
                Seq(
                    Opt(Seq(
                        QUESTION,
                        Seq(
                            Assignment(UNARY, UNARY),
                            Seq(COLON, Conditional(UNARY, UNARY)),
                        ),
                    )),
                    Opt(Seq(ASSIGN, Assignment(UNARY, UNARY))),
                ),
            ),
            |(steps, (branches, value)): (Vec<Stepped>, (Option<Branched>, Valued))| Operated {
                steps,
                branches: branches.map(|(question, (then, (colon, otherwise)))| {
                    super::operators::Branches {
                        question,
                        then: Box::new(then),
                        colon,
                        otherwise: Box::new(otherwise),
                    }
                }),
                value: value.map(|(operator, value)| (operator, Box::new(value))),
            },
        )
        .run(input)
    }
}
