use super::Scan;
use super::annotated::{AnnotatedHead, AnnotatedName, AnnotatedReference, Monkeys};
use super::grammar::{
    Accept, Alt, Cut, Fail, Failure, Grammar, Input, Is, Lexeme, Many, Map, Message, Miss, OneOf,
    Opt, Proposition, Ran, Reason, Rule, Seq,
};
use super::instanceof::{Target, TypeTestTarget};
use super::lambdas::Lambda;
use super::lambdas::{SingleLambda, StartLambda};
use super::literals::{Constant, Literal, Negated, Negative, Signed, Value};
use super::names::{BasicTerm, BasicTermGrammar, NameTerm, Named};
use super::parens::{Cast, Parenthesis, Parenthesized};
use super::selectors::{Head, HeadGrammar, InvocationGrammar, Place, Rest, RestSelectors};
use super::switch::{Switch, SwitchGrammar, Switching};
use crate::lexer::token::{Keyword, Punct, Token, TokenKind};
use std::marker::PhantomData;

#[derive(Clone)]
pub(crate) enum Operand {
    Lambda(Box<Lambda>, Vec<Rest>),
    Cast(Box<Cast>),
    Named(Box<Named>),
    Basic(Box<BasicTerm>),
    Parenthesized(Box<Parenthesized>, Vec<Rest>),
    Headed(Box<Head>, Vec<Rest>),
    Annotated(Box<AnnotatedReference>),
    AnnotatedName(Box<AnnotatedName>),
    Prefix(Lexeme, Box<Operand>),
    Postfix(Box<Operand>, Lexeme),
}

#[derive(Clone)]
pub(crate) enum Operation {
    Operand(Operand),
    Binary(Box<Operation>, Lexeme, u8, Box<Operation>),
    TypeTest(Box<Operation>, Lexeme, Target),
}

#[derive(Clone)]
pub(crate) struct Branches {
    pub(crate) question: Lexeme,
    pub(crate) then: Box<Assigned>,
    pub(crate) colon: Lexeme,
    pub(crate) otherwise: Box<Conditioned>,
}

#[derive(Clone)]
pub(crate) struct Conditioned {
    pub(crate) condition: Operation,
    pub(crate) branches: Option<Branches>,
}

#[derive(Clone)]
pub(crate) struct Assigned {
    pub(crate) target: Conditioned,
    pub(crate) value: Option<(Lexeme, Box<Assigned>)>,
}

#[derive(Clone)]
pub(super) enum Stepped<O = Operand, T = Target> {
    Binary((Lexeme, u8), O),
    TypeTest(Lexeme, T),
}

type Read = (Lexeme, (Assigned, (Lexeme, Conditioned)));

pub(super) trait Operating {
    type Operand;
    type Target;
    fn operand(operand: Self::Operand) -> Self;
    fn binary(left: Self, operator: (Lexeme, u8), right: Self) -> Self;
    fn tested(left: Self, keyword: Lexeme, target: Self::Target) -> Self;
}

impl Operating for Operation {
    type Operand = Operand;
    type Target = Target;
    fn operand(operand: Operand) -> Self {
        Operation::Operand(operand)
    }
    fn binary(left: Self, (operator, level): (Lexeme, u8), right: Self) -> Self {
        Operation::Binary(Box::new(left), operator, level, Box::new(right))
    }
    fn tested(left: Self, keyword: Lexeme, target: Target) -> Self {
        Operation::TypeTest(Box::new(left), keyword, target)
    }
}

struct Pending<T> {
    left: T,
    operator: Lexeme,
    precedence: u8,
}

const PRECEDENCE: [(Punct, u8); 19] = [
    (Punct::PipePipe, 1),
    (Punct::AmpAmp, 2),
    (Punct::Pipe, 3),
    (Punct::Caret, 4),
    (Punct::Amp, 5),
    (Punct::EqEq, 6),
    (Punct::BangEq, 6),
    (Punct::Lt, 7),
    (Punct::Gt, 7),
    (Punct::LtEq, 7),
    (Punct::GtEq, 7),
    (Punct::LtLt, 8),
    (Punct::GtGt, 8),
    (Punct::GtGtGt, 8),
    (Punct::Plus, 9),
    (Punct::Minus, 9),
    (Punct::Star, 10),
    (Punct::Slash, 10),
    (Punct::Percent, 10),
];

pub(super) const INSTANCEOF_PRECEDENCE: u8 = 7;

#[derive(Clone, Copy)]
pub(super) struct Operator;

impl Grammar for Operator {
    type Output = (Lexeme, u8);
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (Lexeme, u8), Miss> {
        match input.current().and_then(|lexeme| {
            PRECEDENCE
                .iter()
                .find(|(punct, _)| TokenKind::Punct(*punct) == lexeme.token.kind)
                .map(|(_, level)| (lexeme, *level))
        }) {
            Some(read) => Ok((
                read,
                Input {
                    pos: input.pos + 1,
                    ..input
                },
            )),
            None => Err(Miss::Declined),
        }
    }
}

pub(super) const PREFIX: OneOf = OneOf(&[
    TokenKind::Punct(Punct::Plus),
    TokenKind::Punct(Punct::Minus),
    TokenKind::Punct(Punct::PlusPlus),
    TokenKind::Punct(Punct::MinusMinus),
    TokenKind::Punct(Punct::Bang),
    TokenKind::Punct(Punct::Tilde),
]);

pub(super) const POSTFIX: OneOf = OneOf(&[
    TokenKind::Punct(Punct::PlusPlus),
    TokenKind::Punct(Punct::MinusMinus),
]);

pub(super) const ASSIGN: OneOf = OneOf(&[
    TokenKind::Punct(Punct::Assign),
    TokenKind::Punct(Punct::PlusEq),
    TokenKind::Punct(Punct::MinusEq),
    TokenKind::Punct(Punct::StarEq),
    TokenKind::Punct(Punct::SlashEq),
    TokenKind::Punct(Punct::PercentEq),
    TokenKind::Punct(Punct::AmpEq),
    TokenKind::Punct(Punct::PipeEq),
    TokenKind::Punct(Punct::CaretEq),
    TokenKind::Punct(Punct::LtLtEq),
    TokenKind::Punct(Punct::GtGtEq),
    TokenKind::Punct(Punct::GtGtGtEq),
]);

pub(super) const INSTANCEOF: OneOf = OneOf(&[TokenKind::Keyword(Keyword::Instanceof)]);

pub(super) const QUESTION: OneOf = OneOf(&[TokenKind::Punct(Punct::Question)]);

pub(super) const COLON: Is = Is(Accept::Colon);

pub(super) const FIX: fn((Operand, Vec<Lexeme>)) -> Operand = |(leaf, postfixes)| {
    postfixes.into_iter().fold(leaf, |operand, operator| {
        Operand::Postfix(Box::new(operand), operator)
    })
};

#[derive(Clone, Copy)]
pub(super) enum Mode {
    ExpressionOrType(Place),
    Type,
    Lambdas,
    PatternType,
    NoLambda,
}

impl Mode {
    fn expression(self) -> Mode {
        match self {
            Mode::Type | Mode::Lambdas | Mode::ExpressionOrType(_) => Mode::Lambdas,
            Mode::PatternType | Mode::NoLambda => Mode::NoLambda,
        }
    }

