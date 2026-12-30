use std::marker::PhantomData;

use super::blocks::{Block, BlockGrammar};
use super::declarations::{VarargsAnnotations, VariableName, varargs};
use super::deprecation::Deprecation;
use super::grammar::{
    Accept, Alt, COMMA, Check, Cut, DOT, Fail, Failure, Grammar, Here, IDENT_OR_UNDERSCORE, Input,
    Is, Lexeme, Many, Map, Message, Miss, Name, Not, OneOf, Opt, Peek, Proposition, Pushing, Ran,
    Reason, Refuse, Rule, Seq, ThisIdent, Underscore,
};
use super::instanceof::TypeRest;
use super::modifiers::{Modified, Modifiers, OptFinalGrammar};
use super::operators::{Assigned, Expression, Mode};
use super::parens::{Explicitly, Implicitly};
use super::selectors::{Rest, RestSelectors};
use super::types::{
    ArgumentType, Arrayed, BracketsOpt, Dimension, Dimensions, PushedSelection, Refusing,
    Restriction, Selection, TypeOrVoid, shape,
};
use crate::lexer::token::{Keyword, Punct, TokenKind};

#[derive(Clone)]
pub(crate) struct Lambda {
    pub(crate) parameters: Parameters,
    pub(crate) arrow: Lexeme,
    pub(crate) body: Body,
}

#[derive(Clone)]
pub(crate) enum Body {
    Block(Block),
    Expression(Box<Assigned>),
}

pub(super) type Listed<P> = (P, Vec<(Lexeme, P)>);

#[derive(Clone)]
pub(crate) enum Parameters {
    Single(Lexeme),
    Implicit(Enclosed<Listed<Implicit>>),
    Explicit(Box<Declarations>),
}

#[derive(Clone)]
pub(crate) struct Declarations {
    pub(crate) open: Lexeme,
    pub(crate) listed: Option<(Kind, Listed<Explicit>)>,
    pub(crate) close: Lexeme,
}

impl<'a> From<&'a Declarations> for Option<(Kind, &'a Listed<Explicit>)> {
    fn from(declarations: &'a Declarations) -> Self {
        declarations
            .listed
            .as_ref()
            .map(|(kind, listed)| (*kind, listed))
    }
}

#[derive(Clone)]
pub(crate) struct Enclosed<L> {
    pub(crate) open: Lexeme,
    pub(crate) listed: L,
    pub(crate) close: Lexeme,
}

#[derive(Clone)]
pub(crate) struct Implicit {
    pub(crate) name: Option<Lexeme>,
    pub(crate) dimensions: Box<[Dimension]>,
}

#[derive(Clone)]
pub(crate) struct Explicit {
    pub(crate) modifiers: Modifiers,
    pub(crate) declared: TypeOrVoid,
    pub(crate) rest: TypeRest,
    pub(crate) varargs: Option<(VarargsAnnotations, Lexeme)>,
    pub(crate) name: Option<Lexeme>,
    pub(crate) dimensions: Vec<Dimension>,
}

type Position = (usize, Option<usize>);

#[derive(Clone, Copy)]
enum Start {
    Single,
    Implicit,
    Explicit,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Var,
    Explicit,
    Implicit,
}

enum Parameter {
    Kind(Kind),
    VarArray(Position),
}

enum Classified {
    Empty,
    Uniform(Kind),
    Mixed,
    VarArray(Position),
}

enum Declared {
    Var(Arrayed),
    Explicit,
}

#[derive(Clone, Copy)]
enum Requirement {
    Required,
    Optional,
}

const LAX: OneOf = OneOf(&[
    TokenKind::Identifier,
    TokenKind::Keyword(Keyword::Assert),
    TokenKind::Keyword(Keyword::Enum),
]);

const ARROW: Is = Is(Accept::Arrow);

const LEFT_PAREN: Is = Is(Accept::LeftParen);

const RIGHT_PAREN: Is = Is(Accept::RightParen);

type QualifiedName = (Position, ((Lexeme, Vec<(Lexeme, Lexeme)>), Position));

#[derive(Clone, Copy)]
struct ImplicitName;

