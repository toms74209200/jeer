use std::marker::PhantomData;

use super::blocks::{Block, BlockGrammar, LAX_IDENTIFIER};
use super::declarations::{
    DimensionsOrQualifier, QualifiedParameter, Qualifier, VarargsAnnotations, VariableName, varargs,
};
use super::deprecation::Deprecation;
use super::grammar::{
    Accept, Ahead, Alt, COMMA, Check, Cut, DOT, Fail, Failure, Grammar, Here, IDENT_OR_UNDERSCORE,
    Input, Is, Lexeme, Many, Map, Message, Miss, Name, Not, OneOf, Opt, Peek, Proposition, Pushing,
    Ran, Reason, Refuse, Route, Rule, Seq, ThisIdent, Underscore,
};
use super::instanceof::TypeRest;
use super::modifiers::{Modified, Modifiers, OptFinalGrammar};
use super::operators::{Assigned, Expression, FIX, Mode, Operand, POSTFIX, SelectExpression, Term};
use super::parens::{Analyzed, Explicitly, Implicitly, Parens};
use super::selectors::{Place, Rest, RestSelectors, StartSelectors};
use super::types::{
    ArgumentType, Arrayed, DIMENSIONS, Dimension, Dimensions, PushedSelection, Restriction,
    Selection, TypeOrVoid, shape,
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
    pub(crate) dimensions: DimensionsOrQualifier,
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
    VarArray(usize),
}

