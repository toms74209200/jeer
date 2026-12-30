use super::Scan;
use super::annotated::{AnnotatedHead, AnnotatedName, AnnotatedReference, Monkeys};
use super::grammar::{
    Accept, Alt, Cut, Fail, Failure, Grammar, Input, Is, Lexeme, Many, Map, Message, Miss, OneOf,
    Opt, Ran, Rule, Seq,
};
use super::instanceof::{Target, TypeTestTarget};
use super::lambdas::Lambda;
use super::lambdas::SingleLambda;
use super::literals::{Constant, Negative, Signed};
use super::names::{BasicTerm, BasicTermGrammar, NameTerm, Named};
use super::parens::{Cast, Parenthesis, Parenthesized};
use super::selectors::{Head, HeadGrammar, InvocationGrammar, Rest, RestSelectors};
use super::switch::{Switch, SwitchGrammar, Switching};
use crate::lexer::token::{Keyword, Punct, TokenKind};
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
    Lambdas,
    NoLambda,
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

pub(super) type SwitchExpressionGrammar = Cut<Map<SwitchGrammar, fn(Switch) -> Operand>>;

pub(super) const SWITCH_EXPRESSION: SwitchExpressionGrammar =
    Cut(Map(SwitchGrammar(Switching::Expression), |switch| {
        Operand::Headed(Box::new(Head::Switch(Box::new(switch))), Vec::new())
    }));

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
                    Map(Seq(HeadGrammar, RestSelectors), |(head, rest)| {
                        Operand::Headed(Box::new(head), rest)
                    }),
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
            Mode::Lambdas => Alt(
                Map(
                    Seq(SingleLambda, Many(POSTFIX)),
                    |((lambda, rest), postfixes)| FIX((Operand::Lambda(lambda, rest), postfixes)),
                ),
                rest,
            )
            .run(input),
            Mode::NoLambda => rest.run(input),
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
                Seq(Negative, Seq(RestSelectors, Many(POSTFIX))),
                |(signed, (rest, postfixes))| {
                    let negative = match signed {
                        Signed::Negated(minus, literal) => Head::Negative(minus, literal),
                        Signed::Logged(literal) => Head::Literal(Constant::Logged(literal)),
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

pub(super) type StatementOperandGrammar =
    Alt<Map<Seq<AnnotatedHead, Many<OneOf>>, fn((AnnotatedName, Vec<Lexeme>)) -> Operand>, Unary>;

pub(super) const STATEMENT_OPERAND: StatementOperandGrammar = Alt(
    Map(Seq(AnnotatedHead, Many(POSTFIX)), |(head, postfixes)| {
        FIX((Operand::AnnotatedName(Box::new(head)), postfixes))
    }),
    Unary,
);

pub(super) const STATEMENT: Term<Assignment<StatementOperandGrammar, Unary>> =
    Term(Mode::Lambdas, Assignment(STATEMENT_OPERAND, Unary));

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
    use crate::parser::operators::Expression;
    use crate::parser::projection::Tree;
    use crate::parser::{Diagnostic, ParseError};
    use crate::parser::{Parser, Scanned};

    type Case<'c> = (&'c str, Result<&'c str, (usize, &'c str)>);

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
}