impl Grammar for ImplicitName {
    type Output = Option<Lexeme>;
    type Failure = Failure;
    #[inline(never)]
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Option<Lexeme>> {
        let name = Cut(Check(
            Seq(Here, Seq(Seq(Name, Many(Seq(DOT, Name))), Here)),
            |((at, _), ((name, rest), (behind, split))): QualifiedName| match (
                name.token.kind,
                rest.as_slice(),
            ) {
                (TokenKind::Keyword(Keyword::This), _) | (_, [_, ..]) => Err(Failure {
                    reason: Reason::Failed(Proposition {
                        message: Message::Expected(Accept::Identifier),
                        rule: Rule::Earlier(at),
                        at: behind,
                        severed: split,
                    }),
                    committed: true,
                }),
                (_, []) => Ok(Some(name)),
            },
        ));
        match input.scan.this {
            ThisIdent::Allowed => Alt(Map(Underscore, Some), name).run(input),
            ThisIdent::Refused => Alt(
                Map(Underscore, Some),
                Alt(
                    Map(Seq(Peek(LAX), name), |((), name)| name),
                    Map(Here, |_| None),
                ),
            )
            .run(input),
        }
    }
}

#[derive(Clone, Copy)]
struct ImplicitParameter;

impl Grammar for ImplicitParameter {
    type Output = Implicit;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Implicit> {
        let (name, rest) = ImplicitName.run(input)?;
        let (dimensions, rest) =
            Refusing(BracketsOpt, Message::IllegalStartOfExpression).run(rest)?;
        Ok((
            Implicit {
                name,
                dimensions: dimensions.into_boxed_slice(),
            },
            rest,
        ))
    }
}

#[derive(Clone, Copy)]
struct ImplicitParameters;

impl Grammar for ImplicitParameters {
    type Output = Parameters;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Parameters> {
        let ((open, ((first, rest), close)), after) = Seq(
            LEFT_PAREN,
            Seq(
                Seq(ImplicitParameter, Many(Seq(COMMA, ImplicitParameter))),
                RIGHT_PAREN,
            ),
        )
        .run(input)?;
        Ok((
            Parameters::Implicit(Enclosed {
                open,
                listed: (first, rest),
                close,
            }),
            after,
        ))
    }
}

#[derive(Clone, Copy)]
struct ParameterName(Requirement);

impl Grammar for ParameterName {
    type Output = Option<Lexeme>;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Option<Lexeme>> {
        let name = VariableName;
        match self.0 {
            Requirement::Required => Alt(Map(Underscore, Some), Map(name, Some)).run(input),
            Requirement::Optional => Alt(
                Map(Underscore, Some),
                Alt(
                    Map(Seq(Peek(LAX), Cut(name)), |((), name)| Some(name)),
                    Map(Here, |_| None),
                ),
            )
            .run(input),
        }
    }
}

fn kind(
    declared: &Declared,
    varargs: Dimensions,
    trailing: Dimensions,
    named: bool,
) -> Option<Kind> {
    match (declared, varargs, trailing, named) {
        (Declared::Var(_), Dimensions::Annotated, _, true)
        | (Declared::Var(_), _, Dimensions::Annotated, true) => Some(Kind::Explicit),
        (Declared::Var(Arrayed::Yes), _, Dimensions::Absent | Dimensions::Plain, _)
        | (
            Declared::Var(Arrayed::No),
            Dimensions::Plain,
            Dimensions::Absent | Dimensions::Plain,
            _,
        )
        | (Declared::Var(Arrayed::No), _, Dimensions::Plain, _) => None,
        (_, _, _, false) => Some(Kind::Implicit),
        (Declared::Var(Arrayed::No), _, Dimensions::Absent, true) => Some(Kind::Var),
        (Declared::Explicit, _, _, true) => Some(Kind::Explicit),
    }
}

#[derive(Clone, Copy)]
struct ExplicitParameter;

