use std::marker::PhantomData;

use super::declarations::Finality;
use super::grammar::{
    Accept, Ahead, Alt, Bridge, Bridged, Check, DOT, Fail, Failure, Grammar, Here, Input, Is,
    LEFT_BRACKET, Legacy, Lexeme, Many, Map, Message, Miss, Name, Not, OneOf, Opt, Peek,
    Proposition, Ran, Reason, Rule, Seq, Woven,
};
use super::lambdas::Lambda;
use super::lambdas::SingleLambda;
use super::names::{BasicTerm, BasicTermGrammar, NameTerm, Named};
use super::parens::{Cast, Parenthesis, Parenthesized};
use super::projection::Term;
use super::selectors::{QUALIFIED, Rest};
use super::statements::PatternPosition;
use super::syntax::{Element, Node};
use super::types::{
    ANNOTATIONS, AnnotationsGrammar, TYPE_OR_VOID, TypeGrammar, TypeOrVoid, TypeOrVoidGrammar,
    UNRESTRICTED_TYPE_OR_VOID, Unrestricted, UnrestrictedGrammar,
};
use super::{Parsed, Parser};
use crate::lexer::token::Token;
use crate::lexer::token::{Keyword, Punct, TokenKind};

impl Parser<'_> {
    pub(super) fn expression(&mut self) -> Parsed {
        let read = self.read(Expression)?;
        Ok(Element::Node(self.term(Term::from(read))))
    }

    pub(super) fn annotated_assignment(&mut self) -> Parsed {
        let read = self.read(Assignment(ANNOTATED_OPERAND, UNARY))?;
        Ok(Element::Node(self.term(Term::from(read))))
    }

    pub(super) fn conditional(&mut self) -> Parsed {
        let read = self.read(Conditional(UNARY, UNARY))?;
        Ok(Element::Node(self.term(Term::from(read))))
    }

    pub(super) fn case_constant(&mut self) -> Parsed {
        let read = self.read(Assignment(NO_LAMBDA_UNARY, NO_LAMBDA_UNARY))?;
        Ok(Element::Node(self.term(Term::from(read))))
    }

    pub(super) fn guard(&mut self) -> Parsed {
        let read = self.read(Assignment(NO_LAMBDA_UNARY, NO_LAMBDA_UNARY))?;
        Ok(Element::Node(self.term(Term::from(read))))
    }

    pub(super) fn operand(&mut self) -> Parsed {
        let read = self.read(UNARY)?;
        Ok(Element::Node(self.term(Term::from(read))))
    }
}

pub(super) enum Operand {
    Leaf(Bridged<Node>),
    Lambda(Box<Lambda>, Vec<Rest>),
    Cast(Box<Cast>),
    Named(Box<Named>),
    Basic(Box<BasicTerm>),
    Parenthesized(Box<Parenthesized>, Vec<Rest>),
    Prefix(Lexeme, Box<Operand>),
    Postfix(Box<Operand>, Lexeme),
}

pub(super) enum Target {
    Pattern(Woven),
    Type(Woven, Box<Unrestricted<TypeOrVoid>>),
}

pub(super) enum Operation {
    Operand(Operand),
    Binary(Box<Operation>, Lexeme, Box<Operation>),
    TypeTest(Box<Operation>, Lexeme, Target),
}

pub(super) struct Branches {
    pub(super) question: Lexeme,
    pub(super) then: Box<Assigned>,
    pub(super) colon: Lexeme,
    pub(super) otherwise: Box<Conditioned>,
}

pub(super) struct Conditioned {
    pub(super) condition: Operation,
    pub(super) branches: Option<Branches>,
}

pub(super) struct Assigned {
    pub(super) target: Conditioned,
    pub(super) value: Option<(Lexeme, Box<Assigned>)>,
}

pub(super) enum Stepped {
    Binary((Lexeme, u8), Operand),
    TypeTest(Lexeme, Target),
}

type Read = (Lexeme, (Assigned, (Lexeme, Conditioned)));

type Position = (usize, Option<Token>);

struct Pending {
    left: Operation,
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

const INSTANCEOF_PRECEDENCE: u8 = 7;

#[derive(Clone, Copy)]
struct Operator;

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
                    split: None,
                    ..input
                },
            )),
            None => Err(Miss::Declined),
        }
    }
}

const PREFIX: OneOf = OneOf(&[
    TokenKind::Punct(Punct::Plus),
    TokenKind::Punct(Punct::Minus),
    TokenKind::Punct(Punct::PlusPlus),
    TokenKind::Punct(Punct::MinusMinus),
    TokenKind::Punct(Punct::Bang),
    TokenKind::Punct(Punct::Tilde),
]);

const POSTFIX: OneOf = OneOf(&[
    TokenKind::Punct(Punct::PlusPlus),
    TokenKind::Punct(Punct::MinusMinus),
]);