    pub(super) fn selected_type(self) -> Mode {
        match self {
            Mode::Type | Mode::Lambdas | Mode::ExpressionOrType(_) => Mode::Type,
            Mode::PatternType | Mode::NoLambda => Mode::PatternType,
        }
    }
}

impl From<Mode> for Message {
    fn from(mode: Mode) -> Self {
        match mode {
            Mode::Type | Mode::PatternType => Message::IllegalStartOfType,
            Mode::Lambdas | Mode::NoLambda | Mode::ExpressionOrType(_) => {
                Message::IllegalStartOfExpression
            }
        }
    }
}

#[inline(never)]
pub(super) fn illegal(mode: Mode, first: usize, input: Input<'_>) -> Failure {
    let Input { pos, severed, .. } = input;
    Failure {
        reason: Reason::Failed(Proposition {
            message: Message::from(mode),
            rule: Rule::Earlier(first),
            at: pos,
            severed,
        }),
        committed: true,
    }
}

#[derive(Clone, Copy)]
pub(super) struct Term<G>(pub(super) Mode, pub(super) G);

impl<G: Grammar> Grammar for Term<G> {
    type Output = G::Output;
    type Failure = G::Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, G::Output, G::Failure> {
        let mut ran = self.1.run(Input {
            scan: Scan {
                mode: self.0,
                ..input.scan
            },
            ..input
        });
        if let Ok((_, rest)) = &mut ran {
            rest.scan.mode = input.scan.mode;
        }
        ran
    }
}

#[derive(Clone, Copy)]
pub(super) struct SetMode<G>(pub(super) Mode, pub(super) G);

impl<G: Grammar> Grammar for SetMode<G> {
    type Output = G::Output;
    type Failure = G::Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, G::Output, G::Failure> {
        self.1.run(Input {
            scan: Scan {
                mode: self.0,
                ..input.scan
            },
            ..input
        })
    }
}

#[derive(Clone, Copy)]
pub(super) struct SelectExpression<G>(pub(super) G);

impl<G: Grammar> Grammar for SelectExpression<G> {
    type Output = G::Output;
    type Failure = G::Failure;
    fn run<'a>(&self, mut input: Input<'a>) -> Ran<'a, G::Output, G::Failure> {
        input.scan.mode = input.scan.mode.expression();
        self.0.run(input)
    }
}

pub(super) type SwitchExpressionGrammar = Cut<Map<SwitchGrammar, fn(Switch) -> Operand>>;

pub(super) const SWITCH_EXPRESSION: SwitchExpressionGrammar =
    Cut(Map(SwitchGrammar(Switching::Expression), |switch| {
        Operand::Headed(Box::new(Head::Switch(Box::new(switch))), Vec::new())
    }));

#[derive(Clone, Copy)]
struct LiteralTerm<G>(G);

impl<T, G: Grammar<Output = (Lexeme, T), Failure = Miss> + Copy> Grammar for LiteralTerm<G> {
    type Output = ((Lexeme, T), Vec<Rest>);
    type Failure = Miss;
    #[inline(never)]
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Self::Output, Miss> {
        let (((literal, value), rest), after) = Seq(self.0, RestSelectors).run(input)?;
        let end = after
            .scan
            .pushed
            .filter(|&at| {
                at == literal.at + 1
                    && literal.token.kind != TokenKind::TextBlock
                    && POSTFIX.run(after).is_err()
            })
            .and_then(|_| after.scan.scanned.lexeme(after.pos - 1))
            .map_or(literal.token.end, |last| last.token.end);
        let ended = Lexeme {
            token: Token {
                end,
                ..literal.token
            },
            ..literal
        };
        Ok((((ended, value), rest), after))
    }
}

#[derive(Clone, Copy)]
struct Term3;

impl Grammar for Term3 {
    type Output = Operand;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Operand> {
        let selected = Alt(
            Monkeys,
            Alt(
                Map(NameTerm, |named| Operand::Named(Box::new(named))),
                Alt(
                    Map(BasicTermGrammar, |basic| Operand::Basic(Box::new(basic))),
                    Alt(
                        Map(LiteralTerm(Literal), |((lexeme, value), rest)| {
                            Operand::Headed(
                                Box::new(Head::Literal(Constant { lexeme, value })),
                                rest,
                            )
                        }),
                        Map(Seq(HeadGrammar, RestSelectors), |(head, rest)| {
                            Operand::Headed(Box::new(head), rest)
                        }),
                    ),
                ),
            ),
        );
        let rest = Alt(
            Parenthesis,
            Alt(
                Map(Seq(selected, Many(POSTFIX)), FIX),
                Alt(InvocationGrammar, Primary),
            ),
        );
        match input.scan.mode {
            Mode::Type | Mode::Lambdas | Mode::ExpressionOrType(_) => Alt(
                Map(
                    Seq(SingleLambda, Many(POSTFIX)),
                    |((lambda, rest), postfixes)| FIX((Operand::Lambda(lambda, rest), postfixes)),
                ),
                rest,
            )
            .run(input),
            Mode::PatternType | Mode::NoLambda => rest.run(input),
        }
    }
}

#[derive(Clone, Copy)]
struct Primary;