impl Grammar for ExplicitParameter {
    type Output = (Explicit, Parameter);
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (Explicit, Parameter)> {
        let deprecation = Deprecation::from(&input);
        let ((modifiers, ((selection, unbracketed), in_type)), rest) =
            Seq(OptFinalGrammar, Pushing(PushedSelection(Mode::Lambdas))).run(input)?;
        let declared = match &selection {
            Selection::Plain(ty) => match ty.restriction() {
                Restriction::Unrestricted => Declared::Explicit,
                Restriction::Var(arrayed, _) => Declared::Var(arrayed),
                Restriction::Restricted(name) => {
                    return Cut(Fail(
                        Message::NotAllowedHere(name.word),
                        Rule::Earlier(name.at),
                        PhantomData,
                    ))
                    .run(rest);
                }
            },
            Selection::Selects(..) => Declared::Explicit,
        };
        let ArgumentType {
            ty,
            rest: type_rest,
        } = selection.into();
        let (varargs, rest) =
            varargs(&ty, unbracketed, in_type, rest).map_err(|failure| Failure {
                committed: true,
                ..failure
            })?;
        let requirement = match (modifiers.modified(), &varargs, deprecation) {
            (Modified::Yes, _, _) | (_, Some(_), _) | (_, _, Deprecation::Deprecated) => {
                Requirement::Required
            }
            (Modified::No, None, Deprecation::Undeprecated) => Requirement::Optional,
        };
        let ((at, name), rest) =
            Seq(Here, ParameterName(requirement))
                .run(rest)
                .map_err(|failure| Failure {
                    committed: true,
                    ..failure
                })?;
        let ((), rest) = match &varargs {
            Some(_) => Map(
                Opt(Refuse::<()>(
                    TokenKind::Punct(Punct::LBracket),
                    Message::VarargsLegacyArray,
                    Rule::Current,
                    PhantomData,
                )),
                |_| (),
            )
            .run(rest),
            None => Ok(((), rest)),
        }?;
        let ((dimensions, next), rest) = Seq(
            Refusing(BracketsOpt, Message::IllegalStartOfExpression),
            Opt(Peek(COMMA)),
        )
        .run(rest)
        .map_err(|failure| Failure {
            committed: true,
            ..failure
        })?;
        if let (Some(_), Some(())) = (&varargs, next) {
            return Err(Failure {
                reason: Reason::Failed(Proposition {
                    message: Message::VarargsNotLast,
                    rule: Rule::Current,
                    at: at.0,
                    severed: at.1,
                }),
                committed: true,
            });
        }
        let parameter = match kind(
            &declared,
            match &varargs {
                None => Dimensions::Absent,
                Some((annotations, _)) => match annotations.as_slice() {
                    [] => Dimensions::Plain,
                    [_, ..] => Dimensions::Annotated,
                },
            },
            shape(&dimensions),
            name.is_some(),
        ) {
            Some(kind) => Parameter::Kind(kind),
            None => Parameter::VarArray(at),
        };
        Ok((
            (
                Explicit {
                    modifiers,
                    declared: ty,
                    rest: type_rest,
                    varargs,
                    name,
                    dimensions,
                },
                parameter,
            ),
            rest,
        ))
    }
}

fn classify(classified: Classified, next: Parameter) -> Classified {
    match (classified, next) {
        (Classified::Empty | Classified::Uniform(_), Parameter::VarArray(at)) => {
            Classified::VarArray(at)
        }
        (Classified::Empty, Parameter::Kind(kind)) => Classified::Uniform(kind),
        (Classified::Uniform(kind), Parameter::Kind(next)) if kind == next => {
            Classified::Uniform(kind)
        }
        (Classified::Uniform(_), Parameter::Kind(_)) => Classified::Mixed,
        (settled @ (Classified::Mixed | Classified::VarArray(_)), _) => settled,
    }
}

#[derive(Clone, Copy)]
struct ExplicitParameters;

impl Grammar for ExplicitParameters {
    type Output = Parameters;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Parameters> {
        let (open, rest) = LEFT_PAREN.run(input)?;
        let (listed, rest) = Opt(Seq(
            Not(TokenKind::Punct(Punct::RParen)),
            Cut(Seq(
                ThisIdent::Refused,
                Seq(ExplicitParameter, Many(Seq(COMMA, ExplicitParameter))),
            )),
        ))
        .run(rest)?;
        let (close, rest) = Cut(Alt(
            RIGHT_PAREN,
            Fail(
                Message::ExpectedCommaParenOrBracket,
                Rule::PreviousEnd,
                PhantomData,
            ),
        ))
        .run(rest)?;
        let (classified, listed) = match listed {
            None => (Classified::Empty, None),
            Some(((), ((), ((first, kind), more)))) => {
                let (classified, more) = more.into_iter().fold(
                    (classify(Classified::Empty, kind), Vec::new()),
                    |(classified, mut more), (comma, (parameter, kind))| {
                        more.push((comma, parameter));
                        (classify(classified, kind), more)
                    },
                );
                (classified, Some((first, more)))
            }
        };
        match classified {
            Classified::Empty => Ok((
                Parameters::Explicit(Box::new(Declarations {
                    open,
                    listed: None,
                    close,
                })),
                rest,
            )),
            Classified::Uniform(kind) => Ok((
                Parameters::Explicit(Box::new(Declarations {
                    open,
                    listed: listed.map(|listed| (kind, listed)),
                    close,
                })),
                rest,
            )),
            Classified::Mixed => Err(Failure {
                reason: Reason::Failed(Proposition {
                    message: Message::InvalidLambdaParameters,
                    rule: Rule::Current,
                    at: open.at,
                    severed: None,
                }),
                committed: true,
            }),
            Classified::VarArray(at) => Err(Failure {
                reason: Reason::Failed(Proposition {
                    message: Message::VarArrayElement,
                    rule: Rule::Current,
                    at: at.0,
                    severed: at.1,
                }),
                committed: true,
            }),
        }
    }
}