enum Classified {
    Empty,
    Uniform(Kind),
    Mixed,
    VarArray(usize),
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
        let (dimensions, rest) = DIMENSIONS.run(rest)?;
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
    type Output = (Option<Box<Qualifier>>, Option<Lexeme>);
    type Failure = Failure;
    #[inline(never)]
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (Option<Box<Qualifier>>, Option<Lexeme>)> {
        let underscore = Map(Underscore, |name| (None, Some(name)));
        match self.0 {
            Requirement::Required => Alt(
                underscore,
                Map(VariableName, |(qualifier, name)| (qualifier, Some(name))),
            )
            .run(input),
            Requirement::Optional => Alt(
                underscore,
                Alt(
                    Map(
                        Seq(Peek(LAX), Cut(VariableName)),
                        |((), (qualifier, name))| (qualifier, Some(name)),
                    ),
                    Map(Here, |_| (None, None)),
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
            Seq(OptFinalGrammar, Pushing(PushedSelection(Mode::Type))).run(input)?;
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
        let ((at, (qualifier, name)), rest) = Seq(Here, ParameterName(requirement))
            .run(rest)
            .map_err(|failure| Failure {
                committed: true,
                ..failure
            })?;
        let (dimensions, rest) = match qualifier {
            Some(names) => (DimensionsOrQualifier::Qualifier(names), rest),
            None => {
                let (_, rest) = match &varargs {
                    Some(_) => Opt(Refuse::<()>(
                        TokenKind::Punct(Punct::LBracket),
                        Message::VarargsLegacyArray,
                        Rule::Current,
                        PhantomData,
                    ))
                    .run(rest)?,
                    None => (None, rest),
                };
                let (dimensions, rest) = DIMENSIONS.run(rest).map_err(|failure| Failure {
                    committed: true,
                    ..failure
                })?;
                (DimensionsOrQualifier::Dimensions(dimensions), rest)
            }
        };
        let (next, rest) = Opt(Peek(COMMA)).run(rest)?;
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
            match &dimensions {
                DimensionsOrQualifier::Dimensions(dimensions) => shape(dimensions),
                DimensionsOrQualifier::Qualifier(_) => Dimensions::Absent,
            },
            name.is_some(),
        ) {
            Some(kind) => Parameter::Kind(kind),
            None => Parameter::VarArray(at.0),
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
struct ListedParameters;

impl Grammar for ListedParameters {
    type Output = Listed<(Explicit, Parameter)>;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Listed<(Explicit, Parameter)>> {
        let (first, after) = ExplicitParameter.run(input)?;
        let ((), after) = match &first.0.dimensions {
            DimensionsOrQualifier::Qualifier(_) => QualifiedParameter(PhantomData).run(after)?,
            DimensionsOrQualifier::Dimensions(_) => ((), after),
        };
        let (rest, after) = Many(Seq(COMMA, ExplicitParameter)).run(after)?;
        Ok(((first, rest), after))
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
            Cut(Seq(ThisIdent::Refused, ListedParameters)),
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
        let refused = |message: Message, place: usize| Failure {
            reason: Reason::Failed(Proposition {
                message,
                rule: Rule::Earlier(place),
                at: rest.pos,
                severed: rest.severed,
            }),
            committed: true,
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
            Classified::Mixed => Err(refused(Message::InvalidLambdaParameters, open.at)),
            Classified::VarArray(at) => Err(refused(Message::VarArrayElement(Route::Logged), at)),
        }
    }
}

enum Recovered {
    Simple(Parameter),
    Qualified(Parameter),
}

#[derive(Clone, Copy)]
struct RecoveredParameter<R>(R);

impl<R: Grammar<Output = Option<Lexeme>, Failure = Failure>> Grammar for RecoveredParameter<R> {
    type Output = Recovered;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Recovered> {
        match ExplicitParameter.run(input) {
            Ok(((explicit, parameter), rest)) => Ok((
                match explicit.dimensions {
                    DimensionsOrQualifier::Dimensions(_) => Recovered::Simple(parameter),
                    DimensionsOrQualifier::Qualifier(_) => Recovered::Qualified(parameter),
                },
                rest,
            )),
            Err(_) => {
                let (name, rest) = self.0.run(input)?;
                Ok((
                    Recovered::Simple(Parameter::Kind(match name {
                        Some(_) => Kind::Explicit,
                        None => Kind::Implicit,
                    })),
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
                match first {
                    Recovered::Simple(first) => classify(Classified::Empty, first),
                    Recovered::Qualified(_) => Classified::Empty,
                },
                |classified, (_, Recovered::Simple(next) | Recovered::Qualified(next))| {
                    classify(classified, next)
                },
            )
        });
        let logged = |message, place| Failure {
            reason: Reason::Logged(Proposition {
                message,
                rule: Rule::Earlier(place),
                at: rest.pos,
                severed: rest.severed,
            }),
            committed: true,
        };
        match classified {
            Classified::Empty | Classified::Uniform(_) => Ok(((), rest)),
            Classified::Mixed => Err(logged(Message::InvalidLambdaParameters, open.at)),
            Classified::VarArray(at) => Err(logged(Message::VarArrayElement(Route::Logged), at)),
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
pub(super) struct StartLambda(pub(super) Place);

impl Grammar for StartLambda {
    type Output = Operand;
    type Failure = Miss;
    #[inline(never)]
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Operand, Miss> {
        let start = match input.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Punct(Punct::LParen)) => match Analyzed.run(input)? {
                (Parens::ExplicitLambda(_), _) => Start::Explicit,
                (Parens::ImplicitLambda(_), _) => Start::Implicit,
                (Parens::Cast | Parens::Parenthesized, _) => return Err(Miss::Declined),
            },
            _ => match Peek(Ahead(LAX_IDENTIFIER, ARROW)).run(input) {
                Ok(_) => Start::Single,
                Err(_) => return Err(Miss::Declined),
            },
        };
        let (((lambda, rest), postfixes), after) = Cut(Seq(
            Term(Mode::ExpressionOrType(self.0), LambdaTerm(start)),
            Many(POSTFIX),
        ))
        .run(input)?;
        Ok((FIX((Operand::Lambda(lambda, rest), postfixes)), after))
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
        let selected = match rest.scan.mode {
            Mode::ExpressionOrType(place) => SelectExpression(StartSelectors {
                place,
                at: input.pos,
            })
            .run(rest),
            Mode::Type | Mode::PatternType | Mode::Lambdas | Mode::NoLambda => {
                RestSelectors.run(rest)
            }
        };
        match selected {
            Ok((selectors, rest)) => Ok(((lambda, selectors), rest)),
            Err(failure) => Err(Failure {
                committed: true,
                ..failure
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
            ("(int a", (Message::ExpectedCommaParenOrBracket, 3)),
            ("(int a, int b ;", (Message::ExpectedCommaParenOrBracket, 6)),
            (
                "(int a) -> { }. ;",
                (Message::Expected(Accept::Identifier), 8),
            ),
        ];
        for (source, (message, at)) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let input = Input {
                scan: Parser::from(&scanned).scan,
                pos: 0,
                severed: None,
                overflow: Overflow::Failing,
            };

            let result = LambdaTerm(Start::Explicit).run(input).map(|_| ());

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