const ASSIGN: OneOf = OneOf(&[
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

const INSTANCEOF: OneOf = OneOf(&[TokenKind::Keyword(Keyword::Instanceof)]);

const QUESTION: OneOf = OneOf(&[TokenKind::Punct(Punct::Question)]);

const COLON: Is = Is(Accept::Colon);

const PATTERN_NEXT: OneOf = OneOf(&[
    TokenKind::Identifier,
    TokenKind::Keyword(Keyword::Underscore),
    TokenKind::Punct(Punct::LParen),
]);

const PATTERN: Legacy = Legacy(|parser| parser.pattern(PatternPosition::Top));

type LeafGrammar = Map<Bridge<Node>, fn(Bridged<Node>) -> Operand>;

const ANNOTATED_TERM: LeafGrammar = Map(
    Bridge(|parser| {
        let mut children = Vec::new();
        parser.name(&mut children)?;
        let head = parser.annotated_head(children)?;
        parser.select(head, QUALIFIED)
    }),
    Operand::Leaf,
);

type Fixed = (Vec<Lexeme>, (Operand, Vec<Lexeme>));

const FIX: fn(Fixed) -> Operand = |(prefixes, (leaf, postfixes))| {
    let postfixed = postfixes.into_iter().fold(leaf, |operand, operator| {
        Operand::Postfix(Box::new(operand), operator)
    });
    prefixes
        .into_iter()
        .rev()
        .fold(postfixed, |operand, operator| {
            Operand::Prefix(operator, Box::new(operand))
        })
};

#[derive(Clone, Copy)]
pub(super) enum Mode {
    Lambdas,
    NoLambda,
}

#[derive(Clone, Copy)]
struct Term3(Mode);

impl Grammar for Term3 {
    type Output = Operand;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Operand> {
        let rest = Alt(
            Parenthesis(self.0),
            Alt(
                Map(NameTerm(self.0), |named| Operand::Named(Box::new(named))),
                Alt(
                    Map(BasicTermGrammar(self.0), |basic| {
                        Operand::Basic(Box::new(basic))
                    }),
                    Map(Bridge(|parser| parser.primary()), Operand::Leaf),
                ),
            ),
        );
        match self.0 {
            Mode::Lambdas => Alt(
                Map(SingleLambda, |(lambda, rest)| Operand::Lambda(lambda, rest)),
                rest,
            )
            .run(input),
            Mode::NoLambda => rest.run(input),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Unary(pub(super) Mode);

impl Grammar for Unary {
    type Output = Operand;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Operand> {
        Map(Seq(Many(PREFIX), Seq(Term3(self.0), Many(POSTFIX))), FIX).run(input)
    }
}

pub(super) const UNARY: Unary = Unary(Mode::Lambdas);

const NO_LAMBDA_UNARY: Unary = Unary(Mode::NoLambda);

type AnnotatedOperandGrammar =
    Map<Seq<LeafGrammar, Many<OneOf>>, fn((Operand, Vec<Lexeme>)) -> Operand>;

const ANNOTATED_OPERAND: AnnotatedOperandGrammar =
    Map(Seq(ANNOTATED_TERM, Many(POSTFIX)), |(leaf, postfixes)| {
        FIX((Vec::new(), (leaf, postfixes)))
    });

type SelectedGrammar = Alt<Seq<Ahead<Is, OneOf>, Fail<Lexeme>>, Seq<Ahead<Is, Not>, Name>>;

const SELECTED: SelectedGrammar = Alt(
    Seq(
        Ahead(DOT, OneOf(&[TokenKind::Punct(Punct::Lt)])),
        Fail(Message::IllegalStartOfType, Rule::Current, PhantomData),
    ),
    Seq(Ahead(DOT, Not(TokenKind::Identifier)), Name),
);

type BracketedGrammar = Seq<Ahead<AnnotationsGrammar, OneOf>, Seq<Is, Fail<()>>>;

const BRACKETED: BracketedGrammar = Seq(
    Ahead(ANNOTATIONS, OPEN_BRACKET),
    Seq(
        LEFT_BRACKET,
        Fail(
            Message::Expected(Accept::RightBracket),
            Rule::PreviousEnd,
            PhantomData,
        ),
    ),
);

const VOID: OneOf = OneOf(&[TokenKind::Keyword(Keyword::Void)]);

const OPEN_BRACKET: OneOf = OneOf(&[TokenKind::Punct(Punct::LBracket)]);

type Modifiers = (Finality, Element);

type Typed = (
    Bridged<Modifiers>,
    (Position, (Unrestricted<TypeOrVoid>, Tail)),
);

type Tail = (Option<(Lexeme, Lexeme)>, Option<(Vec<Woven>, (Lexeme, ()))>);

type TargetGrammar = Alt<
    Map<
        Seq<Peek<Ahead<Seq<Legacy, TypeOrVoidGrammar<TypeGrammar>>, OneOf>>, Legacy>,
        fn(((), Woven)) -> Target,
    >,
    Check<
        Seq<
            Bridge<Modifiers>,
            Seq<
                Here,
                Alt<
                    Map<
                        Seq<
                            Peek<OneOf>,
                            UnrestrictedGrammar<TypeOrVoidGrammar<TypeGrammar>, TypeOrVoid>,
                        >,
                        fn(((), Unrestricted<TypeOrVoid>)) -> (Unrestricted<TypeOrVoid>, Tail),
                    >,
                    Seq<
                        UnrestrictedGrammar<TypeOrVoidGrammar<TypeGrammar>, TypeOrVoid>,
                        Seq<Opt<SelectedGrammar>, Opt<BracketedGrammar>>,
                    >,
                >,
            >,
        >,
        fn(Typed) -> Result<Target, Failure>,
    >,
>;

const TARGET: TargetGrammar = Alt(
    Map(
        Seq(
            Peek(Ahead(
                Seq(
                    Legacy(|parser| parser.modifiers_node().map(|(_, node)| node)),
                    TYPE_OR_VOID,
                ),
                PATTERN_NEXT,
            )),
            PATTERN,
        ),
        |((), pattern)| Target::Pattern(pattern),
    ),
    Check(
        Seq(
            Bridge(|parser| parser.type_test_modifiers()),
            Seq(
                Here,
                Alt(
                    Map(Seq(Peek(VOID), UNRESTRICTED_TYPE_OR_VOID), |((), ty)| {
                        (ty, (None, None))
                    }),
                    Seq(
                        UNRESTRICTED_TYPE_OR_VOID,
                        Seq(Opt(SELECTED), Opt(BRACKETED)),
                    ),
                ),
            ),
        ),
        |(modifiers, ((at, split), (ty, _)))| match modifiers.value.0 {
            Finality::Final => Err(Failure {
                reason: Reason::Failed(Proposition {
                    message: Message::ModifierNotAllowed("final"),
                    rule: Rule::Current,
                    at,
                    split,
                }),
                committed: true,
            }),
            Finality::NotFinal => Ok(Target::Type(
                Woven {
                    element: modifiers.value.1,
                    start: modifiers.start,
                    end: modifiers.end,
                },
                Box::new(ty),
            )),
        },
    ),
);

#[derive(Clone, Copy)]
struct Step<M>(M);

impl<M: Grammar<Output = Operand, Failure = Failure> + Clone> Grammar for Step<M> {
    type Output = Stepped;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Stepped, Miss> {
        Alt(
            Map(Seq(INSTANCEOF, TARGET), |(keyword, target)| {
                Stepped::TypeTest(keyword, target)
            }),
            Map(Seq(Operator, self.0.clone()), |(operator, operand)| {
                Stepped::Binary(operator, operand)
            }),
        )
        .run(input)
    }
}

fn reduce(current: Operation, mut pending: Vec<Pending>, floor: u8) -> (Operation, Vec<Pending>) {
    match pending.pop_if(|top| top.precedence >= floor) {
        Some(top) => reduce(
            Operation::Binary(Box::new(top.left), top.operator, Box::new(current)),
            pending,
            floor,
        ),
        None => (current, pending),
    }
}

fn resolve((first, steps): (Operand, Vec<Stepped>)) -> Operation {
    let (current, pending) = steps.into_iter().fold(
        (Operation::Operand(first), Vec::new()),
        |(current, pending), step| match step {
            Stepped::TypeTest(keyword, target) => {
                let (current, pending) = reduce(current, pending, INSTANCEOF_PRECEDENCE);
                (
                    Operation::TypeTest(Box::new(current), keyword, target),
                    pending,
                )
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
                (Operation::Operand(operand), pending)
            }
        },
    );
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
        Map(Seq(self.0.clone(), Many(Step(self.1.clone()))), resolve).run(input)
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
        Assignment(UNARY, UNARY).run(input)
    }
}

#[cfg(test)]
mod tests {
    use crate::parser::syntax::Element;
    use crate::parser::{Parser, Scanned};

    type Case<'c> = (&'c str, Result<&'c str, (usize, &'c str)>);

    #[test]
    fn when_expression_with_each_operator_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 47] = [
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

            let result = parser.expression().map(|element| match element {
                Element::Node(node) => node.to_string(),
                Element::Token(_) => String::new(),
            });

            assert_eq!(
                result.map_err(|error| (error.offset, error.message)),
                expected
                    .map(str::to_owned)
                    .map_err(|(offset, message)| (offset, message.to_owned())),
                "{source}"
            );
        }
    }
}