impl Grammar for Primary {
    type Output = Operand;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Operand> {
        let refused = |message| Cut(Fail(message, Rule::Current, PhantomData)).run(input);
        match input.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Keyword(Keyword::Switch)) => SWITCH_EXPRESSION.run(input),
            Some(TokenKind::Keyword(Keyword::Underscore)) => refused(Message::UnderscoreName),
            Some(TokenKind::Keyword(Keyword::Assert)) => refused(Message::AssertName),
            Some(TokenKind::Keyword(Keyword::Enum)) => refused(Message::EnumName),
            _ => refused(Message::IllegalStartOfExpression),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Unary;

impl Grammar for Unary {
    type Output = Operand;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Operand> {
        Alt(
            Map(
                Seq(LiteralTerm(Negative), Many(POSTFIX)),
                |(((lexeme, signed), rest), postfixes)| {
                    let negative = match signed {
                        Signed::Negated(minus, value) => {
                            Head::Negative(minus, Negated(lexeme, value))
                        }
                        Signed::Logged => Head::Literal(Constant {
                            lexeme,
                            value: Value::Logged,
                        }),
                    };
                    FIX((Operand::Headed(Box::new(negative), rest), postfixes))
                },
            ),
            Alt(
                Map(Seq(PREFIX, *self), |(operator, operand)| {
                    Operand::Prefix(operator, Box::new(operand))
                }),
                Term3,
            ),
        )
        .run(input)
    }
}

#[derive(Clone, Copy)]
pub(super) struct StartOperand(pub(super) Place);

impl Grammar for StartOperand {
    type Output = Operand;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Operand> {
        Alt(
            Map(Seq(AnnotatedHead, Many(POSTFIX)), |(head, postfixes)| {
                FIX((Operand::AnnotatedName(Box::new(head)), postfixes))
            }),
            Alt(StartLambda(self.0), Unary),
        )
        .run(input)
    }
}

type StartGrammar = Term<Assignment<StartOperand, Unary>>;

pub(super) const STATEMENT: StartGrammar = Term(
    Mode::Lambdas,
    Assignment(StartOperand(Place::Statement), Unary),
);

pub(super) const FOR_START: StartGrammar =
    Term(Mode::Lambdas, Assignment(StartOperand(Place::For), Unary));

pub(super) const RESOURCE: StartGrammar = Term(
    Mode::Lambdas,
    Assignment(StartOperand(Place::Resource), Unary),
);

pub(super) const NO_LAMBDA: Term<Assignment<Unary, Unary>> =
    Term(Mode::NoLambda, Assignment(Unary, Unary));

#[derive(Clone, Copy)]
pub(super) struct Step<M>(pub(super) M);

impl<M: Grammar<Output = Operand, Failure = Failure> + Clone> Grammar for Step<M> {
    type Output = Stepped;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Stepped, Miss> {
        Alt(
            Map(Seq(INSTANCEOF, TypeTestTarget), |(keyword, target)| {
                Stepped::TypeTest(keyword, target)
            }),
            Map(Seq(Operator, self.0.clone()), |(operator, operand)| {
                Stepped::Binary(operator, operand)
            }),
        )
        .run(input)
    }
}

fn reduce<T: Operating>(
    current: T,
    mut pending: Vec<Pending<T>>,
    floor: u8,
) -> (T, Vec<Pending<T>>) {
    match pending.pop_if(|top| top.precedence >= floor) {
        Some(top) => reduce(
            T::binary(top.left, (top.operator, top.precedence), current),
            pending,
            floor,
        ),
        None => (current, pending),
    }
}

pub(super) fn resolve<T: Operating>(first: T, steps: Vec<Stepped<T::Operand, T::Target>>) -> T {
    let (current, pending) =
        steps
            .into_iter()
            .fold((first, Vec::new()), |(current, pending), step| match step {
                Stepped::TypeTest(keyword, target) => {
                    let (current, pending) = reduce(current, pending, INSTANCEOF_PRECEDENCE);
                    (T::tested(current, keyword, target), pending)
                }
                Stepped::Binary((operator, level), operand) => {
                    let (left, pending) = reduce(current, pending, level);
                    let pending = pending
                        .into_iter()
                        .chain([Pending {
                            left,
                            operator,
                            precedence: level,
                        }])
                        .collect();
                    (T::operand(operand), pending)
                }
            });
    reduce(current, pending, 0).0
}

#[derive(Clone, Copy)]
pub(super) struct Operators<F, M>(pub(super) F, pub(super) M);

impl<F, M> Grammar for Operators<F, M>
where
    F: Grammar<Output = Operand, Failure = Failure> + Clone,
    M: Grammar<Output = Operand, Failure = Failure> + Clone,
{
    type Output = Operation;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Operation> {
        Map(
            Seq(self.0.clone(), Many(Step(self.1.clone()))),
            |(first, steps): (Operand, Vec<Stepped>)| resolve(Operation::Operand(first), steps),
        )
        .run(input)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Conditional<F, M>(pub(super) F, pub(super) M);

impl<F, M> Grammar for Conditional<F, M>
where
    F: Grammar<Output = Operand, Failure = Failure> + Clone,
    M: Grammar<Output = Operand, Failure = Failure> + Clone,
{
    type Output = Conditioned;
    type Failure = Failure;
    #[inline(never)]
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Conditioned> {
        Map(
            Seq(
                Operators(self.0.clone(), self.1.clone()),
                Opt(Seq(
                    QUESTION,
                    Seq(
                        Assignment(self.1.clone(), self.1.clone()),
                        Seq(COLON, Conditional(self.1.clone(), self.1.clone())),
                    ),
                )),
            ),
            |(condition, branches): (Operation, Option<Read>)| Conditioned {
                condition,
                branches: branches.map(|(question, (then, (colon, otherwise)))| Branches {
                    question,
                    then: Box::new(then),
                    colon,
                    otherwise: Box::new(otherwise),
                }),
            },
        )
        .run(input)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Assignment<F, M>(pub(super) F, pub(super) M);

impl<F, M> Grammar for Assignment<F, M>
where
    F: Grammar<Output = Operand, Failure = Failure> + Clone,
    M: Grammar<Output = Operand, Failure = Failure> + Clone,
{
    type Output = Assigned;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Assigned> {
        Map(
            Seq(
                Conditional(self.0.clone(), self.1.clone()),
                Opt(Seq(ASSIGN, Assignment(self.1.clone(), self.1.clone()))),
            ),
            |(target, value): (Conditioned, Option<(Lexeme, Assigned)>)| Assigned {
                target,
                value: value.map(|(operator, value)| (operator, Box::new(value))),
            },
        )
        .run(input)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Expression;

impl Grammar for Expression {
    type Output = Assigned;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Assigned> {
        Term(Mode::Lambdas, Assignment(Unary, Unary)).run(input)
    }
}

#[cfg(test)]
mod tests {
    use super::LiteralTerm;
    use crate::parser::grammar::{Opt, Pushing};
    use crate::parser::literals::{Integral, Literal, Negative, Signed, Value};
    use crate::parser::operators::Expression;
    use crate::parser::projection::Tree;
    use crate::parser::{Diagnostic, ParseError};
    use crate::parser::{Parser, Scanned};

    type Case<'c> = (&'c str, Result<&'c str, (usize, &'c str)>);

    type Counted<'c> = (&'c str, Result<usize, (usize, &'c str)>);

    #[test]
    fn when_literal_term_with_each_lexeme_behind_it_then_returns_the_text_up_to_javac_s_end() {
        let cases = [
            ("'c' )", ("'c'", "'c'", 0)),
            ("null @A )", ("null @A", "null", 0)),
            ("\"s\" @A @b.C(1) )", ("\"s\" @A @b.C(1)", "\"s\"", 0)),
            ("true /* c */ @A /* d */ )", ("true /* c */ @A", "true", 0)),
            ("\"s\" @A() .b )", ("\"s\"", "\"s\"", 1)),
            ("\"s\" .b @A )", ("\"s\"", "\"s\"", 1)),
            ("null @A ++ )", ("null", "null", 0)),
            (
                "\"\"\"\n  s\"\"\" @A )",
                ("\"\"\"\n  s\"\"\"", "\"\"\"\n  s\"\"\"", 0),
            ),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let (read, _) = parser
                .read(Pushing(Opt(LiteralTerm(Literal))))
                .expect("the literal reads");

            let ((lexeme, value), rest) = read.expect("a literal starts the source");
            let Value::Other(spelled) = value else {
                panic!("the literal is a number: {source}");
            };
            assert_eq!(
                (
                    &source[lexeme.token.start..lexeme.token.end],
                    &source[spelled.token.start..spelled.token.end],
                    rest.len()
                ),
                expected,
                "{source}"
            );
        }
    }

    #[test]
    fn when_literal_term_with_a_negative_then_returns_the_text_of_the_number_up_to_javac_s_end() {
        let cases = [
            ("- 1 )", "1"),
            ("-1 @A(2) )", "1 @A(2)"),
            ("-1 @A() .b )", "1"),
            ("-1 @A -- )", "1"),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let (read, _) = parser
                .read(Pushing(Opt(LiteralTerm(Negative))))
                .expect("the negative reads");

            let ((lexeme, signed), _) = read.expect("a negative starts the source");
            assert_eq!(
                (&source[lexeme.token.start..lexeme.token.end], signed),
                (
                    expected,
                    Signed::Negated(scanned.lexemes[0], Integral::Int(-1))
                ),
                "{source}"
            );
        }
    }

    #[test]
    fn when_expression_with_each_operator_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 64] = [
            (
                "a instanceof void.<T>x;",
                Ok("(InstanceOf (Name) (Modifiers) (VoidType))"),
            ),
            (
                "a instanceof final void.<T>x;",
                Err((19, "modifier final not allowed here")),
            ),
            (
                "a instanceof final B.<T>x;",
                Err((21, "illegal start of type")),
            ),
            ("a instanceof B[].<T>x;", Err((17, "illegal start of type"))),
            ("a instanceof final B[] @A [;", Err((27, "']' expected"))),
            (
                "a instanceof final B[].x;",
                Err((19, "modifier final not allowed here")),
            ),
            ("a instanceof final B @A [ b", Err((25, "']' expected"))),
            ("a instanceof B @A [;", Err((19, "']' expected"))),
            ("a.b + c", Ok("(Binary (FieldAccess (Name)) (Name))")),
            ("a instanceof final B<;", Err((21, "illegal start of type"))),
            ("a instanceof final B[ b", Err((21, "']' expected"))),
            ("a instanceof final B.;", Err((21, "<identifier> expected"))),
            (
                "a instanceof @A final B",
                Err((22, "modifier final not allowed here")),
            ),
            ("(a) + b", Ok("(Binary (Parenthesized (Name)) (Name))")),
            (
                "a || b && c | d ^ e & f == g < h << i + j * k",
                Ok(
                    "(Binary (Name) (Binary (Name) (Binary (Name) (Binary (Name) (Binary (Name) (Binary (Name) (Binary (Name) (Binary (Name) (Binary (Name) (Binary (Name) (Name)))))))))))",
                ),
            ),
            ("a * b + c", Ok("(Binary (Binary (Name) (Name)) (Name))")),
            ("a - b - c", Ok("(Binary (Binary (Name) (Name)) (Name))")),
            ("a == b != c", Ok("(Binary (Binary (Name) (Name)) (Name))")),
            ("a < b > c", Ok("(Binary (Binary (Name) (Name)) (Name))")),
            ("a <= b >= c", Ok("(Binary (Binary (Name) (Name)) (Name))")),
            (
                "a << b >> c >>> d",
                Ok("(Binary (Binary (Binary (Name) (Name)) (Name)) (Name))"),
            ),
            ("a / b % c", Ok("(Binary (Binary (Name) (Name)) (Name))")),
            ("-a", Ok("(Unary (Name))")),
            ("+-~!a", Ok("(Unary (Unary (Unary (Unary (Name)))))")),
            ("++a", Ok("(Unary (Name))")),
            ("a++--", Ok("(Postfix (Postfix (Name)))")),
            ("-a++", Ok("(Unary (Postfix (Name)))")),
            (
                "a instanceof B",
                Ok("(InstanceOf (Name) (Modifiers) (ClassType))"),
            ),
            (
                "a instanceof B b",
                Ok("(InstanceOf (Name) (TypePattern (Modifiers) (ClassType)))"),
            ),
            (
                "a instanceof R(int x)",
                Ok(
                    "(InstanceOf (Name) (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (PrimitiveType))))",
                ),
            ),
            (
                "a instanceof @A B",
                Ok("(InstanceOf (Name) (Modifiers (Annotation (QualifiedName))) (ClassType))"),
            ),
            (
                "a + b instanceof C",
                Ok("(InstanceOf (Binary (Name) (Name)) (Modifiers) (ClassType))"),
            ),
            (
                "a instanceof B && c",
                Ok("(Binary (InstanceOf (Name) (Modifiers) (ClassType)) (Name))"),
            ),
            (
                "a == b instanceof C",
                Ok("(Binary (Name) (InstanceOf (Name) (Modifiers) (ClassType)))"),
            ),
            ("a ? b : c", Ok("(Conditional (Name) (Name) (Name))")),
            (
                "a ? b : c ? d : e",
                Ok("(Conditional (Name) (Name) (Conditional (Name) (Name) (Name)))"),
            ),
            (
                "a ? b : x -> y",
                Ok("(Conditional (Name) (Name) (Lambda (LambdaParameters) (Name)))"),
            ),
            (
                "a || b ? c : d",
                Ok("(Conditional (Binary (Name) (Name)) (Name) (Name))"),
            ),
            ("a = b", Ok("(Assignment (Name) (Name))")),
            (
                "a = b = c",
                Ok("(Assignment (Name) (Assignment (Name) (Name)))"),
            ),
            (
                "a += b ? c : d",
                Ok("(Assignment (Name) (Conditional (Name) (Name) (Name)))"),
            ),
            ("a >>>= b", Ok("(Assignment (Name) (Name))")),
            ("(int) -a", Ok("(Cast (PrimitiveType) (Unary (Name)))")),
            (
                "switch (a) { default -> 1; }.g()",
                Ok(
                    "(SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal)))))",
                ),
            ),
            (
                "switch (a) { default -> 1; }[0]",
                Ok(
                    "(SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal)))))",
                ),
            ),
            (
                "switch (a) { default -> 1; }::g",
                Ok(
                    "(SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal)))))",
                ),
            ),
            (
                "switch (a) { default -> 1; }++",
                Ok(
                    "(SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal)))))",
                ),
            ),
            (
                "switch (a) { default -> 1; }--",
                Ok(
                    "(SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal)))))",
                ),
            ),
            (
                "switch (a) { default -> 1; }.new B()",
                Ok(
                    "(SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal)))))",
                ),
            ),
            (
                "<T>switch (a) { default -> 1; }.g()",
                Ok(
                    "(SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal)))))",
                ),
            ),
            (
                "<T>switch (a) { default -> 1; }++",
                Ok(
                    "(SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal)))))",
                ),
            ),
            (
                "-switch (a) { default -> 1; }++",
                Ok(
                    "(Unary (SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal))))))",
                ),
            ),
            (
                "(int) switch (a) { default -> 1; }++",
                Ok(
                    "(Cast (PrimitiveType) (SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal))))))",
                ),
            ),
            ("(int) a++", Ok("(Cast (PrimitiveType) (Postfix (Name)))")),
            (
                "(switch (a) { default -> 1; }).g()++",
                Ok(
                    "(Postfix (MethodCall (Parenthesized (SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal)))))) (Arguments)))",
                ),
            ),
            (
                "<T>this().g++",
                Ok("(Postfix (FieldAccess (MethodCall (TypeArguments (ClassType)) (Arguments))))"),
            ),
            (
                "switch (a) { default -> 1; } + switch (a) { default -> 1; }[0]",
                Ok(
                    "(Binary (SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal))))) (SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal))))))",
                ),
            ),
            (
                "switch (a) { default -> 1; } instanceof B",
                Ok(
                    "(InstanceOf (SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal))))) (Modifiers) (ClassType))",
                ),
            ),
            (
                "switch (a) { default -> 1; } ? b : c",
                Ok(
                    "(Conditional (SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal))))) (Name) (Name))",
                ),
            ),
            (
                "switch (a) { default -> 1; } = b",
                Ok(
                    "(Assignment (SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal))))) (Name))",
                ),
            ),
            ("a ? b c", Err((5, ": expected"))),
            (
                "a instanceof final B",
                Err((19, "modifier final not allowed here")),
            ),
            ("a instanceof (B b)", Err((13, "illegal start of type"))),
            ("a + ", Err((4, "reached end of file while parsing"))),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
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
    fn when_parse_with_a_lambda_in_an_annotation_then_returns_the_count_of_lambdas_or_javac_s_error()
     {
        let cases: [Counted; 185] = [
            (
                "class A { boolean b = o instanceof R(A @X(a -> 1) [] c); }",
                Err((43, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X((a, b) -> 1) [] c); }",
                Err((44, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(int @X(a -> 1) [] c); }",
                Err((45, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A<B> @X(a -> 1) [] c); }",
                Err((46, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A[] @X(a -> 1) [] c); }",
                Err((45, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A.@X(a -> 1) B c); }",
                Err((43, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A<@X(a -> 1) B> c); }",
                Err((43, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X({a -> 1}) [] c); }",
                Err((44, "annotation is missing element value")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(x = a -> 1) [] c); }",
                Err((47, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case R(A @X(a -> 1) [] c) -> { } } } }",
                Err((47, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case A @X(a -> 1) [] c -> { } } } }",
                Err((45, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(y ? a -> 1 : z) [] c); }",
                Err((47, ": expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X((Object) a -> 1) [] c); }",
                Err((52, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(@Y(a -> 1)) [] c); }",
                Err((46, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(S(A @X(a -> 1) [] c)); }",
                Err((45, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case A.@X(a -> 1) B c -> { } } } }",
                Err((45, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case A @X((a) -> 1) [] c -> { } } } }",
                Err((47, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(@X(a -> 1) A c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X((int a) -> 1) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(() -> 1) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(1) [] c); }",
                Ok(0),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(f(a -> 1)) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof A @X(a -> 1) [] c; }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B(a -> 1)) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { Object p = a -> 1; }) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof final A @X(a -> 1) [] c; }",
                Ok(1),
            ),
            ("class A { boolean b = (A @X(a -> 1) []) o; }", Ok(1)),
            (
                "class A { void f() { for (A @X(a -> 1) [] c : d) { } } }",
                Ok(1),
            ),
            (
                "class A { void f() { switch (o) { case @X(a -> 1) A c -> { } } } }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A<B @X(a -> 1) []> c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A<@X(a -> 1) ?> c); }",
                Err((43, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A<? extends @X(a -> 1) B> c); }",
                Err((53, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A<? extends B @X(a -> 1) []> c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A<B>.@X(a -> 1) C c); }",
                Err((46, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A<B>.C<@X(a -> 1) D> c); }",
                Err((48, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(int.@X(a -> 1) C c); }",
                Err((45, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(1) [] @X(a -> 1) [] c); }",
                Err((52, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A.@X(1) @Y(a -> 1) B c); }",
                Err((49, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(var @X(a -> 1) [] c); }",
                Err((45, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(final A @X(a -> 1) [] c); }",
                Err((49, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(@X(a -> 1) A @X(a -> 1) [] c); }",
                Err((54, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(int x, A @X(a -> 1) [] c); }",
                Err((50, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A.@X(a -> 1) S(int x)); }",
                Err((43, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(a -> 1) c); }",
                Err((43, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof A.@X(a -> 1) R(int c); }",
                Err((37, "annotations not allowed on record patterns")),
            ),
            (
                "class A { boolean b = o instanceof (A @X(a -> 1) [] c); }",
                Err((35, "illegal start of type")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(a -> 1) [] c) #",
                Err((43, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(a #",
                Err((44, "illegal character: '#'")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(a -> #",
                Err((43, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(a ->",
                Err((43, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(a",
                Err((43, "reached end of file while parsing")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { @Y(a -> 1) int p; }) [] c); }",
                Err((56, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { int p = 1; @Y(a -> 1) int q; }) [] c); }",
                Err((67, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { void f(@Y(a -> 1) int p) { } }) [] c); }",
                Err((63, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { void f() { @Y(a -> 1) int p; } }) [] c); }",
                Err((67, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { void f() { @Y(a -> 1) class C { } } }) [] c); }",
                Err((67, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { class C { @Y(a -> 1) int p; } }) [] c); }",
                Err((66, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { enum E { @Y(a -> 1) C } }) [] c); }",
                Err((65, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { enum E { C(a -> 1) } }) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { @interface E { int f() default a -> 1; } }) [] c); }",
                Err((84, "';' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { record E(@Y(a -> 1) int x) { } }) [] c); }",
                Err((65, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { <@Y(a -> 1) T> void f() { } }) [] c); }",
                Err((57, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { <T> @Y(a -> 1) int f() { } }) [] c); }",
                Err((60, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { <T extends @Y(a -> 1) C> void f() { } }) [] c); }",
                Err((67, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { void f() throws @Y(a -> 1) C { } }) [] c); }",
                Err((72, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { C @Y(a -> 1) [] f() { } }) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { int f() @Y(a -> 1) [] { } }) [] c); }",
                Err((64, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { int x @Y(a -> 1) []; }) [] c); }",
                Err((62, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { void f() { int x @Y(a -> 1) []; } }) [] c); }",
                Err((73, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { void f() { for (@Y(a -> 1) int x : y) { } } }) [] c); }",
                Err((72, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { void f() { try { } catch (@Y(a -> 1) C x) { } } }) [] c); }",
                Err((82, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { void f() { try (@Y(a -> 1) C x = y) { } } }) [] c); }",
                Err((72, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { void f() { g(a -> 1); x = a -> 1; if (a -> 1) { } return a -> 1; } }) [] c); }",
                Ok(4),
            ),
            (
                "class A { boolean b = o instanceof R(A @X((@Y(a -> 1) int p) -> 1) [] c); }",
                Err((47, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X((int p @Y(a -> 1) []) -> 1) [] c); }",
                Err((53, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(() -> a -> 1) [] c); }",
                Ok(2),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(() -> { @Y(a -> 1) int p; }) [] c); }",
                Err((54, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(() -> { int p = a -> 1; }) [] c); }",
                Ok(2),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(a -> { }) [] c); }",
                Err((43, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(_ -> 1) [] c); }",
                Err((42, "underscore not allowed here")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X((a -> 1)) [] c); }",
                Err((44, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(1 + a -> 1) [] c); }",
                Err((47, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(y[a -> 1]) [] c); }",
                Err((45, "']' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(y ? z : a -> 1) [] c); }",
                Err((51, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new int[] { a -> 1 }) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new int[a -> 1]) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new @Y(a -> 1) B()) [] c); }",
                Err((50, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B.@Y(a -> 1) C()) [] c); }",
                Err((52, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B<@Y(a -> 1) C>()) [] c); }",
                Err((52, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B<C @Y(a -> 1) []>()) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B @Y(a -> 1) [1]) [] c); }",
                Err((52, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X((@Y(a -> 1) C) d) [] c); }",
                Err((47, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X((C @Y(a -> 1) []) d) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X((C & @Y(a -> 1) D) d) [] c); }",
                Err((51, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(d instanceof @Y(a -> 1) C) [] c); }",
                Err((59, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(d instanceof C @Y(a -> 1) []) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(d instanceof S(@Y(a -> 1) C e)) [] c); }",
                Err((61, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(@Y(a -> 1) C::m) [] c); }",
                Err((46, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(C @Y(a -> 1) []::m) [] c); }",
                Err((48, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(C<@Y(a -> 1) D>::m) [] c); }",
                Err((48, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(C::<@Y(a -> 1) D>m) [] c); }",
                Err((50, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(C.<@Y(a -> 1) D>m()) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(switch (a) { case 1 -> a -> 1; default -> { yield a -> 1; } }) [] c); }",
                Ok(2),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(switch (a) { default -> { @Y(a -> 1) int x; } }) [] c); }",
                Err((72, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(switch (a) { case @Y(a -> 1) C c -> 1; default -> 2; }) [] c); }",
                Err((64, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(switch (a) { case C c when a -> 1; default -> 2; }) [] c); }",
                Ok(0),
            ),
            (
                "class A { void f() { switch (o) { case final A @X(a -> 1) [] c -> { } } } }",
                Err((51, "')' expected")),
            ),
            (
                "class A { int f = switch (o) { case A @X(a -> 1) [] c -> 1; }; }",
                Err((42, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case (@X(a -> 1) B) c -> { } } } }",
                Err((44, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case (B @X(a -> 1) []) c -> { } } } }",
                Ok(1),
            ),
            (
                "class A { void f() { switch (o) { case c instanceof @X(a -> 1) B -> { } } } }",
                Err((56, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case B @X(a -> 1) []::m -> { } } } }",
                Err((45, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case new @X(a -> 1) B() -> { } } } }",
                Err((47, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case new B() { @X(a -> 1) int x; } -> { } } } }",
                Err((53, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case new B() { int x; } -> { } } } }",
                Ok(0),
            ),
            (
                "class A { void f() { switch (o) { case new B(a -> 1) { int x = a -> 1; } -> { } } } }",
                Ok(2),
            ),
            (
                "class A { void f() { switch (o) { case B b when @X(a -> 1) B::m -> { } } } }",
                Err((52, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case B b when (@X(a -> 1) B) c -> { } } } }",
                Err((53, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case B b when (B @X(a -> 1) []) c -> { } } } }",
                Ok(1),
            ),
            (
                "class A { void f() { switch (o) { case B b when c instanceof @X(a -> 1) B -> { } } } }",
                Err((65, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case B b when c instanceof B @X(a -> 1) [] -> { } } } }",
                Ok(1),
            ),
            (
                "class A { void f() { switch (o) { case B b when c instanceof R(@X(a -> 1) B d) -> { } } } }",
                Err((67, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case B b when c instanceof R(B @X(a -> 1) [] d) -> { } } } }",
                Err((69, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case B b when new @X(a -> 1) B() == c -> { } } } }",
                Err((56, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case B b when new B() { @X(a -> 1) int x; } == c -> { } } } }",
                Err((62, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case B b when f(new B() { @X(a -> 1) int x; }) -> { } } } }",
                Ok(1),
            ),
            (
                "class A { void f() { switch (o) { case B b when f(@X(a -> 1) B::m) -> { } } } }",
                Ok(1),
            ),
            (
                "class A { void f() { switch (o) { case B b when B<C>.D @X(a -> 1) []::m -> { } } } }",
                Err((59, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case B b when B @X(a -> 1) []::m -> { } } } }",
                Err((54, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case B b when C<@X(a -> 1) B>::m -> { } } } }",
                Err((54, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case B b when B.<@X(a -> 1) C>m() -> { } } } }",
                Ok(1),
            ),
            (
                "class A { void f() { switch (o) { case B b when <@X(a -> 1) C>this() -> { } } } }",
                Ok(1),
            ),
            (
                "class A { void f() { switch (o) { case B b when (@X(a -> 1) int x) -> 1 -> { } } } }",
                Err((53, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case B b when () -> { @X(a -> 1) int x; } -> { } } } }",
                Err((60, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case B b when (switch (c) { case @X(a -> 1) B d -> 1; }) -> { } } } }",
                Err((71, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case B b when (switch (c) { default -> { @X(a -> 1) int x; } }) -> { } } } }",
                Err((79, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case B b -> { @X(a -> 1) int x; } } } }",
                Ok(1),
            ),
            (
                "class A { void f() { switch (o) { case B b when c: @X(a -> 1) int x; } } }",
                Ok(1),
            ),
            (
                "class A { @X(a -> 1) int x; Object o = (A @X(a -> 1) []) o; void f(A @X(a -> 1) [] p) { A @X(a -> 1) [] c; } }",
                Ok(4),
            ),
            (
                "class A { void f() { try (A.@X(a -> 1) B c = d) { } } }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof A @X(a -> 1) []; }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof A @X(a -> 1) []::m; }",
                Err((50, "';' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(<D>this() | b -> 1) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(<D>super().a() ? b -> 1 : 2) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(<D>this()[b -> 1]) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(f().<D>g() | b -> 1) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(a.<D>g() | b -> 1) [] c); }",
                Err((54, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(a.<D>g()[b -> 1]) [] c); }",
                Err((52, "']' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(a.<D>g().<D>h() | b -> 1) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(D::<D>m | b -> 1) [] c); }",
                Err((53, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new <D>D() | b -> 1) [] c); }",
                Err((56, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(super.<D>g() | b -> 1) [] c); }",
                Err((58, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X((<D>this()) | b -> 1) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(<D>this(), b -> 1) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(<D>this()) [] @X(b -> 1) [] c); }",
                Err((60, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(@Y(<D>this()), b -> 1) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(a[<D>this()] | b -> 1) [] c); }",
                Ok(1),
            ),
            (
                "class A { void f() { switch (x) { case D d when f().<D>g() | b -> { } } } }",
                Err((69, ": or -> expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(<D>this()) @Y(b -> 1) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(@Y(<D>this()) C::m | (b -> 1)) [] c); }",
                Err((55, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(@Y(<D>this()) @Z(b -> 1) C::m) [] c); }",
                Err((55, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { @Y(<D>this()) int x; @Z(b -> 1) int y; }) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { int x @Y(<D>this()) []; @Z(b -> 1) int y; }) [] c); }",
                Err((80, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { int x = <D>this(); @Z(b -> 1) int y; }) [] c); }",
                Err((75, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X((@Y(<D>this()) int x, @Z(b -> 1) int y) -> 1) [] c); }",
                Ok(2),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B(<D>this()) | b -> 1) [] c); }",
                Err((62, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(a instanceof @Y(<D>this()) C | b -> 1) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X((@Y(<D>this()) C) a | b -> 1) [] c); }",
                Err((65, "')' expected")),
            ),
            (
                "class A { void f() { switch (o) { case B b when new B() { void f() { A @X(b -> 1) [] c; for (A @X(b -> 1) [] c : d) { } try (A.@X(b -> 1) B c = d) { } } } == c -> { } } } }",
                Ok(3),
            ),
            (
                "class A { void f() { switch (o) { case B b when new B() { void f(int.@X(b -> 1) C c) { } } == c -> { } } } }",
                Ok(1),
            ),
            (
                "class A { void f() { switch (o) { case B b when (int.@X(b -> 1) C) c == c -> { } } } }",
                Ok(1),
            ),
            (
                "class A { void f() { switch (o) { case B b when c instanceof int.@X(b -> 1) C d -> { } } } }",
                Ok(1),
            ),
            (
                "class A { void f() { switch (o) { case B b when B.<int.@X(b -> 1) C>f() -> { } } } }",
                Ok(1),
            ),
            (
                "class A { void f() { switch (o) { case B b when c instanceof B<C>[]::m[b -> 1] | b -> { } } } }",
                Err((89, ": or -> expected")),
            ),
            (
                "class A { void f() { switch (o) { case B b when c instanceof B<C>[]::m | (b -> 1) -> { } } } }",
                Ok(1),
            ),
            (
                "class A { void f() { switch (o) { case B b when (() -> { x[b -> 1] = 1; g(); }) -> { } } } }",
                Ok(2),
            ),
            (
                "class A { void f() { switch (o) { case @X(<D>this()) A a, @X(b -> 1) B c -> { } } } }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(<@Y(b -> 1) D>this()) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(f().<@Y(b -> 1) D>g()) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(1 | @Y(<D>this()) C::m | b -> 1) [] c); }",
                Err((68, "')' expected")),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(1 | @Y(<D>this()) @Z(b -> 1) C::m) [] c); }",
                Ok(1),
            ),
            (
                "class A { void f() { switch (o) { case B b when @X(<D>this()) @Y(b -> 1) C::m -> { } } } }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X((C @Y(a -> 1) [] p) -> 1) [] c); }",
                Ok(2),
            ),
            (
                "class A { boolean b = o instanceof R(A @X((C<int[] @Y(b -> 1)>... x) -> 1) [] c); }",
                Ok(1),
            ),
            (
                "class A { boolean b = o instanceof R(A @X(new B() { void f(C<int[] @Y(b -> 1)>... x) { } }) [] c); }",
                Ok(0),
            ),
        ];
        for (source, expected) in cases {
            let result = crate::parser::parse(source).map(|unit| {
                crate::parser::syntax::Node::from(&unit)
                    .to_string()
                    .matches("(Lambda ")
                    .count()
            });

            assert_eq!(
                result,
                expected.map_err(|(offset, message)| {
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
    fn when_parse_with_explicit_type_arguments_before_a_case_arrow_then_returns_the_count_of_lambdas_or_javac_s_error()
     {
        let cases: [Counted; 32] = [
            (
                "class A { void f() { switch (x) { case D d when <D>this() | b -> { } } } }",
                Err((68, ": or -> expected")),
            ),
            (
                "class A { void f() { switch (x) { case D d when <D>this()::m | b -> { } } } }",
                Err((71, ": or -> expected")),
            ),
            (
                "class A { void f() { switch (x) { case D d when <D>super().a() && b -> { } } } }",
                Err((74, ": or -> expected")),
            ),
            (
                "class A { void f() { switch (x) { case D d when <D>this() + b -> { } } } }",
                Err((68, ": or -> expected")),
            ),
            (
                "class A { void f() { switch (x) { case D d when <D>this() ? a : b -> { } } } }",
                Err((72, ": or -> expected")),
            ),
            (
                "class A { void f() { switch (x) { case D d when a | <D>this() | b -> { } } } }",
                Err((72, ": or -> expected")),
            ),
            (
                "class A { void f() { switch (x) { case D d when !<D>this() | b -> { } } } }",
                Err((69, ": or -> expected")),
            ),
            (
                "class A { void f() { switch (x) { case D d when <D>this() | (b) -> { } } } }",
                Err((70, ": or -> expected")),
            ),
            (
                "class A { void f() { switch (x) { case D d when <D>this() | 1 -> { } } } }",
                Ok(0),
            ),
            (
                "class A { void f() { switch (x) { case D d when <D>this() | b.c -> { } } } }",
                Ok(0),
            ),
            (
                "class A { void f() { switch (x) { case D d when <D>this() | b() -> { } } } }",
                Ok(0),
            ),
            (
                "class A { void f() { switch (x) { case D d when <D>this() | b + 1 -> { } } } }",
                Ok(0),
            ),
            (
                "class A { void f() { switch (x) { case D d when <D>this() -> { } } } }",
                Ok(0),
            ),
            (
                "class A { void f() { switch (x) { case D d when <D>this() instanceof D -> { } } } }",
                Ok(0),
            ),
            (
                "class A { void f() { switch (x) { case D d when (<D>this() | b) -> { } } } }",
                Ok(0),
            ),
            (
                "class A { void f() { switch (x) { case D d when a.<D>f() | b -> { } } } }",
                Ok(0),
            ),
            (
                "class A { void f() { switch (x) { case D d when this() | b -> { } } } }",
                Ok(0),
            ),
            (
                "class A { void f() { switch (x) { case D d when D::<D>m | b -> { } } } }",
                Ok(0),
            ),
            (
                "class A { void f() { switch (x) { case D d when f(<D>this()) | b -> { } } } }",
                Ok(0),
            ),
            (
                "class A { void f() { switch (x) { case D d when f(<D>this(), b) -> { } } } }",
                Ok(0),
            ),
            (
                "class A { void f() { switch (x) { case D d when <D>this() instanceof D && b -> { } } } }",
                Err((82, ": or -> expected")),
            ),
            (
                "class A { void f() { switch (x) { case D d when <D>this() | (b) + b -> { } } } }",
                Err((74, ": or -> expected")),
            ),
            (
                "class A { void f() { switch (x) { case D d when new <D>D() | b -> { } } } }",
                Ok(0),
            ),
            (
                "class A { void f() { switch (x) { case D d when <D>this() | -b -> { } } } }",
                Err((69, ": or -> expected")),
            ),
            (
                "class A { void f() { switch (x) { case D d when <D>this() | (D) b -> { } } } }",
                Err((72, ": or -> expected")),
            ),
            (
                "class A { void f() { switch (x) { case <D>this() | b -> { } } } }",
                Err((59, ": or -> expected")),
            ),
            (
                "class A { void f() { switch (x) { case <D>this() + b -> { } } } }",
                Err((59, ": or -> expected")),
            ),
            (
                "class A { void f() { switch (x) { case 1, <D>this() | b -> { } } } }",
                Err((62, ": or -> expected")),
            ),
            (
                "class A { Object o = switch (x) { case D d when <D>this() | b -> 1; }; }",
                Err((66, ": or -> expected")),
            ),
            (
                "class A { void f() { switch (x) { case D d when <D>this() | b: } } }",
                Ok(0),
            ),
            (
                "class A { void f() { switch (x) { case D d when @X <D>this()::m | b -> { } } } }",
                Err((74, ": or -> expected")),
            ),
            (
                "class A { void f() { switch (x) { case D d when @X <D>this()::m -> { } } } }",
                Ok(0),
            ),
        ];
        for (source, expected) in cases {
            let result = crate::parser::parse(source).map(|unit| {
                crate::parser::syntax::Node::from(&unit)
                    .to_string()
                    .matches("(Lambda ")
                    .count()
            });

            assert_eq!(
                result,
                expected.map_err(|(offset, message)| {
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
    fn when_parse_with_an_illegal_start_in_a_declaration_then_returns_the_error_of_the_expression_around_it()
     {
        let cases = [
            (
                "class A { Object o = new B() { int x @A; }; }",
                (37, "illegal start of expression"),
            ),
            (
                "class A { Object o = new B() { int x = 1, y @A; }; }",
                (44, "illegal start of expression"),
            ),
            (
                "class A { Object o = new B() { int f() @A { } }; }",
                (39, "illegal start of expression"),
            ),
            (
                "class A { Object o = new B() { void f(int a @A) { } }; }",
                (44, "illegal start of expression"),
            ),
            (
                "class A { Object o = new B() { void f() { int x @A; } }; }",
                (48, "illegal start of expression"),
            ),
            (
                "class A { Object o = new B() { class C { int x @A; } }; }",
                (47, "illegal start of expression"),
            ),
            (
                "class A { Object o = new B() { enum E { X { int x @A; } } }; }",
                (50, "illegal start of expression"),
            ),
            (
                "class A { Object o = new B() { enum E { <T> X } }; }",
                (40, "illegal start of expression"),
            ),
            (
                "class A { Object o = new B() { class C { <T> @D C() { } } }; }",
                (45, "illegal start of expression"),
            ),
            (
                "class A { Object o = new B() { record R(int x @A) { } }; }",
                (46, "illegal start of expression"),
            ),
            (
                "class A { Object o = () -> { int x @A; }; }",
                (35, "illegal start of expression"),
            ),
            (
                "class A { Object o = () -> { for (int x @A : y) { } }; }",
                (40, "illegal start of expression"),
            ),
            (
                "class A { Object o = () -> { try (B x @A = y) { } }; }",
                (38, "illegal start of expression"),
            ),
            (
                "class A { Object o = () -> { try { } catch (B e @A) { } }; }",
                (48, "illegal start of expression"),
            ),
            (
                "class A { Object o = B<C>.D::m + new E() { int x @A; }; }",
                (49, "illegal start of expression"),
            ),
            (
                "class A { Object o = a instanceof B[] && new C() { int x @A; }; }",
                (57, "illegal start of expression"),
            ),
            (
                "enum E { X(new B() { int x @A; }) }",
                (27, "illegal start of expression"),
            ),
            (
                "class A { @X(new B() { int x @A; }) int z; }",
                (29, "illegal start of expression"),
            ),
            (
                "class A { void f(@X(() -> { class B { int x @A; } }) int a) { } }",
                (44, "illegal start of expression"),
            ),
            (
                "class A { B<@X(new C() { int x @A; }) D> y; }",
                (31, "illegal start of expression"),
            ),
            (
                "class A { Object o = switch (a) { default -> { int x @A; } }; }",
                (53, "illegal start of expression"),
            ),
            (
                "class A { void f() { switch (x) { case B b when new C() { int x @A; } -> { } } } }",
                (64, "illegal start of expression"),
            ),
            (
                "int x = new B() { int y @A; };",
                (24, "illegal start of expression"),
            ),
            (
                "class A { Object o = new B() { int x @A",
                (37, "reached end of file while parsing"),
            ),
            (
                "class A { Object o = new B() { int x @A; #",
                (37, "illegal start of expression"),
            ),
            ("class A { int x @A; }", (16, "illegal start of type")),
            (
                "class A { void f() { int x @A; } }",
                (27, "illegal start of type"),
            ),
            (
                "class A { void f() { switch (x) { default: int x @A; } } }",
                (49, "illegal start of type"),
            ),
            ("class A { <T> @X A() { } }", (14, "illegal start of type")),
            (
                "enum E { X(1) { int x @A; } }",
                (22, "illegal start of type"),
            ),
            (
                "enum E { X(() -> { }), <T> Y }",
                (23, "illegal start of type"),
            ),
            ("void f() { int y @A; }", (17, "illegal start of type")),
            (
                "class A { Object o = new B() { }; int y @A; }",
                (40, "illegal start of type"),
            ),
            (
                "class A { void f() { a = () -> { }; int y @A; } }",
                (42, "illegal start of type"),
            ),
            (
                "class A { Object o = new B() { int x; @X(1) C y; }; int z @A; }",
                (58, "illegal start of type"),
            ),
        ];
        for (source, (offset, message)) in cases {
            let error = crate::parser::parse(source).map(|_| "parsed");

            assert_eq!(
                error,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned(),
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_an_illegal_start_behind_annotations_then_returns_the_error_of_the_mode_they_leave()
     {
        let cases = [
            (
                "class A { @X(1) int x @A; }",
                (22, "illegal start of expression"),
            ),
            (
                "class A { @X(1) int x; int y @A; }",
                (29, "illegal start of expression"),
            ),
            (
                "class A { @X(1) enum E { <T> Y } }",
                (25, "illegal start of expression"),
            ),
            (
                "class A { @X(1) void f() { } <T> @Y A() { } }",
                (33, "illegal start of expression"),
            ),
            (
                "class A { @X({1}) int x @A; }",
                (24, "illegal start of expression"),
            ),
            (
                "class A { @X(@Y(1)) int x @A; }",
                (26, "illegal start of expression"),
            ),
            (
                "class A { @X(a = 1) int x @A; }",
                (26, "illegal start of expression"),
            ),
            (
                "class A { @X(a = {}) int x @A; }",
                (27, "illegal start of expression"),
            ),
            (
                "class A { @X(a = @Y) int x @A; }",
                (27, "illegal start of expression"),
            ),
            (
                "class A { void f(@X(1) int x, int y @A) { } }",
                (36, "illegal start of expression"),
            ),
            (
                "class A { void f(@X(1) int x) { int y @A; } }",
                (38, "illegal start of expression"),
            ),
            (
                "class A { void f() { @X(1) int x = 1; int y @A; } }",
                (44, "illegal start of expression"),
            ),
            (
                "class A { void f() { for (@X(1) int a : b) { } int y @A; } }",
                (53, "illegal start of expression"),
            ),
            (
                "class A { void f() { try (@X(1) int a = b) { } int y @A; } }",
                (53, "illegal start of expression"),
            ),
            (
                "class A { void f() { try { } catch (@X(1) B a) { } int y @A; } }",
                (57, "illegal start of expression"),
            ),
            (
                "class A { void f() { switch (x) { case @X(1) B b -> { int x @A; } } } }",
                (60, "illegal start of expression"),
            ),
            (
                "record R(@X(1) int a, int b @A) { }",
                (28, "illegal start of expression"),
            ),
            (
                "@X(1) class A { } class B { int x @A; }",
                (34, "illegal start of expression"),
            ),
            (
                "@X(1) package a; class A { int x @A; }",
                (33, "illegal start of expression"),
            ),
            (
                "@X(1) void f() { int y @A; }",
                (23, "illegal start of expression"),
            ),
            (
                "<T> void f(@X(1) int x, int y @A) { }",
                (30, "illegal start of expression"),
            ),
            (
                "@interface A { int f() default 1; int y @A; }",
                (40, "illegal start of expression"),
            ),
            ("class A { @X int x @A; }", (19, "illegal start of type")),
            ("class A { @X() int x @A; }", (21, "illegal start of type")),
            (
                "class A { @X({}) int x @A; }",
                (23, "illegal start of type"),
            ),
            (
                "class A { @X(@Y({})) int x @A; }",
                (27, "illegal start of type"),
            ),
            (
                "class A { <T> @X(1) B f() { } int y @A; }",
                (36, "illegal start of type"),
            ),
            (
                "class A { int @X(1) [] f; int y @A; }",
                (32, "illegal start of type"),
            ),
            (
                "class A extends @X(1) B { int y @A; }",
                (32, "illegal start of type"),
            ),
            (
                "class A { void f() throws @X(1) B { int y @A; } }",
                (42, "illegal start of type"),
            ),
            (
                "enum E { @X(1) A { int y @A; } }",
                (25, "illegal start of type"),
            ),
            (
                "<T> @X(1) void f(int y @A) { }",
                (23, "illegal start of type"),
            ),
            (
                "class A { void f() { a = b instanceof @X(1) B c; int x @A; } }",
                (55, "illegal start of type"),
            ),
            (
                "class A { Object o = (@X(1) int a) -> { }; int y @A; }",
                (49, "illegal start of type"),
            ),
            (
                "@interface A { int f() default {}; int y @A; }",
                (41, "illegal start of type"),
            ),
        ];
        for (source, (offset, message)) in cases {
            let error = crate::parser::parse(source).map(|_| "parsed");

            assert_eq!(
                error,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned(),
                })),
                "{source}"
            );
        }
    }
}