#[derive(Clone, Copy)]
struct RecoveredParameter<R>(R);

impl<R: Grammar<Output = Option<Lexeme>, Failure = Failure>> Grammar for RecoveredParameter<R> {
    type Output = Parameter;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Parameter> {
        match ExplicitParameter.run(input) {
            Ok(((_, parameter), rest)) => Ok((parameter, rest)),
            Err(_) => {
                let (name, rest) = self.0.run(input)?;
                Ok((
                    Parameter::Kind(match name {
                        Some(_) => Kind::Explicit,
                        None => Kind::Implicit,
                    }),
                    rest,
                ))
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct RecoveredExplicitParameters<R>(pub(super) R);

impl<R: Grammar<Output = Option<Lexeme>, Failure = Failure> + Copy> Grammar
    for RecoveredExplicitParameters<R>
{
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        let parameter = RecoveredParameter(self.0);
        let ((open, (listed, _)), rest) = Seq(
            LEFT_PAREN,
            Seq(
                Opt(Seq(
                    Not(TokenKind::Punct(Punct::RParen)),
                    Seq(parameter, Many(Seq(COMMA, parameter))),
                )),
                Opt(RIGHT_PAREN),
            ),
        )
        .run(input)?;
        let classified = listed.map_or(Classified::Empty, |((), (first, more))| {
            more.into_iter().fold(
                classify(Classified::Empty, first),
                |classified, (_, next)| classify(classified, next),
            )
        });
        let logged = |message, (at, split): Position| Failure {
            reason: Reason::Logged(Proposition {
                message,
                rule: Rule::Current,
                at,
                severed: split,
            }),
            committed: true,
        };
        match classified {
            Classified::Empty | Classified::Uniform(_) => Ok(((), rest)),
            Classified::Mixed => Err(logged(Message::InvalidLambdaParameters, (open.at, None))),
            Classified::VarArray(at) => Err(logged(Message::VarArrayElement, at)),
        }
    }
}

type BodyGrammar = Alt<
    Map<Seq<Peek<Is>, BlockGrammar>, fn(((), Block)) -> Body>,
    Map<Expression, fn(Assigned) -> Body>,
>;

const BODY: BodyGrammar = Alt(
    Map(
        Seq(Peek(super::grammar::LEFT_BRACE), BlockGrammar),
        |((), block)| Body::Block(block),
    ),
    Map(Expression, |expression| {
        Body::Expression(Box::new(expression))
    }),
);

#[derive(Clone, Copy)]
pub(super) struct LambdaTerm(Start);

impl From<Explicitly> for LambdaTerm {
    fn from(_: Explicitly) -> Self {
        LambdaTerm(Start::Explicit)
    }
}

impl From<Implicitly> for LambdaTerm {
    fn from(_: Implicitly) -> Self {
        LambdaTerm(Start::Implicit)
    }
}

#[derive(Clone, Copy)]
pub(super) struct SingleLambda;

impl Grammar for SingleLambda {
    type Output = (Box<Lambda>, Vec<Rest>);
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (Box<Lambda>, Vec<Rest>), Miss> {
        match (
            input.current().map(|lexeme| lexeme.token.kind),
            input.scan.pending(input.pos, input.severed),
        ) {
            (
                Some(
                    TokenKind::Identifier
                    | TokenKind::Keyword(Keyword::Underscore | Keyword::Assert | Keyword::Enum),
                ),
                None,
            ) => match input
                .scan
                .scanned
                .lexeme(input.pos + 1)
                .map(|lexeme| lexeme.token.kind)
            {
                Some(TokenKind::Punct(Punct::Arrow)) => {
                    LambdaTerm(Start::Single).run(input).map_err(|failure| {
                        Miss::Failed(Failure {
                            committed: true,
                            ..failure
                        })
                    })
                }
                Some(_) | None => Err(Miss::Declined),
            },
            _ => Err(Miss::Declined),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct LambdaHead(pub(super) LambdaTerm);

impl Grammar for LambdaHead {
    type Output = (Parameters, Lexeme);
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (Parameters, Lexeme)> {
        let (parameters, rest) = match self.0.0 {
            Start::Single => Map(IDENT_OR_UNDERSCORE, Parameters::Single).run(input),
            Start::Implicit => ImplicitParameters.run(input),
            Start::Explicit => ExplicitParameters.run(input),
        }?;
        let (arrow, rest) = ARROW.run(rest).map_err(|failure| Failure {
            committed: true,
            ..failure
        })?;
        Ok(((parameters, arrow), rest))
    }
}

impl Grammar for LambdaTerm {
    type Output = (Box<Lambda>, Vec<Rest>);
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (Box<Lambda>, Vec<Rest>)> {
        let (head, rest) = LambdaHead(*self).run(input)?;
        let (body, rest) = BODY.run(rest).map_err(|failure| Failure {
            committed: true,
            ..failure
        })?;
        let lambda = Box::new(Lambda {
            parameters: head.0,
            arrow: head.1,
            body,
        });
        let (selectors, rest) = RestSelectors.run(rest).map_err(|failure| Failure {
            committed: true,
            ..failure
        })?;
        let bracketed = match &lambda.parameters {
            Parameters::Implicit(Enclosed {
                listed: (first, others),
                ..
            }) => std::iter::once(first)
                .chain(others.iter().map(|(_, parameter)| parameter))
                .find_map(|parameter| parameter.dimensions.first()),
            Parameters::Single(_) | Parameters::Explicit(_) => None,
        };
        match bracketed {
            None => Ok(((lambda, selectors), rest)),
            Some(Dimension { open, .. }) => Err(Failure {
                reason: Reason::Failed(Proposition {
                    message: Message::Expected(Accept::RightParen),
                    rule: Rule::PreviousEnd,
                    at: open.at,
                    severed: None,
                }),
                committed: true,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ExplicitParameter, LambdaTerm, Start};
    use crate::lexer::token::{Punct, TokenKind};
    use crate::parser::declarations::VarargsAnnotations;
    use crate::parser::grammar::{
        Accept, Failure, Grammar, Input, Message, Proposition, Reason, Rule,
    };
    use crate::parser::literals::Overflow;
    use crate::parser::operators::{Expression, NO_LAMBDA};
    use crate::parser::projection::Tree;
    use crate::parser::syntax::Element;
    use crate::parser::{Diagnostic, ParseError, Parser, Scanned};

    type Shown = Result<String, ParseError>;

    type Case<'c> = (&'c str, Result<&'c str, (usize, &'c str)>);

    #[test]
    fn when_expression_with_each_lambda_form_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 85] = [
            (
                "(int a, /** @deprecated */ int) -> 1",
                Err((30, "<identifier> expected")),
            ),
            (
                "(int a, int) -> 1",
                Err((0, "invalid lambda parameter declaration (...)")),
            ),
            (
                "(int a, /** @deprecated */ b) -> 1",
                Err((28, "<identifier> expected")),
            ),
            (
                "(int a, b) -> 1",
                Err((0, "invalid lambda parameter declaration (...)")),
            ),
            (
                "(/** @deprecated */ int a, b) -> 1",
                Err((0, "invalid lambda parameter declaration (...)")),
            ),
            (
                "(/** @deprecated */ A<B>, C c) -> 1",
                Err((24, "<identifier> expected")),
            ),
            (
                "(A<B>, C c) -> 1",
                Err((0, "invalid lambda parameter declaration (...)")),
            ),
            (
                "(int a, /** @deprecated */ int b) -> 1",
                Ok(
                    "(Lambda (LambdaParameters (FormalParameter (Modifiers) (PrimitiveType)) (FormalParameter (Modifiers) (PrimitiveType))) (Literal))",
                ),
            ),
            (
                "x -> switch (a) { default -> 1; }.g()",
                Ok(
                    "(MethodCall (Lambda (LambdaParameters) (SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal)))))) (Arguments))",
                ),
            ),
            (
                "(x) -> switch (a) { default -> 1; }[0]",
                Ok(
                    "(ArrayAccess (Lambda (LambdaParameters) (SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal)))))) (Literal))",
                ),
            ),
            (
                "() -> switch (a) { default -> 1; }::g",
                Ok(
                    "(MethodReference (Lambda (LambdaParameters) (SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal)))))))",
                ),
            ),
            (
                "x -> switch (a) { default -> 1; }++",
                Ok(
                    "(Postfix (Lambda (LambdaParameters) (SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal)))))))",
                ),
            ),
            (
                "(x) -> switch (a) { default -> 1; }--",
                Ok(
                    "(Postfix (Lambda (LambdaParameters) (SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal)))))))",
                ),
            ),
            (
                "() -> switch (a) { default -> 1; }.g++",
                Ok(
                    "(Postfix (FieldAccess (Lambda (LambdaParameters) (SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal))))))))",
                ),
            ),
            (
                "x -> y -> switch (a) { default -> 1; }.g()",
                Ok(
                    "(Lambda (LambdaParameters) (MethodCall (Lambda (LambdaParameters) (SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal)))))) (Arguments)))",
                ),
            ),
            (
                "x -> switch (a) { default -> 1; } + 1",
                Ok(
                    "(Lambda (LambdaParameters) (Binary (SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal))))) (Literal)))",
                ),
            ),
            ("x -> y", Ok("(Lambda (LambdaParameters) (Name))")),
            ("_ -> 1", Ok("(Lambda (LambdaParameters) (Literal))")),
            ("(a, b) -> a", Ok("(Lambda (LambdaParameters) (Name))")),
            ("(_, b) -> {}", Ok("(Lambda (LambdaParameters) (Block))")),
            ("() -> {}", Ok("(Lambda (LambdaParameters) (Block))")),
            (
                "(int a, String b) -> a",
                Ok(
                    "(Lambda (LambdaParameters (FormalParameter (Modifiers) (PrimitiveType)) (FormalParameter (Modifiers) (ClassType))) (Name))",
                ),
            ),
            (
                "(var a, var b) -> a",
                Ok(
                    "(Lambda (LambdaParameters (FormalParameter (Modifiers) (ClassType)) (FormalParameter (Modifiers) (ClassType))) (Name))",
                ),
            ),
            (
                "(final int a) -> a",
                Ok(
                    "(Lambda (LambdaParameters (FormalParameter (Modifiers) (PrimitiveType))) (Name))",
                ),
            ),
            (
                "(int... a) -> a",
                Ok(
                    "(Lambda (LambdaParameters (FormalParameter (Modifiers) (PrimitiveType))) (Name))",
                ),
            ),
            (
                "(String @A ... a) -> a",
                Ok(
                    "(Lambda (LambdaParameters (FormalParameter (Modifiers) (ClassType) (Annotation (QualifiedName)))) (Name))",
                ),
            ),
            (
                "(var @A ... a) -> a",
                Ok(
                    "(Lambda (LambdaParameters (FormalParameter (Modifiers) (ClassType) (Annotation (QualifiedName)))) (Name))",
                ),
            ),
            (
                "(int a, var @A ... b) -> a",
                Ok(
                    "(Lambda (LambdaParameters (FormalParameter (Modifiers) (PrimitiveType)) (FormalParameter (Modifiers) (ClassType) (Annotation (QualifiedName)))) (Name))",
                ),
            ),
            (
                "(var a, var @A ... b) -> a",
                Err((0, "invalid lambda parameter declaration (...)")),
            ),
            (
                "(var[] @A ... a) -> a",
                Ok(
                    "(Lambda (LambdaParameters (FormalParameter (Modifiers) (ArrayType (ClassType) (Dimension)) (Annotation (QualifiedName)))) (Name))",
                ),
            ),
            (
                "(var ... a) -> a",
                Err((9, "'var' is not allowed as an element type of an array")),
            ),
            (
                "(int a[]) -> a",
                Ok(
                    "(Lambda (LambdaParameters (FormalParameter (Modifiers) (PrimitiveType) (Dimension))) (Name))",
                ),
            ),
            (
                "a > x -> y",
                Ok("(Binary (Name) (Lambda (LambdaParameters) (Name)))"),
            ),
            ("-x -> y", Ok("(Unary (Lambda (LambdaParameters) (Name)))")),
            (
                "x -> y = z",
                Ok("(Lambda (LambdaParameters) (Assignment (Name) (Name)))"),
            ),
            (
                "x -> (a) -> b",
                Ok("(Lambda (LambdaParameters) (Lambda (LambdaParameters) (Name)))"),
            ),
            (
                "(int a, b) -> a",
                Err((0, "invalid lambda parameter declaration (...)")),
            ),
            (
                "(var a, int b) -> a",
                Err((0, "invalid lambda parameter declaration (...)")),
            ),
            (
                "(var[] a) -> a",
                Err((7, "'var' is not allowed as an element type of an array")),
            ),
            (
                "(var a[]) -> a",
                Err((5, "'var' is not allowed as an element type of an array")),
            ),
            (
                "(int... a, int b) -> a",
                Err((8, "varargs parameter must be the last parameter")),
            ),
            (
                "(A b.this) -> 1",
                Err((
                    5,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            ("(A b.C[]) -> 1", Err((6, "',', ')', or '[' expected"))),
            (
                "(final A this) -> 1",
                Err((
                    9,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "(A enum.b) -> 1",
                Err((
                    3,
                    "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
                )),
            ),
            ("(A _.b) -> 1", Err((4, "',', ')', or '[' expected"))),
            (
                "(int _[]) -> 1",
                Err((
                    5,
                    "the underscore keyword '_' is not allowed to be followed by brackets",
                )),
            ),
            (
                "(final int _[]) -> 1",
                Err((
                    11,
                    "the underscore keyword '_' is not allowed to be followed by brackets",
                )),
            ),
            (
                "(_[], a) -> 1",
                Err((
                    1,
                    "the underscore keyword '_' is not allowed to be followed by brackets",
                )),
            ),
            (
                "(A... this) -> 1",
                Err((
                    6,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            ("(A... b.C[]) -> 1", Err((9, "',', ')', or '[' expected"))),
            ("(A b.int) -> 1", Err((5, "<identifier> expected"))),
            ("(B...) -> 1", Err((5, "<identifier> expected"))),
            (
                "(int... a[]) -> 1",
                Err((
                    9,
                    "legacy array notation not allowed on variable-arity parameter",
                )),
            ),
            (
                "x -> {}.toString()",
                Ok("(MethodCall (Lambda (LambdaParameters) (Block)) (Arguments))"),
            ),
            ("x -> {}.;", Err((8, "<identifier> expected"))),
            (
                "x -> {}[0]",
                Ok("(ArrayAccess (Lambda (LambdaParameters) (Block)) (Literal))"),
            ),
            (
                "x -> {}::m",
                Ok("(MethodReference (Lambda (LambdaParameters) (Block)))"),
            ),
            (
                "(int x) -> {}.toString()",
                Ok(
                    "(MethodCall (Lambda (LambdaParameters (FormalParameter (Modifiers) (PrimitiveType))) (Block)) (Arguments))",
                ),
            ),
            ("(final int) -> 1", Err((10, "<identifier> expected"))),
            ("(a @A x) -> 1", Err((3, "illegal start of expression"))),
            (
                "(int a, String @A b) -> 1",
                Err((15, "illegal start of type")),
            ),
            ("(a.b) -> 1", Err((1, "<identifier> expected"))),
            (
                "assert -> 1",
                Err((
                    0,
                    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
                )),
            ),
            ("(int a) 1", Err((7, "-> expected"))),
            ("x -> ", Err((5, "reached end of file while parsing"))),
            ("(record a) -> 1", Err((1, "'record' is not allowed here"))),
            (
                "(int.x a) -> {}",
                Ok("(Lambda (LambdaParameters (FormalParameter (Modifiers) (ClassType))) (Block))"),
            ),
            (
                "(int.x[] a) -> {}",
                Ok(
                    "(Lambda (LambdaParameters (FormalParameter (Modifiers) (ArrayType (ClassType) (Dimension)))) (Block))",
                ),
            ),
            (
                "(int.x.y a) -> {}",
                Ok(
                    "(Lambda (LambdaParameters (FormalParameter (Modifiers) (ClassType (ClassType)))) (Block))",
                ),
            ),
            (
                "(int.x<T> a) -> {}",
                Ok(
                    "(Lambda (LambdaParameters (FormalParameter (Modifiers) (ClassType (TypeArguments (ClassType))))) (Block))",
                ),
            ),
            (
                "(int[].x a) -> {}",
                Ok(
                    "(Lambda (LambdaParameters (FormalParameter (Modifiers) (ClassType (ArrayType (PrimitiveType) (Dimension))))) (Block))",
                ),
            ),
            (
                "(A[].x a) -> {}",
                Ok(
                    "(Lambda (LambdaParameters (FormalParameter (Modifiers) (ClassType (ArrayType (ClassType) (Dimension))))) (Block))",
                ),
            ),
            (
                "(int.x... a) -> {}",
                Ok("(Lambda (LambdaParameters (FormalParameter (Modifiers) (ClassType))) (Block))"),
            ),
            (
                "(int[].x... a) -> {}",
                Ok(
                    "(Lambda (LambdaParameters (FormalParameter (Modifiers) (ClassType (ArrayType (PrimitiveType) (Dimension))))) (Block))",
                ),
            ),
            (
                "(int.x a[]) -> {}",
                Ok(
                    "(Lambda (LambdaParameters (FormalParameter (Modifiers) (ClassType) (Dimension))) (Block))",
                ),
            ),
            (
                "(@B int.x a) -> {}",
                Ok(
                    "(Lambda (LambdaParameters (FormalParameter (Modifiers (Annotation (QualifiedName))) (ClassType))) (Block))",
                ),
            ),
            (
                "(int.@B x a) -> {}",
                Ok(
                    "(Lambda (LambdaParameters (FormalParameter (Modifiers) (ClassType (Annotation (QualifiedName))))) (Block))",
                ),
            ),
            (
                "(final int.x a) -> {}",
                Ok("(Lambda (LambdaParameters (FormalParameter (Modifiers) (ClassType))) (Block))"),
            ),
            (
                "(int.x a, int b) -> {}",
                Ok(
                    "(Lambda (LambdaParameters (FormalParameter (Modifiers) (ClassType)) (FormalParameter (Modifiers) (PrimitiveType))) (Block))",
                ),
            ),
            (
                "(int.x @B ... a) -> {}",
                Ok(
                    "(Lambda (LambdaParameters (FormalParameter (Modifiers) (ClassType) (Annotation (QualifiedName)))) (Block))",
                ),
            ),
            ("(void.x a) -> {}", Err((5, "',', ')', or '[' expected"))),
            ("(int a @B) -> {}", Err((7, "illegal start of expression"))),
            ("(int a @B [1]) -> {}", Err((11, "']' expected"))),
            (
                "(List<@A(new int[] @B {}) String> y) -> 1",
                Err((19, "illegal start of type")),
            ),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let result: Shown = parser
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
    fn when_case_constant_with_a_name_before_an_arrow_then_returns_the_term_before_the_arrow() {
        let cases: [(&str, &str); 6] = [
            ("a ? b : c -> 1", "(Conditional (Name) (Name) (Name))"),
            ("a + b -> 1", "(Binary (Name) (Name))"),
            ("b -> 1", "(Name)"),
            ("a = b -> 1", "(Assignment (Name) (Name))"),
            ("a += b -> 1", "(Assignment (Name) (Name))"),
            (
                "a = b ? c : d -> 1",
                "(Assignment (Name) (Conditional (Name) (Name) (Name)))",
            ),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let read: Shown = parser
                .read(NO_LAMBDA)
                .map(|read| {
                    let tree = Tree::from(read);
                    Element::Node(parser.weave(tree))
                })
                .map(|element| match element {
                    Element::Node(node) => node.to_string(),
                    Element::Token(_) => String::new(),
                });
            let result = read.map(|tree| (tree, parser.kind(0)));

            assert_eq!(
                result,
                Ok((expected.to_owned(), TokenKind::Punct(Punct::Arrow))),
                "{source}"
            );
        }
    }

    #[test]
    fn when_explicit_parameter_with_pushed_back_annotations_then_returns_javac_s_varargs_annotations()
     {
        let cases = [
            (
                "List<@A(new int[] @B {}) String> ... y",
                ("pushed back", vec!["@B"]),
            ),
            ("String @A(new int[] @B {}) ... y", ("written", vec!["@A"])),
            (
                "java.lang.@A(new int[] @B {}) String ... y",
                ("written", vec![]),
            ),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let input = Input {
                scan: Parser::from(&scanned).scan,
                pos: 0,
                severed: None,
                overflow: Overflow::Failing,
            };

            let Ok(((parameter, _), _)) = ExplicitParameter.run(input) else {
                panic!("the parameter reads as an explicit parameter: {source}");
            };

            let Some((annotations, _)) = &parameter.varargs else {
                panic!("the parameter reads as varargs: {source}");
            };
            let (placed, read) = match annotations {
                VarargsAnnotations::Written(read) => ("written", read),
                VarargsAnnotations::PushedBack(read) => ("pushed back", read),
            };
            let names: Vec<&str> = read
                .iter()
                .map(|annotation| {
                    let last = annotation
                        .name
                        .rest
                        .last()
                        .map_or(annotation.name.first, |(_, name)| *name);
                    &source[annotation.at.token.start..last.token.end]
                })
                .collect();
            assert_eq!((placed, names), expected, "{source}");
        }
    }

    #[test]
    fn when_lambda_term_with_a_failure_behind_its_parenthesis_then_returns_it_committed() {
        let cases = [
            (
                Start::Explicit,
                "(int a",
                (Message::ExpectedCommaParenOrBracket, 3),
            ),
            (
                Start::Explicit,
                "(int a, int b ;",
                (Message::ExpectedCommaParenOrBracket, 6),
            ),
            (
                Start::Implicit,
                "(a [], b) -> 1",
                (Message::Expected(Accept::RightParen), 2),
            ),
            (
                Start::Implicit,
                "(a, b @X [] @Y [], c [], d) -> 1",
                (Message::Expected(Accept::RightParen), 6),
            ),
        ];
        for (start, source, (message, at)) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let input = Input {
                scan: Parser::from(&scanned).scan,
                pos: 0,
                severed: None,
                overflow: Overflow::Failing,
            };

            let result = LambdaTerm(start).run(input).map(|_| ());

            assert_eq!(
                result,
                Err(Failure {
                    reason: Reason::Failed(Proposition {
                        message,
                        rule: Rule::PreviousEnd,
                        at,
                        severed: None,
                    }),
                    committed: true,
                }),
                "{source}"
            );
        }
    }
}
