use std::borrow::Cow;
use std::marker::PhantomData;

use super::blocks::{Block, BlockGrammar, BlockStatementGrammar};
use super::creators::{ARRAY_INITIALIZER, ArrayInitializer};
use super::grammar::{
    Accept, Alt, Any, Attempt, COMMA, Cut, DOT, Fail, Failure, Grammar, IDENT_OR_UNDERSCORE, Input,
    Is, Lexeme, Many, Map, Message, Name, OneOf, Opt, Proposition, Pushing, Ran, Reason, Route,
    Rule, SEMICOLON, Seq, ThisIdent,
};
use super::instanceof::TypeRest;
use super::modifiers::{
    Annotation, ElementValue, ElementValueGrammar, Flag, Modifier, Modifiers, ModifiersGrammar,
    OptFinalGrammar, TopLevelAnnotations,
};
use super::operators::{Assigned, Expression, Mode, Term, illegal};
use super::projection::{Construct, Piece, Projected, Selecting, Tree, project};
use super::spelling::Spelling;
use super::syntax::NodeKind;
use super::type_declarations::{
    TypeDeclaration, TypeDeclarationGrammar, TypeParameters, TypeParametersGrammar,
};
use super::types::{
    ANNOTATIONS, ArgumentType, Base, BaseKind, ClassType, DIMENSIONS, DeclaratorShape, Dimension,
    Dimensions, NameKind, PushedSelection, THROWN_TYPE, Type, TypeOrVoid, UNRESTRICTED_NAME,
    UNRESTRICTED_SELECTION, UNRESTRICTED_TYPE, Unbracketed, Unrestricted, shape,
};
use super::{Parser, TypeContext};
use crate::lexer::token::{Keyword, Punct, TokenKind};

pub(super) const VARARGS_NOT_LAST: &str = "varargs parameter must be the last parameter";

pub(super) enum VariableType {
    Explicit,
    Var(usize),
    VarArray(usize),
    Restricted(&'static str, usize),
}

impl From<&TypeOrVoid> for VariableType {
    fn from(ty: &TypeOrVoid) -> Self {
        match ty {
            TypeOrVoid::Type(ty) => VariableType::from(ty),
            TypeOrVoid::Void { .. } => VariableType::Explicit,
        }
    }
}

impl From<&ArgumentType> for VariableType {
    fn from(ArgumentType { ty, rest }: &ArgumentType) -> Self {
        match &*rest.selected {
            [] => VariableType::from(ty),
            [_, ..] => VariableType::Explicit,
        }
    }
}

impl From<&Type> for VariableType {
    fn from(ty: &Type) -> Self {
        let named = ty.named().map(|name| {
            let first = ty
                .dimensions
                .first()
                .map_or(Dimensions::Absent, |dimension| {
                    shape(std::slice::from_ref(dimension))
                });
            (name, first)
        });
        match named.map(|(name, first)| (name.lexeme.at, name.kind, first)) {
            Some((at, NameKind::Var, Dimensions::Plain)) => VariableType::VarArray(at),
            Some((at, NameKind::Var, Dimensions::Absent | Dimensions::Annotated)) => {
                VariableType::Var(at)
            }
            Some((at, NameKind::Restricted(word), _)) => VariableType::Restricted(word, at),
            Some((_, NameKind::Plain, _)) | None => VariableType::Explicit,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Scope {
    Local,
    Member,
    Constant,
}

#[derive(Clone, Copy)]
pub(super) enum Compound {
    Var(usize),
    Other,
}

#[derive(Clone)]
pub(crate) enum Initializer {
    Array(ArrayInitializer),
    Expression(Box<Assigned>),
}

#[derive(Clone)]
pub(crate) struct Declarator {
    pub(crate) name: Lexeme,
    pub(crate) dimensions: Vec<Dimension>,
    pub(crate) initializer: Option<(Lexeme, Initializer)>,
}

#[derive(Clone)]
pub(crate) struct Declarators {
    pub(crate) first: Declarator,
    pub(crate) rest: Vec<(Lexeme, Declarator)>,
}

#[derive(Clone)]
pub(crate) enum Member {
    Empty(Lexeme),
    Type(Box<TypeDeclaration>),
    Initializer {
        static_: Option<Lexeme>,
        block: InitializerBlock,
    },
    Compact {
        modifiers: Modifiers,
        parameters: Option<Box<TypeParameters>>,
        name: Lexeme,
        block: Block,
    },
    Method(Box<Method>),
    Field(Box<Field>),
}

#[derive(Clone)]
pub(crate) struct InitializerBlock {
    pub(crate) modifiers: Vec<Lexeme>,
    block: Block,
}

impl std::ops::Deref for InitializerBlock {
    type Target = Block;
    fn deref(&self) -> &Block {
        &self.block
    }
}

type Throws = (Lexeme, Type, Vec<(Lexeme, Type)>);

#[derive(Clone)]
pub(crate) struct Method {
    pub(crate) modifiers: Modifiers,
    pub(crate) parameters: Option<TypeParameters>,
    pub(crate) returns: Returns,
    pub(crate) name: Lexeme,
    pub(crate) formals: FormalParameters,
    pub(crate) dimensions: Vec<Dimension>,
    pub(crate) throws: Option<Throws>,
    pub(crate) body: Body,
}

#[derive(Clone)]
pub(crate) enum Returns {
    Constructor,
    Void {
        annotations: Vec<Annotation>,
        keyword: Lexeme,
    },
    Value(ArgumentType),
}

#[derive(Clone)]
pub(crate) enum Body {
    Block(Block),
    Default {
        keyword: Lexeme,
        value: ElementValue,
        semicolon: Lexeme,
    },
    Abstract(Lexeme),
}

#[derive(Clone)]
pub(crate) struct Field {
    pub(crate) modifiers: Modifiers,
    pub(crate) ty: ArgumentType,
    pub(crate) declarators: Declarators,
    pub(crate) semicolon: Lexeme,
}

#[derive(Clone)]
pub(crate) struct FormalParameters {
    pub(crate) open: Lexeme,
    pub(crate) parameters: Option<(Parameter, Vec<(Lexeme, Parameter)>)>,
    pub(crate) close: Lexeme,
}

#[derive(Clone)]
pub(crate) enum VarargsAnnotations {
    Written(Vec<Annotation>),
    PushedBack(Vec<Annotation>),
}

impl VarargsAnnotations {
    pub(crate) fn as_slice(&self) -> &[Annotation] {
        match self {
            VarargsAnnotations::Written(annotations)
            | VarargsAnnotations::PushedBack(annotations) => annotations,
        }
    }
}

#[derive(Clone)]
pub(crate) enum Parameter {
    Formal {
        modifiers: Modifiers,
        ty: TypeOrVoid,
        rest: TypeRest,
        annotations: VarargsAnnotations,
        ellipsis: Option<Lexeme>,
        name: Lexeme,
        dimensions: Vec<Dimension>,
    },
    Receiver {
        modifiers: Modifiers,
        ty: TypeOrVoid,
        rest: TypeRest,
        qualifier: Vec<(Lexeme, Lexeme)>,
        this: Lexeme,
    },
}

#[derive(Clone)]
pub(crate) struct Qualifier {
    pub(crate) first: (Lexeme, Lexeme),
    pub(crate) rest: Vec<(Lexeme, Lexeme)>,
}

#[derive(Clone)]
pub(crate) enum DimensionsOrQualifier {
    Dimensions(Vec<Dimension>),
    Qualifier(Box<Qualifier>),
}

impl Qualifier {
    pub(super) fn of(names: Vec<(Lexeme, Lexeme)>) -> Option<Box<Qualifier>> {
        let mut names = names.into_iter();
        names.next().map(|first| {
            Box::new(Qualifier {
                first,
                rest: names.collect(),
            })
        })
    }
}

impl From<DimensionsOrQualifier> for Box<[Dimension]> {
    fn from(read: DimensionsOrQualifier) -> Self {
        match read {
            DimensionsOrQualifier::Dimensions(dimensions) => dimensions.into(),
            DimensionsOrQualifier::Qualifier(_) => Box::default(),
        }
    }
}

pub(crate) struct VariableDeclaratorId<'a> {
    pub(crate) name: &'a Lexeme,
    pub(crate) dimensions: &'a [Dimension],
}

enum Start {
    Empty,
    Type,
    Initializer(Vec<Lexeme>),
    Statement,
    Declared,
}

enum Head {
    Constructor(Shape),
    Void,
    Typed,
}

enum Shape {
    Formals,
    Compact,
    Throwing(Lexeme),
}

const THROWS: OneOf = OneOf(&[TokenKind::Keyword(Keyword::Throws)]);

#[derive(Clone, Copy)]
enum Parameterized {
    Generic,
    Plain,
}

fn kind_at(input: Input<'_>, ahead: usize) -> TokenKind {
    let view = Parser {
        scan: input.scan,
        pos: input.pos,
        raw: 0,
        severed: input.severed,
    };
    view.kind(ahead)
}

#[derive(Clone, Copy)]
pub(super) struct MemberGrammar(pub(super) TypeContext);

impl Grammar for MemberGrammar {
    type Output = Member;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Member> {
        let (modifiers, after) = match kind_at(input, 0) {
            TokenKind::Punct(Punct::Semicolon) => (Modifiers::default(), input),
            _ => ModifiersGrammar.run(input)?,
        };
        let view = Parser {
            scan: after.scan,
            pos: after.pos,
            raw: 0,
            severed: after.severed,
        };
        let scanned = view.scan.scanned;
        let start = match (kind_at(input, 0), view.kind(0)) {
            (TokenKind::Punct(Punct::Semicolon), _) => Start::Empty,
            (
                _,
                TokenKind::Keyword(Keyword::Class | Keyword::Interface | Keyword::Enum)
                | TokenKind::Punct(Punct::At),
            ) => Start::Type,
            (_, TokenKind::Identifier)
                if matches!(view.token(0), Some(word) if Spelling(word, scanned) == "record")
                    && view.kind(1) == TokenKind::Identifier =>
            {
                Start::Type
            }
            (_, TokenKind::Punct(Punct::LBrace)) => {
                let standard = modifiers.flags.iter().any(|flag| {
                    matches!(
                        flag,
                        Flag::Keyword(keyword)
                            if !matches!(keyword, Keyword::Static | Keyword::Default)
                    )
                });
                let unannotated: Option<Vec<Lexeme>> = modifiers
                    .modifiers
                    .iter()
                    .map(|modifier| match modifier {
                        Modifier::Keyword(word) => Some(*word),
                        Modifier::Annotation(_) => None,
                    })
                    .collect();
                match (standard, unannotated) {
                    (false, Some(words)) => Start::Initializer(words),
                    (true, _) | (_, None) => Start::Declared,
                }
            }
            (
                _,
                TokenKind::Keyword(
                    Keyword::If
                    | Keyword::While
                    | Keyword::Do
                    | Keyword::Switch
                    | Keyword::Return
                    | Keyword::Try
                    | Keyword::For
                    | Keyword::Assert
                    | Keyword::Break
                    | Keyword::Continue
                    | Keyword::Throw,
                ),
            ) => Start::Statement,
            (_, _) => Start::Declared,
        };
        match start {
            Start::Empty => Map(SEMICOLON, Member::Empty).run(input),
            Start::Type => Map(TypeDeclarationGrammar, |declaration| {
                Member::Type(Box::new(declaration))
            })
            .run(input),
            Start::Initializer(words) => initializer(self.0, &words, after),
            Start::Statement => {
                let (_, rest) = BlockStatementGrammar.run(after)?;
                Fail(
                    Message::StatementNotExpected(Route::Reported),
                    Rule::Earlier(after.pos),
                    PhantomData,
                )
                .run(rest)
            }
            Start::Declared => declared(self.0, modifiers, after),
        }
    }
}

fn initializer<'a>(context: TypeContext, words: &[Lexeme], input: Input<'a>) -> Ran<'a, Member> {
    let static_ = words
        .iter()
        .find(|word| word.token.kind == TokenKind::Keyword(Keyword::Static));
    match (context, static_) {
        (TypeContext::Interface, _) => {
            Fail(Message::InitializerInInterface, Rule::Current, PhantomData).run(input)
        }
        (TypeContext::Record(_), None) => Fail(
            Message::InstanceInitializerInRecord,
            Rule::Current,
            PhantomData,
        )
        .run(input),
        (TypeContext::Record(_) | TypeContext::Class(_) | TypeContext::TopLevel, static_) => {
            Map(BlockGrammar, |block| Member::Initializer {
                static_: static_.copied(),
                block: InitializerBlock {
                    modifiers: words.to_vec(),
                    block,
                },
            })
            .run(input)
        }
    }
}

fn declared(context: TypeContext, modifiers: Modifiers, input: Input<'_>) -> Ran<'_, Member> {
    let (parameters, after) = TypeParametersGrammar.run(input)?;
    let parameterized = match parameters {
        Some(_) => Parameterized::Generic,
        None => Parameterized::Plain,
    };
    let (annotations, typed) = match context {
        TypeContext::TopLevel => TopLevelAnnotations.run(after)?,
        TypeContext::Record(_) | TypeContext::Interface | TypeContext::Class(_) => {
            ANNOTATIONS.run(after)?
        }
    };
    let head = match kind_at(typed, 0) {
        TokenKind::Keyword(Keyword::Void) => Head::Void,
        TokenKind::Identifier => match (kind_at(typed, 1), context, annotations.first()) {
            (
                TokenKind::Punct(Punct::LParen),
                TypeContext::Record(_) | TypeContext::Class(_) | TypeContext::TopLevel,
                _,
            ) => Head::Constructor(Shape::Formals),
            (TokenKind::Punct(Punct::LBrace), TypeContext::Record(_), _) => {
                Head::Constructor(Shape::Compact)
            }
            (TokenKind::Keyword(Keyword::Throws), TypeContext::Record(record), None) => {
                Head::Constructor(Shape::Throwing(record))
            }
            (_, _, _) => Head::Typed,
        },
        _ => Head::Typed,
    };
    match head {
        Head::Constructor(shape) => {
            let (name, after) = ConstructorName.run(typed)?;
            let scanned = typed.scan.scanned;
            match (context, annotations.first()) {
                (
                    TypeContext::Record(class) | TypeContext::Class(Some(class)),
                    Some(annotation),
                ) if Spelling(class.token, scanned)
                    == &*Cow::from(Spelling(name.token, scanned)) =>
                {
                    Err(illegal(typed.scan.mode, annotation.at.at, typed))
                }
                (_, _) => {
                    let modifiers = Modifiers {
                        modifiers: modifiers
                            .modifiers
                            .into_iter()
                            .chain(
                                annotations
                                    .into_iter()
                                    .map(|annotation| Modifier::Annotation(Box::new(annotation))),
                            )
                            .collect(),
                        flags: modifiers.flags,
                    };
                    match shape {
                        Shape::Formals => {
                            method(modifiers, parameters, Returns::Constructor, name, after)
                        }
                        Shape::Compact => {
                            let (block, rest) = BlockGrammar.run(after)?;
                            Ok((
                                Member::Compact {
                                    modifiers,
                                    parameters: parameters.map(Box::new),
                                    name,
                                    block,
                                },
                                rest,
                            ))
                        }
                        Shape::Throwing(record) => Fail(
                            Message::InvalidCompactConstructor(record),
                            Rule::Earlier(after.pos),
                            PhantomData,
                        )
                        .run(typed),
                    }
                }
            }
        }
        Head::Void => {
            let (keyword, after) = Any.run(typed)?;
            let (name, after) = Name.run(after)?;
            match kind_at(after, 0) {
                TokenKind::Punct(Punct::LParen) => method(
                    modifiers,
                    parameters,
                    Returns::Void {
                        annotations,
                        keyword,
                    },
                    name,
                    after,
                ),
                _ => Fail(
                    Message::Expected(Accept::LeftParen),
                    Rule::Current,
                    PhantomData,
                )
                .run(after),
            }
        }
        Head::Typed => {
            let (Unrestricted(ty), after) = UNRESTRICTED_TYPE.run(after)?;
            let (name, named) = Name.run(after)?;
            match (kind_at(named, 0), parameterized) {
                (TokenKind::Punct(Punct::LParen), _) => {
                    method(modifiers, parameters, Returns::Value(ty), name, named)
                }
                (_, Parameterized::Plain) => field(context, modifiers, ty, after),
                (_, Parameterized::Generic) => Fail(
                    Message::Expected(Accept::LeftParen),
                    Rule::Current,
                    PhantomData,
                )
                .run(named),
            }
        }
    }
}

#[derive(Clone, Copy)]
struct ConstructorName;

impl Grammar for ConstructorName {
    type Output = Lexeme;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Lexeme> {
        match input.scan.attempt {
            Attempt::Only => Map(UNRESTRICTED_NAME, |Unrestricted(name)| name).run(input),
            Attempt::Trial | Attempt::Speculated => Any.run(input),
        }
    }
}

fn field(
    context: TypeContext,
    modifiers: Modifiers,
    ty: ArgumentType,
    input: Input<'_>,
) -> Ran<'_, Member> {
    let scope = match context {
        TypeContext::Interface => Scope::Constant,
        TypeContext::Record(_) | TypeContext::Class(_) | TypeContext::TopLevel => Scope::Member,
    };
    let (declarators, after) = declarators(VariableType::from(&ty), scope, input)?;
    let (semicolon, rest) = SEMICOLON.run(after)?;
    let statics = modifiers.flags.contains(&Flag::Keyword(Keyword::Static));
    match (context, statics) {
        (TypeContext::Record(_), false) => Fail(
            Message::RecordInstanceField,
            Rule::Earlier(input.pos),
            PhantomData,
        )
        .run(rest),
        (TypeContext::Record(_), true)
        | (TypeContext::Class(_) | TypeContext::Interface | TypeContext::TopLevel, _) => Ok((
            Member::Field(Box::new(Field {
                modifiers,
                ty,
                declarators,
                semicolon,
            })),
            rest,
        )),
    }
}

fn method<'a>(
    modifiers: Modifiers,
    parameters: Option<TypeParameters>,
    returns: Returns,
    name: Lexeme,
    input: Input<'a>,
) -> Ran<'a, Member> {
    let (formals, after) = FormalParametersGrammar.run(input)?;
    let (dimensions, after) = match returns {
        Returns::Value(_) => DIMENSIONS.run(after)?,
        Returns::Constructor | Returns::Void { .. } => (Vec::new(), after),
    };
    let (throws, after) =
        Opt(Seq(THROWS, Seq(THROWN_TYPE, Many(Seq(COMMA, THROWN_TYPE))))).run(after)?;
    let (body, rest) = match kind_at(after, 0) {
        TokenKind::Punct(Punct::LBrace) => Map(BlockGrammar, Body::Block).run(after)?,
        TokenKind::Keyword(Keyword::Default) => Map(
            Seq(Any, Seq(ElementValueGrammar, SEMICOLON)),
            |(keyword, (value, semicolon))| Body::Default {
                keyword,
                value,
                semicolon,
            },
        )
        .run(after)?,
        TokenKind::Punct(Punct::Semicolon) => Map(Any, Body::Abstract).run(after)?,
        _ => {
            return Fail(
                Message::ExpectedOpenBraceOrSemicolon,
                Rule::PreviousEnd,
                PhantomData,
            )
            .run(after);
        }
    };
    Ok((
        Member::Method(Box::new(Method {
            modifiers,
            parameters,
            returns,
            name,
            formals,
            dimensions,
            throws: throws.map(|(keyword, (first, rest))| (keyword, first, rest)),
            body,
        })),
        rest,
    ))
}

#[derive(Clone, Copy)]
pub(super) struct FormalParametersGrammar;

impl Grammar for FormalParametersGrammar {
    type Output = FormalParameters;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, FormalParameters> {
        let (open, after) = Is(Accept::LeftParen).run(input)?;
        let (parameters, after) = match kind_at(after, 0) {
            TokenKind::Punct(Punct::RParen) => (None, after),
            _ => {
                let ((), after) = ThisIdent::Allowed.run(after)?;
                let ((first, ellipsis), after) = ParameterGrammar.run(after)?;
                let ((), after) = ThisIdent::Refused.run(after)?;
                let (rest, after) = parameters(ellipsis, Vec::new(), after)?;
                (Some((first, rest)), after)
            }
        };
        let (close, rest) = match kind_at(after, 0) {
            TokenKind::Punct(Punct::RParen) => Any.run(after)?,
            _ => {
                return Fail(
                    Message::ExpectedCommaParenOrBracket,
                    Rule::PreviousEnd,
                    PhantomData,
                )
                .run(after);
            }
        };
        Ok((
            FormalParameters {
                open,
                parameters,
                close,
            },
            rest,
        ))
    }
}

fn parameters(
    ellipsis: Option<Lexeme>,
    mut read: Vec<(Lexeme, Parameter)>,
    input: Input<'_>,
) -> Ran<'_, Vec<(Lexeme, Parameter)>> {
    match (kind_at(input, 0), ellipsis) {
        (TokenKind::Punct(Punct::Comma), Some(ellipsis)) => Fail(
            Message::VarargsNotLast,
            Rule::Earlier(ellipsis.at + 1),
            PhantomData,
        )
        .run(input),
        (TokenKind::Punct(Punct::Comma), None) => {
            let (comma, after) = COMMA.run(input)?;
            let ((parameter, ellipsis), rest) = ParameterGrammar.run(after)?;
            read.push((comma, parameter));
            parameters(ellipsis, read, rest)
        }
        (_, _) => Ok((read, input)),
    }
}

#[derive(Clone, Copy)]
pub(super) struct QualifiedParameter<T>(pub(super) PhantomData<fn() -> T>);

impl<T> Grammar for QualifiedParameter<T> {
    type Output = T;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, T> {
        let refused = Fail(
            Message::ExpectedCommaParenOrBracket,
            Rule::PreviousEnd,
            PhantomData,
        )
        .run(input);
        match kind_at(input, 0) {
            TokenKind::Punct(Punct::Comma | Punct::RParen) => refused.map_err(|failure| Failure {
                committed: failure.committed,
                reason: Reason::ReadPast(input.scan.error(failure)),
            }),
            _ => refused,
        }
    }
}

#[derive(Clone, Copy)]
struct NameExpression;

impl Grammar for NameExpression {
    type Output = (Vec<(Lexeme, Lexeme)>, Lexeme);
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (Vec<(Lexeme, Lexeme)>, Lexeme)> {
        let ((first, fields), rest) = Seq(Name, Many(Seq(DOT, Name))).run(input)?;
        let named = fields.into_iter().fold(
            (Vec::new(), first),
            |(mut qualifier, name), (dot, field)| {
                qualifier.push((name, dot));
                (qualifier, field)
            },
        );
        Ok((named, rest))
    }
}

#[derive(Clone, Copy)]
pub(super) struct VariableName;

impl Grammar for VariableName {
    type Output = (Option<Box<Qualifier>>, Lexeme);
    type Failure = Failure;
    #[inline(never)]
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (Option<Box<Qualifier>>, Lexeme)> {
        let ((qualifier, name), rest) = NameExpression.run(input)?;
        Ok(((Qualifier::of(qualifier), name), rest))
    }
}

pub(super) enum Identified {
    Variable(Lexeme),
    Receiver {
        qualifier: Vec<(Lexeme, Lexeme)>,
        this: Lexeme,
    },
}

#[derive(Clone, Copy)]
pub(super) struct NameOrReceiver(pub(super) Option<Lexeme>);

impl Grammar for NameOrReceiver {
    type Output = Identified;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Identified> {
        let ((qualifier, last), rest) = NameExpression.run(input)?;
        let refused = |message| Fail(message, Rule::Current, PhantomData).run(rest);
        match (
            last.token.kind,
            qualifier.as_slice(),
            self.0,
            input.scan.this,
            kind_at(rest, 0),
        ) {
            (TokenKind::Identifier, [], _, _, _) => Ok((Identified::Variable(last), rest)),
            (_, _, Some(_), ThisIdent::Allowed, _) => refused(Message::VarargsReceiver),
            (_, _, Some(_), ThisIdent::Refused, _) => QualifiedParameter(PhantomData).run(rest),
            (_, _, None, ThisIdent::Allowed, TokenKind::Punct(Punct::LBracket)) => {
                refused(Message::ArrayReceiver)
            }
            (TokenKind::Identifier, _, None, ThisIdent::Allowed, _) => {
                refused(Message::WrongReceiver)
            }
            (_, _, None, _, _) => Ok((
                Identified::Receiver {
                    qualifier,
                    this: last,
                },
                rest,
            )),
        }
    }
}

#[derive(Clone, Copy)]
struct ParameterGrammar;

impl Grammar for ParameterGrammar {
    type Output = (Parameter, Option<Lexeme>);
    type Failure = Failure;
    #[inline(always)]
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (Parameter, Option<Lexeme>)> {
        let (modifiers, after) = OptFinalGrammar.run(input)?;
        let (
            (
                ArgumentType {
                    ty,
                    rest: type_rest,
                },
                annotations,
                ellipsis,
            ),
            after,
        ) = ParameterTypeGrammar.run(after)?;
        let (named, after) = NameOrReceiver(ellipsis).run(after)?;
        match (named, ellipsis, kind_at(after, 0)) {
            (Identified::Variable(_), Some(_), TokenKind::Punct(Punct::LBracket)) => {
                Fail(Message::VarargsLegacyArray, Rule::Current, PhantomData).run(after)
            }
            (Identified::Variable(name), _, _) => {
                let (dimensions, rest) = DIMENSIONS.run(after)?;
                Ok((
                    (
                        Parameter::Formal {
                            modifiers,
                            ty,
                            rest: type_rest,
                            annotations,
                            ellipsis,
                            name,
                            dimensions,
                        },
                        ellipsis,
                    ),
                    rest,
                ))
            }
            (Identified::Receiver { qualifier, this }, _, _) => Ok((
                (
                    Parameter::Receiver {
                        modifiers,
                        ty,
                        rest: type_rest,
                        qualifier,
                        this,
                    },
                    None,
                ),
                after,
            )),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct ParameterTypeGrammar;

impl Grammar for ParameterTypeGrammar {
    type Output = (ArgumentType, VarargsAnnotations, Option<Lexeme>);
    type Failure = Failure;
    fn run<'a>(
        &self,
        input: Input<'a>,
    ) -> Ran<'a, (ArgumentType, VarargsAnnotations, Option<Lexeme>)> {
        let (((selection, unbracketed), in_type), after) =
            Pushing(PushedSelection(Mode::Type)).run(input)?;
        let Unrestricted(ty) = match UNRESTRICTED_SELECTION(selection) {
            Ok(ty) => ty,
            Err(name) => {
                return Cut(Fail(
                    Message::NotAllowedHere(name.word),
                    Rule::Earlier(name.at),
                    PhantomData,
                ))
                .run(after);
            }
        };
        let (varargs, rest) = varargs(&ty.ty, unbracketed, in_type, after)?;
        let (annotations, ellipsis) = varargs.map_or(
            (VarargsAnnotations::Written(Vec::new()), None),
            |(annotations, ellipsis)| (annotations, Some(ellipsis)),
        );
        Ok(((ty, annotations, ellipsis), rest))
    }
}

pub(super) fn varargs<'a>(
    ty: &TypeOrVoid,
    unbracketed: Option<Unbracketed>,
    in_type: Option<usize>,
    after: Input<'a>,
) -> Ran<'a, Option<(VarargsAnnotations, Lexeme)>> {
    match (kind_at(after, 0), unbracketed, in_type) {
        (TokenKind::Punct(Punct::Ellipsis), None, Some(at))
            if !matches!(
                ty,
                TypeOrVoid::Type(Type {
                    base: Base {
                        kind: BaseKind::Class(ClassType {
                            arguments: None,
                            members,
                            ..
                        }),
                        ..
                    },
                    dimensions,
                }) if dimensions.is_empty()
                    && members.iter().all(|member| member.arguments.is_none())
            ) =>
        {
            let ((pushed, _), _) =
                Term(Mode::Type, Pushing(ANNOTATIONS)).run(Input { pos: at, ..after })?;
            let (ellipsis, rest) = Any.run(after)?;
            Ok((
                Some((VarargsAnnotations::PushedBack(pushed), ellipsis)),
                rest,
            ))
        }
        (TokenKind::Punct(Punct::Ellipsis), unbracketed, _) => {
            let (ellipsis, rest) = Any.run(after)?;
            let annotations = unbracketed
                .into_iter()
                .flat_map(|Unbracketed { first, rest }| std::iter::once(*first).chain(rest))
                .collect();
            Ok((
                Some((VarargsAnnotations::Written(annotations), ellipsis)),
                rest,
            ))
        }
        (_, None, Some(at)) => {
            Fail(Message::IllegalStartOfType, Rule::Earlier(at), PhantomData).run(after)
        }
        (_, Some(Unbracketed { first, .. }), _) => Fail(
            Message::IllegalStartOfType,
            Rule::Earlier(first.at.at),
            PhantomData,
        )
        .run(after),
        (_, None, None) => Ok((None, after)),
    }
}

#[derive(Clone)]
pub(crate) enum LocalDeclarators {
    Listed(Declarators),
    Bare(Declarator),
}

pub(super) fn declarators(
    variable_type: VariableType,
    scope: Scope,
    input: Input<'_>,
) -> Ran<'_, Declarators> {
    let (first, after) = DeclaratorGrammar(scope).run(input)?;
    let compound = typed(&first, variable_type, (after.pos, after.severed))?;
    let (second, after) = Opt(Seq(COMMA, DeclaratorGrammar(scope))).run(after)?;
    match (second, compound) {
        (Some(_), Compound::Var(at)) => {
            Cut(Fail(Message::VarCompound, Rule::Earlier(at), PhantomData)).run(after)
        }
        (Some(second), Compound::Other) => {
            let (rest, after) = Many(Seq(COMMA, DeclaratorGrammar(scope))).run(after)?;
            Ok((
                Declarators {
                    first,
                    rest: std::iter::once(second).chain(rest).collect(),
                },
                after,
            ))
        }
        (None, _) => Ok((
            Declarators {
                first,
                rest: Vec::new(),
            },
            after,
        )),
    }
}

#[derive(Clone, Copy)]
struct Named;

impl Grammar for Named {
    type Output = Declarator;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Declarator> {
        let ((name, dimensions), rest) = Seq(IDENT_OR_UNDERSCORE, DIMENSIONS).run(input)?;
        Ok((
            Declarator {
                name,
                dimensions,
                initializer: None,
            },
            rest,
        ))
    }
}

fn typed(
    declarator: &Declarator,
    variable_type: VariableType,
    (at, severed): (usize, Option<usize>),
) -> Result<Compound, Failure> {
    let first = declarator
        .dimensions
        .first()
        .map_or(Dimensions::Absent, |dimension| {
            shape(std::slice::from_ref(dimension))
        });
    DeclaratorShape(first)
        .declare(variable_type)
        .map_err(|(message, place)| Failure {
            reason: Reason::Failed(Proposition {
                message,
                rule: Rule::Earlier(place),
                at,
                severed,
            }),
            committed: true,
        })
}

pub(super) fn enhanced(variable_type: VariableType, input: Input<'_>) -> Ran<'_, Declarator> {
    let (declarator, rest) = Named.run(input)?;
    typed(&declarator, variable_type, (rest.pos, rest.severed))?;
    Ok((declarator, rest))
}

pub(super) fn resource(variable_type: VariableType, input: Input<'_>) -> Ran<'_, Declarator> {
    let (named, after) = Named.run(input)?;
    let ((assign, value), rest) = Seq(
        Alt(
            Is(Accept::Assign),
            Fail(
                Message::Expected(Accept::Assign),
                Rule::Current,
                PhantomData,
            ),
        ),
        VariableInitializerGrammar,
    )
    .run(after)?;
    let declarator = Declarator {
        initializer: Some((assign, value)),
        ..named
    };
    typed(&declarator, variable_type, (rest.pos, rest.severed))?;
    Ok((declarator, rest))
}

#[derive(Clone, Copy)]
pub(super) struct DeclaratorGrammar(pub(super) Scope);

impl Grammar for DeclaratorGrammar {
    type Output = Declarator;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Declarator> {
        let ((name, dimensions), after) = Seq(IDENT_OR_UNDERSCORE, DIMENSIONS).run(input)?;
        let unnamed = name.token.kind == TokenKind::Keyword(Keyword::Underscore);
        let (initializer, rest) = match (kind_at(after, 0), self.0, unnamed) {
            (_, Scope::Member | Scope::Constant, true) => {
                return Fail(Message::UnnamedMember, Rule::Current, PhantomData).run(input);
            }
            (TokenKind::Punct(Punct::Assign), _, _) => {
                let ((assign, initializer), rest) =
                    Seq(Any, VariableInitializerGrammar).run(after)?;
                (Some((assign, initializer)), rest)
            }
            (_, Scope::Constant, _) | (_, Scope::Local, true) => {
                return Fail(
                    Message::Expected(Accept::Assign),
                    Rule::Current,
                    PhantomData,
                )
                .run(after);
            }
            (_, Scope::Member, _) | (_, Scope::Local, false) => (None, after),
        };
        Ok((
            Declarator {
                name,
                dimensions,
                initializer,
            },
            rest,
        ))
    }
}

#[derive(Clone, Copy)]
pub(super) struct VariableInitializerGrammar;

impl Grammar for VariableInitializerGrammar {
    type Output = Initializer;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Initializer> {
        Alt(
            Map(ARRAY_INITIALIZER, Initializer::Array),
            Map(Expression, |assigned| {
                Initializer::Expression(Box::new(assigned))
            }),
        )
        .run(input)
    }
}

impl From<Member> for Tree {
    fn from(member: Member) -> Self {
        match member {
            Member::Empty(semicolon) => Tree {
                kind: NodeKind::EmptyDecl,
                children: vec![Piece::Token(semicolon)],
            },
            Member::Type(declaration) => Tree::from(*declaration),
            Member::Initializer { block, .. } => Tree {
                kind: NodeKind::Initializer,
                children: vec![
                    Piece::Tree(Tree {
                        kind: NodeKind::Modifiers,
                        children: block.modifiers.into_iter().map(Piece::Token).collect(),
                    }),
                    Piece::Tree(project(Construct::Block(block.block))),
                ],
            },
            Member::Compact {
                modifiers,
                parameters,
                name,
                block,
            } => Tree {
                kind: NodeKind::CompactConstructorDecl,
                children: headed(modifiers, parameters.map(|parameters| *parameters))
                    .into_iter()
                    .chain([
                        Piece::Token(name),
                        Piece::Tree(project(Construct::Block(block))),
                    ])
                    .collect(),
            },
            Member::Method(method) => Tree::from(*method),
            Member::Field(field) => Tree {
                kind: NodeKind::FieldDecl,
                children: [
                    Piece::Tree(Tree::from(field.modifiers)),
                    Piece::Tree(field.ty.tree()),
                ]
                .into_iter()
                .chain(Vec::<Piece>::from(field.declarators))
                .chain([Piece::Token(field.semicolon)])
                .collect(),
            },
        }
    }
}

fn headed(modifiers: Modifiers, parameters: Option<TypeParameters>) -> Vec<Piece> {
    let opened = parameters
        .as_ref()
        .map_or(usize::MAX, |parameters| parameters.open.at);
    let (leading, appended): (Vec<Modifier>, Vec<Modifier>) = modifiers
        .modifiers
        .into_iter()
        .partition(|modifier| match modifier {
            Modifier::Annotation(annotation) => annotation.at.at < opened,
            Modifier::Keyword(_) => true,
        });
    std::iter::once(Piece::Tree(Tree::from(Modifiers {
        modifiers: leading,
        flags: modifiers.flags,
    })))
    .chain(parameters.map(Piece::from))
    .chain(
        Tree::from(Modifiers {
            modifiers: appended,
            flags: Vec::new(),
        })
        .children,
    )
    .collect()
}

impl From<Method> for Tree {
    fn from(method: Method) -> Self {
        let (kind, returns) = match method.returns {
            Returns::Constructor => (NodeKind::ConstructorDecl, None),
            Returns::Void {
                annotations,
                keyword,
            } => (
                NodeKind::MethodDecl,
                Some(Piece::Tree(Tree {
                    kind: NodeKind::VoidType,
                    children: annotations
                        .into_iter()
                        .map(Piece::from)
                        .chain([Piece::Token(keyword)])
                        .collect(),
                })),
            ),
            Returns::Value(ty) => (NodeKind::MethodDecl, Some(Piece::Tree(ty.tree()))),
        };
        let throws = method.throws.map(|(keyword, first, rest)| {
            let ty = |ty: Type| Piece::Tree(project(Construct::Type(ty)));
            Piece::Tree(Tree {
                kind: NodeKind::ThrowsClause,
                children: [Piece::Token(keyword), ty(first)]
                    .into_iter()
                    .chain(
                        rest.into_iter()
                            .flat_map(|(comma, item)| [Piece::Token(comma), ty(item)]),
                    )
                    .collect(),
            })
        });
        let body: Vec<Piece> = match method.body {
            Body::Block(block) => vec![Piece::Tree(project(Construct::Block(block)))],
            Body::Default {
                keyword,
                value,
                semicolon,
            } => vec![
                Piece::Tree(Tree {
                    kind: NodeKind::DefaultValue,
                    children: vec![Piece::Token(keyword), Piece::from(value)],
                }),
                Piece::Token(semicolon),
            ],
            Body::Abstract(semicolon) => vec![Piece::Token(semicolon)],
        };
        Tree {
            kind,
            children: headed(method.modifiers, method.parameters)
                .into_iter()
                .chain(returns)
                .chain([Piece::Token(method.name), Piece::from(method.formals)])
                .chain(
                    method
                        .dimensions
                        .into_iter()
                        .map(|dimension| Piece::Tree(project(Construct::Dimension(dimension)))),
                )
                .chain(throws)
                .chain(body)
                .collect(),
        }
    }
}

impl From<FormalParameters> for Piece {
    fn from(formals: FormalParameters) -> Self {
        let parameter = |parameter: Parameter| match parameter {
            Parameter::Formal {
                modifiers,
                ty,
                rest,
                annotations,
                ellipsis,
                name,
                dimensions,
            } => Piece::Tree(Tree {
                kind: NodeKind::FormalParameter,
                children: [
                    Piece::Tree(Tree::from(modifiers)),
                    Piece::Tree(rest.on(project(Construct::TypeOrVoid(ty)))),
                ]
                .into_iter()
                .chain(
                    match annotations {
                        VarargsAnnotations::Written(annotations) => annotations,
                        VarargsAnnotations::PushedBack(_) => Vec::new(),
                    }
                    .into_iter()
                    .map(Piece::from),
                )
                .chain(ellipsis.map(Piece::Token))
                .chain(Vec::from(Declarator {
                    name,
                    dimensions,
                    initializer: None,
                }))
                .collect(),
            }),
            Parameter::Receiver {
                modifiers,
                ty,
                rest,
                qualifier,
                this,
            } => Piece::Tree(Tree {
                kind: NodeKind::ReceiverParameter,
                children: [
                    Piece::Tree(Tree::from(modifiers)),
                    Piece::Tree(rest.on(project(Construct::TypeOrVoid(ty)))),
                ]
                .into_iter()
                .chain(
                    qualifier
                        .into_iter()
                        .flat_map(|(name, dot)| [Piece::Token(name), Piece::Token(dot)]),
                )
                .chain([Piece::Token(this)])
                .collect(),
            }),
        };
        Piece::Tree(Tree {
            kind: NodeKind::FormalParameters,
            children: std::iter::once(Piece::Token(formals.open))
                .chain(formals.parameters.into_iter().flat_map(|(first, rest)| {
                    std::iter::once(parameter(first)).chain(
                        rest.into_iter()
                            .flat_map(|(comma, item)| [Piece::Token(comma), parameter(item)]),
                    )
                }))
                .chain([Piece::Token(formals.close)])
                .collect(),
        })
    }
}

impl DimensionsOrQualifier {
    pub(super) fn around(self, name: Option<Lexeme>) -> Vec<Piece> {
        let qualifier = match &self {
            DimensionsOrQualifier::Dimensions(_) => Vec::new(),
            DimensionsOrQualifier::Qualifier(names) => std::iter::once(&names.first)
                .chain(&names.rest)
                .flat_map(|(name, dot)| [Piece::Token(*name), Piece::Token(*dot)])
                .collect(),
        };
        qualifier
            .into_iter()
            .chain(name.map(Piece::Token))
            .chain(
                Box::<[Dimension]>::from(self)
                    .into_iter()
                    .map(|dimension| Piece::Tree(project(Construct::Dimension(dimension)))),
            )
            .collect()
    }
}

impl From<Declarator> for Vec<Piece> {
    fn from(declarator: Declarator) -> Self {
        std::iter::once(Piece::Token(declarator.name))
            .chain(
                declarator
                    .dimensions
                    .into_iter()
                    .map(|dimension| Piece::Tree(project(Construct::Dimension(dimension)))),
            )
            .chain(
                declarator
                    .initializer
                    .into_iter()
                    .flat_map(|(assign, value)| [Piece::Token(assign), Piece::from(value)]),
            )
            .collect()
    }
}

impl From<Initializer> for Piece {
    fn from(initializer: Initializer) -> Self {
        match initializer {
            Initializer::Array(array) => Piece::Tree(project(Construct::ArrayInitializer(array))),
            Initializer::Expression(term) => term.into(),
        }
    }
}

impl From<Declarators> for Vec<Piece> {
    fn from(declarators: Declarators) -> Self {
        let declarator = |declarator: Declarator| {
            Piece::Tree(Tree {
                kind: NodeKind::VariableDeclarator,
                children: Vec::from(declarator),
            })
        };
        std::iter::once(declarator(declarators.first))
            .chain(
                declarators
                    .rest
                    .into_iter()
                    .flat_map(|(comma, item)| [Piece::Token(comma), declarator(item)]),
            )
            .collect()
    }
}

impl From<VarargsAnnotations> for Vec<Piece> {
    fn from(annotations: VarargsAnnotations) -> Self {
        match annotations {
            VarargsAnnotations::Written(annotations) => {
                annotations.into_iter().map(Piece::from).collect()
            }
            VarargsAnnotations::PushedBack(_) => Vec::new(),
        }
    }
}

impl From<LocalDeclarators> for Vec<Piece> {
    fn from(declarators: LocalDeclarators) -> Self {
        match declarators {
            LocalDeclarators::Listed(declarators) => Vec::from(declarators),
            LocalDeclarators::Bare(declarator) => Vec::from(declarator),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DimensionsOrQualifier, FormalParametersGrammar, ParameterGrammar, VarargsAnnotations,
        VariableName,
    };
    use crate::parser::grammar::{Grammar, Input, Lexeme, Name, Seq, ThisIdent};
    use crate::parser::literals::Overflow;
    use crate::parser::projection::Piece;
    use crate::parser::syntax::{Element, Node, NodeKind};
    use crate::parser::types::{DIMENSIONS, Dimension};
    use crate::parser::{Diagnostic, ParseError};
    use crate::parser::{Parser, Scanned};

    type Case<'c> = (&'c str, Result<&'c str, (usize, &'c str)>);

    #[test]
    fn when_parse_with_an_initializer_then_returns_its_modifiers_in_the_order_of_the_source() {
        let cases = [
            ("class A { { } }", ""),
            ("class A {static { } }", "static"),
            ("class A {default { } }", "default"),
            ("class A {default static { } }", "default static"),
            (
                "class A {static /* a */ default { } }",
                "static /* a */ default",
            ),
            (
                "class A {default non-sealed static { } }",
                "default non-sealed static",
            ),
        ];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).expect("the source parses");
            let root = Node::from(&unit);
            let nodes = |node: &Node| {
                node.children
                    .iter()
                    .filter_map(|child| match child {
                        Element::Node(node) => Some(node.clone()),
                        Element::Token(_) => None,
                    })
                    .collect::<Vec<Node>>()
            };

            let modifiers = std::iter::successors(Some(root), |node| nodes(node).pop())
                .find(|node| node.kind == NodeKind::Initializer)
                .and_then(|initializer| nodes(&initializer).into_iter().next())
                .expect("the initializer has modifiers");

            let text: String = modifiers
                .tokens()
                .iter()
                .map(|token| &source[token.start..token.end])
                .collect();
            assert_eq!(text, expected, "{source}");
        }
    }

    #[test]
    fn when_parse_with_a_member_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 152] = [
            (
                "class A { default { } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (Initializer (Modifiers) (Block)))))",
                ),
            ),
            (
                "class A { default { int x = 1; } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (Initializer (Modifiers) (Block (LocalVariableDecl (Modifiers) (PrimitiveType) (VariableDeclarator (Literal))))))))",
                ),
            ),
            (
                "class A { default static { } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (Initializer (Modifiers) (Block)))))",
                ),
            ),
            (
                "class A { static default { } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (Initializer (Modifiers) (Block)))))",
                ),
            ),
            (
                "class A { sealed static { } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (Initializer (Modifiers) (Block)))))",
                ),
            ),
            (
                "class A { non-sealed static { } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (Initializer (Modifiers) (Block)))))",
                ),
            ),
            (
                "class A { default sealed non-sealed static { } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (Initializer (Modifiers) (Block)))))",
                ),
            ),
            (
                "record R(int a) { default static { } }",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader (RecordComponent (Modifiers) (PrimitiveType))) (ClassBody (Initializer (Modifiers) (Block)))))",
                ),
            ),
            (
                "enum E { ; default { } }",
                Ok(
                    "(CompilationUnit (EnumDecl (Modifiers) (EnumBody (Initializer (Modifiers) (Block)))))",
                ),
            ),
            (
                "class A { Object o = new B() { default { } }; }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ClassType) (VariableDeclarator (NewClass (ClassType) (Arguments) (ClassBody (Initializer (Modifiers) (Block)))))))))",
                ),
            ),
            (
                "void f() { class B { default { } } }",
                Ok(
                    "(CompilationUnit (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (LocalClassDecl (ClassDecl (Modifiers) (ClassBody (Initializer (Modifiers) (Block))))))))",
                ),
            ),
            (
                "class A { default { } int 1; }",
                Err((25, "<identifier> expected")),
            ),
            (
                "interface I { default { } }",
                Err((22, "initializers not allowed in interfaces")),
            ),
            (
                "interface I { sealed static { } }",
                Err((28, "initializers not allowed in interfaces")),
            ),
            (
                "@interface I { default { } }",
                Err((23, "initializers not allowed in interfaces")),
            ),
            (
                "record R(int a) { default { } }",
                Err((26, "instance initializers not allowed in records")),
            ),
            (
                "class A { default {",
                Err((19, "reached end of file while parsing")),
            ),
            (
                "class A { default { int 1; } }",
                Err((20, "not a statement")),
            ),
            (
                "class A { default { int 1; } #",
                Err((20, "not a statement")),
            ),
            (
                "class A { @X default { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { default @X static { } }",
                Err((28, "illegal start of type")),
            ),
            (
                "class A { public default { } }",
                Err((25, "illegal start of type")),
            ),
            (
                "class A { default final { } }",
                Err((24, "illegal start of type")),
            ),
            (
                "class A { default default { } }",
                Err((18, "repeated modifier")),
            ),
            (
                "default { }",
                Err((
                    8,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "class A { non-x class B { } }",
                Err((13, "<identifier> expected")),
            ),
            (
                "class A { int (int a) { } }",
                Err((13, "<identifier> expected")),
            ),
            ("class A { default : }", Err((18, "illegal start of type"))),
            ("class A { default -> }", Err((18, "illegal start of type"))),
            (
                "class A { var @X [] c, d; }",
                Err((10, "'var' is not allowed in a compound declaration")),
            ),
            (
                "class A { var[] @X [] c @X [], d; }",
                Err((10, "'var' is not allowed in a compound declaration")),
            ),
            (
                "class A { var @X [] c[], d; }",
                Err((10, "'var' is not allowed as an element type of an array")),
            ),
            (
                "class A { var[] @X [] c; }",
                Err((10, "'var' is not allowed as an element type of an array")),
            ),
            (
                "class A { final yield @X [] c; }",
                Err((16, "'yield' is not allowed here")),
            ),
            (
                "interface I { sealed[] @X [] c = d; }",
                Err((14, "'sealed' is not allowed here")),
            ),
            ("interface I { record @X [] c; }", Err((28, "= expected"))),
            (
                "record R() { permits @X [] c; }",
                Err((13, "'permits' is not allowed here")),
            ),
            (
                "interface I { {} }",
                Err((14, "initializers not allowed in interfaces")),
            ),
            (
                "record R() { {} }",
                Err((13, "instance initializers not allowed in records")),
            ),
            (
                "record R() { static {} }",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader) (ClassBody (Initializer (Modifiers) (Block)))))",
                ),
            ),
            (
                "record R() { int x; }",
                Err((17, "field declaration must be static (...)")),
            ),
            (
                "record R() { static int x; }",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader) (ClassBody (FieldDecl (Modifiers) (PrimitiveType) (VariableDeclarator)))))",
                ),
            ),
            ("interface I { int x; }", Err((19, "= expected"))),
            (
                "class A { int _ = 1; }",
                Err((14, "underscore not allowed here")),
            ),
            (
                "class A { int a, _[]; }",
                Err((
                    17,
                    "the underscore keyword '_' is not allowed to be followed by brackets",
                )),
            ),
            (
                "class A { int a, _ = 1; }",
                Err((17, "underscore not allowed here (...)")),
            ),
            (
                "interface I { int a = 1, _; }",
                Err((25, "underscore not allowed here (...)")),
            ),
            (
                "class A { int a, _ @B c; }",
                Err((19, "illegal start of type")),
            ),
            (
                "class A { int a, assert; }",
                Err((
                    17,
                    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
                )),
            ),
            ("class A { void f() }", Err((18, "'{' or ';' expected"))),
            (
                "class A { void f(static int x) {} }",
                Err((24, "modifier static not allowed here")),
            ),
            (
                "class A { void f(final int x) {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (FormalParameter (Modifiers) (PrimitiveType))) (Block)))))",
                ),
            ),
            (
                "class A { void f(int x,) {} }",
                Err((23, "illegal start of type")),
            ),
            (
                "class A { void m(var a) {} }",
                Err((17, "'var' is not allowed here")),
            ),
            (
                "class A { void m(var @B a) {} }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void m(var[] @B a) {} }",
                Err((20, "'var' is not allowed here")),
            ),
            (
                "class A { void m(var @B... a) {} }",
                Err((17, "'var' is not allowed here")),
            ),
            (
                "class A { <T> @B var a() {} }",
                Err((17, "'var' is not allowed here")),
            ),
            (
                "class A { void m(int.x a) {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (FormalParameter (Modifiers) (ClassType))) (Block)))))",
                ),
            ),
            (
                "class A { void m(int.x[] a) {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (FormalParameter (Modifiers) (ArrayType (ClassType) (Dimension)))) (Block)))))",
                ),
            ),
            (
                "class A { void m(int.x.y a) {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (FormalParameter (Modifiers) (ClassType (ClassType)))) (Block)))))",
                ),
            ),
            (
                "class A { void m(int.x<T> a) {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (FormalParameter (Modifiers) (ClassType (TypeArguments (ClassType))))) (Block)))))",
                ),
            ),
            (
                "class A { void m(int[].x a) {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (FormalParameter (Modifiers) (ClassType (ArrayType (PrimitiveType) (Dimension))))) (Block)))))",
                ),
            ),
            (
                "class A { void m(A[].x a) {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (FormalParameter (Modifiers) (ClassType (ArrayType (ClassType) (Dimension))))) (Block)))))",
                ),
            ),
            (
                "class A { void m(int.x... a) {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (FormalParameter (Modifiers) (ClassType))) (Block)))))",
                ),
            ),
            (
                "class A { void m(int.x @B ... a) {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (FormalParameter (Modifiers) (ClassType) (Annotation (QualifiedName)))) (Block)))))",
                ),
            ),
            (
                "class A { void m(int.x @B a) {} }",
                Err((23, "illegal start of type")),
            ),
            (
                "class A { void m(int.x @B [] @C ... a) {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (FormalParameter (Modifiers) (ArrayType (ClassType) (Dimension (Annotation (QualifiedName)))) (Annotation (QualifiedName)))) (Block)))))",
                ),
            ),
            (
                "class A { void m(int.x @B [] @C a) {} }",
                Err((29, "illegal start of type")),
            ),
            (
                "class A { void m() { if (o instanceof int.x @B [] @C ... a) {} } }",
                Err((50, "illegal start of type")),
            ),
            (
                "class A { void m() { if (o instanceof int.x @B ... a) {} } }",
                Err((44, "illegal start of type")),
            ),
            (
                "class A { void m(int.x a[]) {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (FormalParameter (Modifiers) (ClassType) (Dimension))) (Block)))))",
                ),
            ),
            (
                "class A { void m(int.x this) {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (ReceiverParameter (Modifiers) (ClassType))) (Block)))))",
                ),
            ),
            ("class A { <T> int x; }", Err((19, "'(' expected"))),
            (
                "class A { void m(int a @B) {} }",
                Err((23, "illegal start of type")),
            ),
            (
                "class A { void m(int a @B [1]) {} }",
                Err((27, "']' expected")),
            ),
            (
                "class A { void m(int @B [1] a) {} }",
                Err((25, "']' expected")),
            ),
            ("class A { int a @B; }", Err((16, "illegal start of type"))),
            ("class A { int a [1]; }", Err((17, "']' expected"))),
            ("class A { int @B [1] a; }", Err((18, "']' expected"))),
            (
                "class A { int f() @B { return a; } }",
                Err((18, "illegal start of type")),
            ),
            (
                "class A { int f() [1] { return a; } }",
                Err((19, "']' expected")),
            ),
            (
                "class A { void f() throws B[] {} }",
                Err((27, "'{' or ';' expected")),
            ),
            (
                "class A { if (a) {} }",
                Err((
                    10,
                    "statements not expected outside of methods and initializers",
                )),
            ),
            ("class A { public {} }", Err((17, "illegal start of type"))),
            ("class A { @A {} }", Err((13, "illegal start of type"))),
            (
                "class A { static {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (Initializer (Modifiers) (Block)))))",
                ),
            ),
            (
                "class A { void f() [] {} }",
                Err((18, "'{' or ';' expected")),
            ),
            ("class A { A() [] {} }", Err((13, "'{' or ';' expected"))),
            (
                "class A { int f() [] {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (PrimitiveType) (FormalParameters) (Dimension) (Block)))))",
                ),
            ),
            (
                "class A { int x, y = 1, z[]; }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (PrimitiveType) (VariableDeclarator) (VariableDeclarator (Literal)) (VariableDeclarator (Dimension))))))",
                ),
            ),
            (
                "class A { void f(int... x, int y) {} }",
                Err((24, "varargs parameter must be the last parameter")),
            ),
            (
                "class A { void f(int @A x) {} }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(A this) {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (ReceiverParameter (Modifiers) (ClassType))) (Block)))))",
                ),
            ),
            (
                "class A { void f(A A.this) {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (ReceiverParameter (Modifiers) (ClassType))) (Block)))))",
                ),
            ),
            (
                "class A { void f(int x[]) {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (FormalParameter (Modifiers) (PrimitiveType) (Dimension))) (Block)))))",
                ),
            ),
            (
                "class A { void f(int x }",
                Err((22, "',', ')', or '[' expected")),
            ),
            (
                "@interface A { int x() default 1; }",
                Ok(
                    "(CompilationUnit (AnnotationTypeDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (PrimitiveType) (FormalParameters) (DefaultValue (Literal))))))",
                ),
            ),
            (
                "@interface A { int x() default 1 }",
                Err((32, "';' expected")),
            ),
            (
                "class A { void f() throws E, F {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (ThrowsClause (ClassType) (ClassType)) (Block)))))",
                ),
            ),
            (
                "class A { <T> @A void f() {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (VoidType (Annotation (QualifiedName))) (FormalParameters) (Block)))))",
                ),
            ),
            (
                "class A { <T> @A A() {} }",
                Err((14, "illegal start of type")),
            ),
            (
                "class A { <T> @Q B() {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ConstructorDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (Annotation (QualifiedName)) (FormalParameters) (Block)))))",
                ),
            ),
            (
                "class A { public @P <T> @Q @R(1) B() {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ConstructorDecl (Modifiers (Annotation (QualifiedName))) (TypeParameters (TypeParameter (Modifiers))) (Annotation (QualifiedName)) (Annotation (QualifiedName) (AnnotationArguments (Literal))) (FormalParameters) (Block)))))",
                ),
            ),
            (
                "class A { <T> @Q \\u0041() {} }",
                Err((14, "illegal start of type")),
            ),
            (
                "class A { class B { <T> @Q B() {} } }",
                Err((24, "illegal start of type")),
            ),
            (
                "class A { class B { <T> @Q A() {} } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ClassDecl (Modifiers) (ClassBody (ConstructorDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (Annotation (QualifiedName)) (FormalParameters) (Block)))))))",
                ),
            ),
            (
                "enum E { X; <T> @Q E() {} }",
                Err((16, "illegal start of type")),
            ),
            (
                "enum E { X; <T> @Q B() {} }",
                Ok(
                    "(CompilationUnit (EnumDecl (Modifiers) (EnumBody (EnumConstant (Modifiers)) (ConstructorDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (Annotation (QualifiedName)) (FormalParameters) (Block)))))",
                ),
            ),
            (
                "enum E { X { <T> @Q E() {} } }",
                Ok(
                    "(CompilationUnit (EnumDecl (Modifiers) (EnumBody (EnumConstant (Modifiers) (ClassBody (ConstructorDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (Annotation (QualifiedName)) (FormalParameters) (Block)))))))",
                ),
            ),
            (
                "class A { Object o = new Object() { <T> @Q A() {} }; }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ClassType) (VariableDeclarator (NewClass (ClassType) (Arguments) (ClassBody (ConstructorDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (Annotation (QualifiedName)) (FormalParameters) (Block)))))))))",
                ),
            ),
            (
                "record R() { <T> @Q B() {} }",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader) (ClassBody (ConstructorDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (Annotation (QualifiedName)) (FormalParameters) (Block)))))",
                ),
            ),
            (
                "record R() { <T> @Q R() {} }",
                Err((17, "illegal start of type")),
            ),
            (
                "record R() { <T> R {} }",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader) (ClassBody (CompactConstructorDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (Block)))))",
                ),
            ),
            (
                "record R() { <T> B {} }",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader) (ClassBody (CompactConstructorDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (Block)))))",
                ),
            ),
            (
                "record R() { <T> @Q B {} }",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader) (ClassBody (CompactConstructorDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (Annotation (QualifiedName)) (Block)))))",
                ),
            ),
            (
                "record R() { public @P <T> @Q @R(1) B {} }",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader) (ClassBody (CompactConstructorDecl (Modifiers (Annotation (QualifiedName))) (TypeParameters (TypeParameter (Modifiers))) (Annotation (QualifiedName)) (Annotation (QualifiedName) (AnnotationArguments (Literal))) (Block)))))",
                ),
            ),
            (
                "record R() { <T> @Q R {} }",
                Err((17, "illegal start of type")),
            ),
            (
                "class A { <T> void f() {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (VoidType) (FormalParameters) (Block)))))",
                ),
            ),
            ("class A { int x }", Err((15, "';' expected"))),
            (
                "class A { int x = ; }",
                Err((18, "illegal start of expression")),
            ),
            ("class A { void x; }", Err((16, "'(' expected"))),
            (
                "class A { void f(int x) = 1; }",
                Err((23, "'{' or ';' expected")),
            ),
            (
                "class A { var x = 1; }",
                Err((10, "'var' is not allowed here")),
            ),
            ("class A { int f(), g; }", Err((17, "'{' or ';' expected"))),
            (
                "class A { B() {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ConstructorDecl (Modifiers) (FormalParameters) (Block)))))",
                ),
            ),
            ("interface I { I() {} }", Err((15, "<identifier> expected"))),
            ("class A { void f() { int _; } }", Err((26, "= expected"))),
            (
                "class A { void f() { var x = 1, y = 2; } }",
                Err((21, "'var' is not allowed in a compound declaration")),
            ),
            (
                "class A { A.B x; }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ClassType) (VariableDeclarator)))))",
                ),
            ),
            (
                "class A { void f(List<@A(new int[] @B {}) String> y) {} }",
                Err((35, "illegal start of type")),
            ),
            (
                "class A { ; }",
                Ok("(CompilationUnit (ClassDecl (Modifiers) (ClassBody (EmptyDecl))))"),
            ),
            (
                "class A { void f(A ... A.this) {} }",
                Err((29, "varargs notation not allowed on receiver parameter")),
            ),
            (
                "class A { int x, _; }",
                Err((17, "underscore not allowed here (...)")),
            ),
            (
                "class A { int x = 1, y; }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (PrimitiveType) (VariableDeclarator (Literal)) (VariableDeclarator)))))",
                ),
            ),
            (
                "class A { int[] x = {1, {2}}; }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ArrayType (PrimitiveType) (Dimension)) (VariableDeclarator (ArrayInitializer (Literal) (ArrayInitializer (Literal))))))))",
                ),
            ),
            (
                "class A { void f() { for (int x : xs) {} } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ForEachStmt (LocalVariableDecl (Modifiers) (PrimitiveType)) (Name) (Block)))))))",
                ),
            ),
            (
                "class A { void f() { try (A a = b) {} } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ClassType) (Name))) (Block)))))))",
                ),
            ),
            (
                "class A { void f() { int x[] = {}; } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (LocalVariableDecl (Modifiers) (PrimitiveType) (VariableDeclarator (Dimension) (ArrayInitializer))))))))",
                ),
            ),
            (
                "class A { void f() { var x[] = 1; } }",
                Err((21, "'var' is not allowed as an element type of an array")),
            ),
            (
                "class A { void f() { for (var x[] : xs) {} } }",
                Err((26, "'var' is not allowed as an element type of an array")),
            ),
            (
                "class A { void f() { try (var x[] = a) {} } }",
                Err((26, "'var' is not allowed as an element type of an array")),
            ),
            (
                "class A { void f() { int x = 1, _; } }",
                Err((33, "= expected")),
            ),
            (
                "class A { int f()[] { return null; } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (PrimitiveType) (FormalParameters) (Dimension) (Block (ReturnStmt (Literal)))))))",
                ),
            ),
            (
                "interface I { int x = 1; void f(); default void g() {} }",
                Ok(
                    "(CompilationUnit (InterfaceDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (PrimitiveType) (VariableDeclarator (Literal))) (MethodDecl (Modifiers) (VoidType) (FormalParameters)) (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block)))))",
                ),
            ),
            (
                "class A { int x",
                Err((15, "reached end of file while parsing")),
            ),
            (
                "class A { void f(int x) throws }",
                Err((30, "<identifier> expected")),
            ),
            (
                "class A { void f(final @A int... x) {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (FormalParameter (Modifiers (Annotation (QualifiedName))) (PrimitiveType))) (Block)))))",
                ),
            ),
            (
                "class A { void f(@A A this) {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (ReceiverParameter (Modifiers (Annotation (QualifiedName))) (ClassType))) (Block)))))",
                ),
            ),
            (
                "class A { void f() { try (A = b) {} } }",
                Err((
                    28,
                    "the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable",
                )),
            ),
            (
                "class A { A(int x) throws E {} }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ConstructorDecl (Modifiers) (FormalParameters (FormalParameter (Modifiers) (PrimitiveType))) (ThrowsClause (ClassType)) (Block)))))",
                ),
            ),
            (
                "class A { void f(int) {} }",
                Err((20, "<identifier> expected")),
            ),
        ];
        for (source, expected) in cases {
            let result = crate::parser::parse(source)
                .map(|unit| crate::parser::syntax::Node::from(&unit).to_string());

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
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_member_of_a_selected_type_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 32] = [
            (
                "class A { int.x y; }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ClassType) (VariableDeclarator)))))",
                ),
            ),
            (
                "class A { B[].@X c y; }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ClassType (ArrayType (ClassType) (Dimension)) (Annotation (QualifiedName))) (VariableDeclarator)))))",
                ),
            ),
            (
                "class A { int.F @X [] c, d; }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ArrayType (ClassType) (Dimension (Annotation (QualifiedName)))) (VariableDeclarator) (VariableDeclarator)))))",
                ),
            ),
            (
                "class A { int.x y[] = { 1 }; }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ClassType) (VariableDeclarator (Dimension) (ArrayInitializer (Literal)))))))",
                ),
            ),
            (
                "class A { @X int.y c; }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers (Annotation (QualifiedName))) (ClassType) (VariableDeclarator)))))",
                ),
            ),
            (
                "class A { var[].c var; }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ClassType (ArrayType (ClassType) (Dimension))) (VariableDeclarator)))))",
                ),
            ),
            (
                "class A { var[].c y, z; }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ClassType (ArrayType (ClassType) (Dimension))) (VariableDeclarator) (VariableDeclarator)))))",
                ),
            ),
            (
                "class A { var[].c y[]; }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ClassType (ArrayType (ClassType) (Dimension))) (VariableDeclarator (Dimension))))))",
                ),
            ),
            (
                "class A { yield[].c y; }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ClassType (ArrayType (ClassType) (Dimension))) (VariableDeclarator)))))",
                ),
            ),
            (
                "class A { int.x<D>[] f() { } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension)) (FormalParameters) (Block)))))",
                ),
            ),
            (
                "class A { int.x f()[] { } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (ClassType) (FormalParameters) (Dimension) (Block)))))",
                ),
            ),
            (
                "class A { <T> @X B[].y f() { } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (ClassType (ArrayType (ClassType (Annotation (QualifiedName))) (Dimension))) (FormalParameters) (Block)))))",
                ),
            ),
            (
                "interface I { int.x y = 1; }",
                Ok(
                    "(CompilationUnit (InterfaceDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ClassType) (VariableDeclarator (Literal))))))",
                ),
            ),
            (
                "@interface I { int.x y() default 1; }",
                Ok(
                    "(CompilationUnit (AnnotationTypeDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (ClassType) (FormalParameters) (DefaultValue (Literal))))))",
                ),
            ),
            (
                "record R() { static B[].c y; }",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader) (ClassBody (FieldDecl (Modifiers) (ClassType (ArrayType (ClassType) (Dimension))) (VariableDeclarator)))))",
                ),
            ),
            ("class A { int.x y z; }", Err((17, "';' expected"))),
            ("class A { int.x y 1; }", Err((17, "';' expected"))),
            ("class A { int.x y() 1 }", Err((19, "'{' or ';' expected"))),
            ("class A { int.x 1; }", Err((15, "<identifier> expected"))),
            ("class A { int.x; }", Err((15, "<identifier> expected"))),
            ("class A { int.1 y; }", Err((13, "<identifier> expected"))),
            (
                "class A { a<b>[].c x; }",
                Err((16, "<identifier> expected")),
            ),
            (
                "class A { int.x[].y z; }",
                Err((17, "<identifier> expected")),
            ),
            (
                "class A { int.x @X y; }",
                Err((16, "illegal start of type")),
            ),
            ("class A { int.x[1] y; }", Err((16, "']' expected"))),
            ("class A { <T> int.x y; }", Err((21, "'(' expected"))),
            ("interface I { int.x y; }", Err((21, "= expected"))),
            (
                "record R() { int.x y; }",
                Err((19, "field declaration must be static (...)")),
            ),
            (
                "class A { var[] y; }",
                Err((13, "'var' is not allowed here")),
            ),
            (
                "class A { var[] y() { } }",
                Err((13, "'var' is not allowed here")),
            ),
            (
                "class A { int.x _; }",
                Err((16, "underscore not allowed here")),
            ),
            (
                "class A { int.x",
                Err((15, "reached end of file while parsing")),
            ),
        ];
        for (source, expected) in cases {
            assert_eq!(
                crate::parser::parse(source)
                    .map(|unit| crate::parser::syntax::Node::from(&unit).to_string()),
                expected
                    .map(str::to_owned)
                    .map_err(|(offset, message)| ParseError::Diagnostic(Diagnostic {
                        offset,
                        message: message.to_owned(),
                    })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_name_javac_refuses_for_a_parameter_then_returns_javac_s_error() {
        let cases = [
            (
                "class A { void f(A... this) {} }",
                (26, "varargs notation not allowed on receiver parameter"),
            ),
            (
                "class A { void f(A... b.C) {} }",
                (25, "varargs notation not allowed on receiver parameter"),
            ),
            (
                "class A { void f(A... b.C[]) {} }",
                (25, "varargs notation not allowed on receiver parameter"),
            ),
            (
                "class A { void f(A this[]) {} }",
                (
                    23,
                    "legacy array notation not allowed on receiver parameter",
                ),
            ),
            (
                "class A { void f(A b.C[]) {} }",
                (
                    22,
                    "legacy array notation not allowed on receiver parameter",
                ),
            ),
            (
                "class A { void f(A b.C) {} }",
                (22, "wrong receiver parameter name"),
            ),
            (
                "class A { void f(A this.b) {} }",
                (25, "wrong receiver parameter name"),
            ),
            (
                "class A { void f(A _) {} }",
                (19, "underscore not allowed here"),
            ),
            (
                "class A { void f(A _.this) {} }",
                (19, "underscore not allowed here"),
            ),
            (
                "class A { void f(A b._) {} }",
                (21, "underscore not allowed here"),
            ),
            (
                "class A { void f(A b.int) {} }",
                (21, "<identifier> expected"),
            ),
            (
                "class A { void f(A b.enum) {} }",
                (
                    21,
                    "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
                ),
            ),
            (
                "class A { void f(int a, A this) {} }",
                (
                    26,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                ),
            ),
            (
                "class A { void f(int a, A b.this) {} }",
                (
                    28,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                ),
            ),
            (
                "class A { void f(int a, A... this) {} }",
                (
                    29,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                ),
            ),
            (
                "class A { void f(int a, A this[]) {} }",
                (
                    26,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                ),
            ),
            (
                "class A { void f(int a, A _) {} }",
                (26, "underscore not allowed here"),
            ),
            (
                "class A { void f(int a, A b.C []) {} }",
                (29, "',', ')', or '[' expected"),
            ),
            (
                "class A { void f(int a, A assert.c) {} }",
                (
                    26,
                    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
                ),
            ),
        ];
        for (source, (offset, message)) in cases {
            let result = crate::parser::parse(source).map(|_| source);

            assert_eq!(
                result,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned(),
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_name_around_the_first_formal_parameter_then_returns_javac_s_result() {
        let cases: [(&str, Option<(usize, &str)>); 86] = [
            (
                "class A { void f(A<@X((int a) -> 1) B> this) { } }",
                Some((
                    39,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "class A { void f(A.@X((int a) -> 1) B this) { } }",
                Some((
                    38,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            ("class A { void f(A.@X((a) -> 1) B this) { } }", None),
            (
                "class A { void f(@X((, b) -> 1) int c) { } }",
                Some((21, "<identifier> expected")),
            ),
            (
                "class A { void f(@X((a, , b) -> 1) int c, int d) { } }",
                Some((23, "<identifier> expected")),
            ),
            (
                "class A { void f(@X(() -> (, b) -> 1) int c) { } }",
                Some((27, "<identifier> expected")),
            ),
            (
                "class A { void f(final @X((, b) -> 1) int c) { } }",
                Some((27, "<identifier> expected")),
            ),
            (
                "class A { void f(A<@Y((, b) -> 1) B> c) { } }",
                Some((23, "<identifier> expected")),
            ),
            (
                "class A { void f(int @Y((, b) -> 1) [] c) { } }",
                Some((25, "<identifier> expected")),
            ),
            (
                "class A { A(@X((, b) -> 1) int c) { } }",
                Some((16, "<identifier> expected")),
            ),
            (
                "interface A { void f(@X((, b) -> 1) A... c); }",
                Some((25, "<identifier> expected")),
            ),
            (
                "class A { void f(@X(new B() { int e = (, b) -> 1; }) int c) { } }",
                Some((39, "<identifier> expected")),
            ),
            (
                "class A { void f(@X((, b) -> 1) A this, int d) { } }",
                Some((21, "<identifier> expected")),
            ),
            (
                "class A { void f(@X((a, this) -> 1) int c) { } }",
                Some((24, "<identifier> expected")),
            ),
            ("class A { void f(int c, @X((, b) -> 1) int d) { } }", None),
            (
                "class A { void f(@X(new B() { void g(int d) { } int e = (, b) -> 1; }) int c) { } }",
                None,
            ),
            (
                "class A { void f(@X((int c) -> (, b) -> 1) int d) { } }",
                None,
            ),
            ("record A(@X((, b) -> 1) int c) { }", None),
            ("class A { Object o = (@X((, b) -> 1) int c) -> 1; }", None),
            (
                "class A { void f(@X((this, b) -> 1) int c) { } }",
                Some((25, "')' expected")),
            ),
            (
                "class A { void f(@X(new B() { void g() { } int e = (, b) -> 1; }) int c) { } }",
                Some((52, "<identifier> expected")),
            ),
            (
                "class A { void f(@X(() -> (, b) -> 1) int c) { } int d = (, b) -> 1; }",
                Some((27, "<identifier> expected")),
            ),
            ("class A { void f(int c) { } int d = (, b) -> 1; }", None),
            (
                "class A { void f(@X(new B() { int d() default 1; int this; }) int c) { } }",
                None,
            ),
            ("class A { void f(@X((a, _) -> 1) int c) { } }", None),
            (
                "class A { void f(@X((a, _[]) -> 1) int c) { } }",
                Some((22, "')' expected")),
            ),
            (
                "class A { void f(@X((a, assert) -> 1) int c) { } }",
                Some((
                    24,
                    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "class A { void f(@X((a, 1) -> 1) int c) { } }",
                Some((23, "<identifier> expected")),
            ),
            (
                "class A { void f(@X((a, b.c) -> 1) int c) { } }",
                Some((24, "<identifier> expected")),
            ),
            (
                "class A { void f(@X((a, b.this) -> 1) int c) { } }",
                Some((24, "<identifier> expected")),
            ),
            (
                "class A { void f(@X((a, this.b) -> 1) int c) { } }",
                Some((24, "<identifier> expected")),
            ),
            (
                "class A { void f(@X((a, this",
                Some((24, "reached end of file while parsing")),
            ),
            (
                "class A { Object o = (a, b.c",
                Some((25, "reached end of file while parsing")),
            ),
            (
                "class A { void f(@X((a @Y, b) -> 1) int c) { } }",
                Some((23, "illegal start of expression")),
            ),
            (
                "class A { void f(@X(new B() { int a, this; }) int c) { } }",
                None,
            ),
            (
                "class A { void f(@X(new B() { void this() { } int this() { } }) int c) { } }",
                None,
            ),
            (
                "class A { void f(int a, @X(this::this) int c) { } }",
                Some((
                    33,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            ("class A { void f(@X(this::this) int c) { } }", None),
            ("class A { void f(@X(this.this()) int c) { } }", None),
            ("class A { void f(@X(this.this) int c) { } }", None),
            ("class A { void f(@X(super.<B>this()) int c) { } }", None),
            (
                "class A { void f(@X(a.<B>this()) int c) { } }",
                Some((25, "illegal start of expression")),
            ),
            (
                "class A { void f(@X(a.this()) int c) { } }",
                Some((26, "')' expected")),
            ),
            ("class A { void f(@X(a().this) int c) { } }", None),
            (
                "class A { void f(@X(this = 1) int c) { } }",
                Some((24, "')' expected")),
            ),
            ("class A { void f(@X(new a.this()) int c) { } }", None),
            ("class A { void f(@X(a.new this()) int c) { } }", None),
            ("class A { void f(@a.this int c) { } }", None),
            ("class A { void f(a.this c) { } }", None),
            (
                "class A { void f(this c) { } }",
                Some((17, "illegal start of type")),
            ),
            (
                "class A { void f(A<this> c) { } }",
                Some((19, "illegal start of type")),
            ),
            (
                "class A { void f(a.b.this) { } }",
                Some((25, "<identifier> expected")),
            ),
            (
                "class A { void f(@X(new B() { class this<this> { } }) int c) { } }",
                None,
            ),
            (
                "class A { void f(@X(new B() { enum E { this } }) int c) { } }",
                Some((39, "enum constant expected here")),
            ),
            (
                "class A { void f(@X(new B() { void g() throws this { } }) int c) { } }",
                None,
            ),
            (
                "class A { void f(@X(a instanceof A(B this)) int c) { } }",
                None,
            ),
            (
                "class A { void f(@X(a instanceof A this) int c) { } }",
                Some((34, "')' expected")),
            ),
            (
                "class A { void f(@X(() -> { this a; }) int c) { } }",
                Some((28, "not a statement")),
            ),
            (
                "class A { void f(@X(() -> { a.this b; }) int c) { } }",
                Some((29, "not a statement")),
            ),
            (
                "class A { void f(@X(() -> { this.@Y() b.c(); }) int c) { } }",
                Some((33, "<identifier> expected")),
            ),
            (
                "class A { void f(@X(() -> { final A this = 1; }) int c) { } }",
                None,
            ),
            (
                "class A { void f(@X(() -> { try (final A this = b) { } }) int c) { } }",
                None,
            ),
            (
                "class A { void f(@X(() -> { try { } catch (E this) { } }) int c) { } }",
                None,
            ),
            (
                "class A { void f(@X(() -> { try { } catch (E this @Y []) { } }) int c) { } }",
                Some((49, "')' expected")),
            ),
            (
                "class A { void f(@X(() -> { try { } catch (final E this @Y [] []) { } }) int c) { } }",
                Some((55, "')' expected")),
            ),
            (
                "class A { void f(@X(() -> { try { } catch (E | F this @Y []) { } }) int c) { } }",
                Some((53, "')' expected")),
            ),
            (
                "class A { void f(@X(() -> { try { } catch (E a @Y []) { } }) int c) { } }",
                None,
            ),
            (
                "class A { void f(@X(() -> { try { } catch (E this[]) { } }) int c) { } }",
                Some((
                    49,
                    "legacy array notation not allowed on receiver parameter",
                )),
            ),
            (
                "class A { void f(@X(() -> { try { } catch (E a.b) { } }) int c) { } }",
                Some((48, "wrong receiver parameter name")),
            ),
            (
                "class A { void f(@X(() -> { try { } catch (E a.b[]) { } }) int c) { } }",
                Some((
                    48,
                    "legacy array notation not allowed on receiver parameter",
                )),
            ),
            (
                "class A { void f(@X(() -> { try { } catch (E a.this[]) { } }) int c) { } }",
                Some((
                    51,
                    "legacy array notation not allowed on receiver parameter",
                )),
            ),
            (
                "class A { void f() { try { } catch (E this) { } } }",
                Some((
                    38,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "class A { void f() { try { } catch (E a.b[]) { } } }",
                Some((41, "')' expected")),
            ),
            (
                "class A { void f(@X(() -> { a.@Y((int q) -> 1) b.c().this(); }) int c) { } }",
                Some((
                    53,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "class A { void f(@X(() -> { a.@Y((q) -> 1) b.c().this(); }) int c) { } }",
                None,
            ),
            (
                "class A { void f(@X((int a) -> 1) A this) { } }",
                Some((
                    36,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "class A { void f(@X((int a) -> 1) A... this) { } }",
                Some((
                    39,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            ("class A { void f(@X((int a) -> 1) A b.c) { } }", None),
            (
                "class A { void f(@X((int a) -> 1) A b.c[]) { } }",
                Some((39, "',', ')', or '[' expected")),
            ),
            (
                "class A { void f(@X(() -> 1) A b.c) { } }",
                Some((34, "wrong receiver parameter name")),
            ),
            ("class A { void f(@X(() -> 1) A this) { } }", None),
            ("class A { void f(@X((a, b) -> 1) A this) { } }", None),
            (
                "class A { void f(@X(new B() { void g(A this) { } }) A this) { } }",
                Some((
                    54,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "class A { void f(@X(new B() { void g() { } }) A this) { } }",
                None,
            ),
            (
                "class A { void f(@X(new B() { record R(int a) { } }) A this) { } }",
                Some((
                    55,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "class A { void f(@X(new B() { record R() { } }) A this) { } }",
                None,
            ),
        ];
        for (source, refused) in cases {
            let result = crate::parser::parse(source).map(|_| ());

            assert_eq!(
                result,
                refused.map_or(Ok(()), |(offset, message)| {
                    Err(ParseError::Diagnostic(Diagnostic {
                        offset,
                        message: message.to_owned(),
                    }))
                }),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_refusal_in_or_behind_a_qualified_name_of_a_parameter_then_returns_javac_s_error()
     {
        let cases = [
            (
                "class A { void f(int a, A this.a) { } }",
                (
                    26,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                ),
            ),
            (
                "class A { void f(int a, A a.this) { } }",
                (
                    28,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                ),
            ),
            (
                "class A { void f(int a, A a.this.b) { } }",
                (
                    28,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                ),
            ),
            (
                "class A { void f(int a, A this) { } }",
                (
                    26,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                ),
            ),
            (
                "class A { void f(int a, A this.this) { } }",
                (
                    26,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                ),
            ),
            (
                "class A { void f(int a, A b.c[]) { } }",
                (29, "',', ')', or '[' expected"),
            ),
            (
                "class A { void f(int a, A b.c @X []) { } }",
                (29, "',', ')', or '[' expected"),
            ),
            (
                "class A { void f(int a, A b.c @X) { } }",
                (29, "',', ')', or '[' expected"),
            ),
            (
                "class A { void f(int a, A a.@X b) { } }",
                (28, "<identifier> expected"),
            ),
            (
                "class A { void f(int a, A a.enum) { } }",
                (
                    28,
                    "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
                ),
            ),
            (
                "class A { void f(int a, A a._) { } }",
                (28, "underscore not allowed here"),
            ),
            (
                "class A { void f(int a, A _.a) { } }",
                (26, "underscore not allowed here"),
            ),
            (
                "class A { void f(int a, A a.assert) { } }",
                (
                    28,
                    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
                ),
            ),
            (
                "class A { void f(int a, A a.class) { } }",
                (28, "<identifier> expected"),
            ),
            (
                "class A { void f(int a, A a.) { } }",
                (28, "<identifier> expected"),
            ),
            (
                "class A { void f(int a, A a.<T>b) { } }",
                (28, "<identifier> expected"),
            ),
            (
                "class A { void f(int a, A b.c.) { } }",
                (30, "<identifier> expected"),
            ),
            (
                "class A { void f(int a, A b.c = 1) { } }",
                (29, "',', ')', or '[' expected"),
            ),
            (
                "class A { void f(int a, A b.c d) { } }",
                (29, "',', ')', or '[' expected"),
            ),
            (
                "class A { void f(int a, A b.c; int d) { } }",
                (29, "',', ')', or '[' expected"),
            ),
            (
                "class A { void f(int a, var b.c) { } }",
                (24, "'var' is not allowed here"),
            ),
            (
                "class A { void f(@X(new C() { void g() { } }) A b.c) { } }",
                (51, "wrong receiver parameter name"),
            ),
            (
                "class A { void f(int a, @X(new C() { void g(A b.this) { } }) A b.this) { } }",
                (
                    65,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                ),
            ),
            (
                "class A { void f(int a, A... b.c[]) { } }",
                (32, "',', ')', or '[' expected"),
            ),
            (
                "class A { void f(int a, A... b.c d) { } }",
                (32, "',', ')', or '[' expected"),
            ),
            (
                "class A { void f(int a, A... b.c",
                (32, "reached end of file while parsing"),
            ),
            (
                "class A { void f(int a, A... b.",
                (31, "reached end of file while parsing"),
            ),
            (
                "class A { void f(int a, A... b.this) { } }",
                (
                    31,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                ),
            ),
            (
                "class A { void f(@X((int a) -> 1) A... b.c[]) { } }",
                (42, "',', ')', or '[' expected"),
            ),
            (
                "class A { void f(@X((int a) -> 1) A... b.c d) { } }",
                (42, "',', ')', or '[' expected"),
            ),
            (
                "class A { void f(@X((int a) -> 1) A... b.c",
                (42, "reached end of file while parsing"),
            ),
            (
                "class A { void f(A... b.c) { } }",
                (25, "varargs notation not allowed on receiver parameter"),
            ),
            (
                "class A { void f(A... b.c[]) { } }",
                (25, "varargs notation not allowed on receiver parameter"),
            ),
            (
                "class A { void f(A... b.this) { } }",
                (28, "varargs notation not allowed on receiver parameter"),
            ),
            (
                "class A { void f(int a, A",
                (25, "reached end of file while parsing"),
            ),
            (
                "class A { void f(int a, A b",
                (27, "reached end of file while parsing"),
            ),
            (
                "class A { void f(int a, A b.",
                (28, "reached end of file while parsing"),
            ),
            (
                "class A { void f(int a, A b.c",
                (29, "reached end of file while parsing"),
            ),
            (
                "class A { void f(int a, A b.c[",
                (29, "',', ')', or '[' expected"),
            ),
            (
                "class A { void f(int a, A b.c,",
                (30, "reached end of file while parsing"),
            ),
            (
                "class A { void f(int a, A b.c)",
                (30, "reached end of file while parsing"),
            ),
            (
                "class A { void f(int a, A b.c) {",
                (32, "reached end of file while parsing"),
            ),
            (
                "class A { void f(int a, A b.c) { }",
                (34, "reached end of file while parsing"),
            ),
            (
                "class A { void f(int a, A b.c /* c",
                (30, "unclosed comment"),
            ),
            (
                "class A { void f(int a, A b.c #",
                (30, "illegal character: '#'"),
            ),
            (
                "class A { void f(int a, A b.c) { x = ; } }",
                (37, "illegal start of expression"),
            ),
            (
                "class A { void f(int a, A b.c) { } int }",
                (38, "<identifier> expected"),
            ),
        ];
        for (source, (offset, message)) in cases {
            let result = crate::parser::parse(source).map(|_| source);

            assert_eq!(
                result,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned(),
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_qualified_name_behind_an_ellipsis_then_returns_no_tree_without_the_ellipsis()
     {
        let cases = [
            "class A { void f(int a, A... b.c) { } }",
            "class A { void f(int a, A @X ... b.c) { } }",
            "class A { void f(@X((int a) -> 1) A... b.c) { } }",
        ];
        for source in cases {
            let result = crate::parser::parse(source);

            assert!(matches!(result, Err(ParseError::Diagnostic(_))), "{source}");
        }
    }

    #[test]
    fn when_parse_with_names_before_the_name_of_a_variable_then_returns_a_tree_or_javac_s_error() {
        let refused = "',', ')', or '[' expected";
        let last = "varargs parameter must be the last parameter";
        let cases: [Case; 27] = [
            (
                "class A { void f() { try { } catch (E a.b) { } } }",
                Ok("accepted"),
            ),
            (
                "class A { void f() { try { } catch (final E | F a.b.c) { } } }",
                Ok("accepted"),
            ),
            (
                "class A { void f() { try { } catch (E a.b @X []) { } } }",
                Err((41, "')' expected")),
            ),
            (
                "class A { void f(@X(() -> { try { } catch (E a.this) { } }) int c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(@X(() -> { try { } catch (E this.this) { } }) int c) { } }",
                Ok("accepted"),
            ),
            ("record A(int c, int a.b) { }", Ok("accepted")),
            ("record A(int c, int... a.b) { }", Ok("accepted")),
            ("record A(int c, int a.b[]) { }", Err((23, refused))),
            ("record A(int c, int... a.b[]) { }", Err((26, refused))),
            ("record A(int c, int... a.b, int d) { }", Err((23, last))),
            ("record A(int a.b) { }", Err((16, refused))),
            ("record A(int... a.b) { }", Err((19, refused))),
            ("record A(int a.b, int c) { }", Err((16, refused))),
            ("record A(int a.b[]) { }", Err((16, refused))),
            (
                "class A { Object o = (int c, int a.b) -> 1; }",
                Ok("accepted"),
            ),
            (
                "class A { Object o = (int c, final int... a.b) -> 1; }",
                Ok("accepted"),
            ),
            (
                "class A { Object o = (var c, var a.b) -> 1; }",
                Ok("accepted"),
            ),
            (
                "class A { Object o = (int c, int a.b[]) -> 1; }",
                Err((36, refused)),
            ),
            (
                "class A { Object o = (int c, int... a.b[]) -> 1; }",
                Err((39, refused)),
            ),
            (
                "class A { Object o = (int c, int... a.b, int d) -> 1; }",
                Err((36, last)),
            ),
            (
                "class A { Object o = (int c, var a.b) -> 1; }",
                Err((21, "invalid lambda parameter declaration (...)")),
            ),
            (
                "class A { Object o = (var c, var[] a.b) -> 1; }",
                Err((35, "'var' is not allowed as an element type of an array")),
            ),
            (
                "class A { Object o = (int c, d, int a.b) -> 1; }",
                Err((21, "invalid lambda parameter declaration (...)")),
            ),
            ("class A { Object o = (int a.b) -> 1; }", Err((29, refused))),
            (
                "class A { Object o = (var a.b, int c) -> 1; }",
                Err((29, refused)),
            ),
            (
                "class A { Object o = (int a.b[]) -> 1; }",
                Err((29, refused)),
            ),
            (
                "class A { Object o = (final int... a.b, int c) -> 1; }",
                Err((35, last)),
            ),
        ];
        for (source, expected) in cases {
            assert_eq!(
                crate::parser::parse(source).map(|_| "accepted"),
                expected.map_err(|(offset, message)| ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned(),
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_around_with_the_names_before_a_name_then_returns_them_before_it_without_dimensions() {
        let cases = [
            ("b.c", vec!["b", ".", "c"]),
            ("b.c.d.e", vec!["b", ".", "c", ".", "d", ".", "e"]),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let (names, name) = Parser::from(&scanned)
                .read(VariableName)
                .expect("the names read");

            let read = DimensionsOrQualifier::Qualifier(names.expect("a name stands before it"));

            assert_eq!(Box::<[Dimension]>::from(read.clone()).len(), 0, "{source}");
            let names: Vec<&str> = read
                .around(Some(name))
                .into_iter()
                .map(|piece| match piece {
                    Piece::Token(lexeme) => &source[lexeme.token.start..lexeme.token.end],
                    Piece::Tree(_) => panic!("the names are tokens: {source}"),
                })
                .collect();
            assert_eq!(names, expected, "{source}");
        }
    }

    #[test]
    fn when_around_with_dimensions_then_returns_them_behind_the_name() {
        let cases = [
            ("a", vec!["a"]),
            ("a[]", vec!["a", "2"]),
            ("a[] @B []", vec!["a", "2", "3"]),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let (name, dimensions) = Parser::from(&scanned)
                .read(Seq(Name, DIMENSIONS))
                .expect("the name reads");

            let read = DimensionsOrQualifier::Dimensions(dimensions);

            let shown = |pieces: Vec<Piece>| -> Vec<String> {
                pieces
                    .into_iter()
                    .map(|piece| match piece {
                        Piece::Token(lexeme) => {
                            source[lexeme.token.start..lexeme.token.end].to_owned()
                        }
                        Piece::Tree(tree) => tree.children.len().to_string(),
                    })
                    .collect()
            };
            assert_eq!(shown(read.clone().around(Some(name))), expected, "{source}");
            assert_eq!(shown(read.around(None)), expected[1..], "{source}");
        }
    }

    #[test]
    fn when_formal_parameters_with_qualified_names_then_returns_each_with_its_qualifier() {
        let cases = [
            ("(A a, A b)", vec![vec!["a"], vec!["b"]]),
            ("(A a, A b.c)", vec![vec!["a"], vec!["b", ".", "c"]]),
            (
                "(A this, A b.c.d, A e)",
                vec![vec!["this"], vec!["b", ".", "c", ".", "d"], vec!["e"]],
            ),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let read = Parser::from(&scanned)
                .read(FormalParametersGrammar)
                .expect("the parameters read");

            let names: Vec<Vec<&str>> = read
                .parameters
                .into_iter()
                .flat_map(|(first, rest)| {
                    std::iter::once(first).chain(rest.into_iter().map(|(_, later)| later))
                })
                .map(|parameter| match parameter {
                    super::Parameter::Formal { name, .. } => vec![name],
                    super::Parameter::Receiver {
                        qualifier, this, ..
                    } => qualifier
                        .into_iter()
                        .flat_map(|(name, dot)| [name, dot])
                        .chain([this])
                        .collect(),
                })
                .map(|names: Vec<Lexeme>| {
                    names
                        .into_iter()
                        .map(|name| &source[name.token.start..name.token.end])
                        .collect()
                })
                .collect();
            assert_eq!(names, expected, "{source}");
        }
    }

    #[test]
    fn when_parse_with_a_word_javac_refuses_as_the_name_of_a_member_then_returns_javac_s_error() {
        let cases: [Case; 40] = [
            (
                "class A { int this; }",
                Err((
                    14,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "class A { int assert; }",
                Err((
                    14,
                    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "class A { int enum; }",
                Err((
                    14,
                    "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "class A { void this() { } }",
                Err((
                    15,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "class A { void assert() { } }",
                Err((
                    15,
                    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "class A { void enum() { } }",
                Err((
                    15,
                    "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "class A { void _() { } }",
                Err((15, "underscore not allowed here")),
            ),
            (
                "class A { A enum[ = y; }",
                Err((
                    12,
                    "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "class A { A assert[ = y; }",
                Err((
                    12,
                    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "class A { A this.this; }",
                Err((
                    12,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "class A { <T> int this; }",
                Err((
                    18,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "class A { <T> void enum; }",
                Err((
                    19,
                    "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "class A { <T> A assert() { } }",
                Err((
                    16,
                    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "class A { @B int assert() { } }",
                Err((
                    17,
                    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "class A { public static final int enum = 1; }",
                Err((
                    34,
                    "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "interface A { int enum = 1; }",
                Err((
                    18,
                    "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "enum A { X; int this; }",
                Err((
                    16,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "record A(int a) { static int this; }",
                Err((
                    29,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "@interface A { int assert() default 1; }",
                Err((
                    19,
                    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "class A { Object o = new Object() { int enum; }; }",
                Err((
                    40,
                    "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "class A { void f() { class B { int this; } } }",
                Err((
                    35,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "class A { int this #",
                Err((
                    14,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "class A { int this \"",
                Err((
                    14,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "class A { int enum",
                Err((
                    14,
                    "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "class A { void assert",
                Err((
                    15,
                    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
                )),
            ),
            ("class A { int super; }", Err((13, "<identifier> expected"))),
            ("class A { int int; }", Err((13, "<identifier> expected"))),
            ("class A { int void; }", Err((13, "<identifier> expected"))),
            ("class A { int true; }", Err((13, "<identifier> expected"))),
            ("class A { int 1; }", Err((13, "<identifier> expected"))),
            ("class A { int if; }", Err((13, "<identifier> expected"))),
            (
                "class A { void super() { } }",
                Err((14, "<identifier> expected")),
            ),
            ("class A { int non-sealed; }", Err((17, "';' expected"))),
            (
                "class A { void non-sealed() { } }",
                Err((18, "'(' expected")),
            ),
            (
                "class A { int var, yield, record, sealed, permits, when; }",
                Ok("class A { int var, yield, record, sealed, permits, when; }"),
            ),
            (
                "class A { void var() { } void yield() { } void record() { } void sealed() { } void permits() { } void when() { } }",
                Ok(
                    "class A { void var() { } void yield() { } void record() { } void sealed() { } void permits() { } void when() { } }",
                ),
            ),
            (
                "class A { void f(@B(new C() { int this; void this() { } }) int a) { } }",
                Ok("class A { void f(@B(new C() { int this; void this() { } }) int a) { } }"),
            ),
            (
                "class A { void f(int a, @B(new C() { void this() { } }) int b) { } }",
                Err((
                    42,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "class A { int \\u0074his; }",
                Err((
                    14,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "class A { void \\u0065num() { } }",
                Err((
                    15,
                    "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
                )),
            ),
        ];
        for (source, expected) in cases {
            let result = crate::parser::parse(source).map(|_| source);

            assert_eq!(
                result,
                expected.map_err(|(offset, message): (usize, &str)| {
                    ParseError::Diagnostic(Diagnostic {
                        offset,
                        message: message.to_owned(),
                    })
                }),
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_member_named_this_outside_the_first_formal_parameter_then_returns_an_error()
     {
        let cases = [
            "class A { int this; }",
            "class A { void this() { } }",
            "class A { void f(int c) { } int this; }",
            "class A { void f(int b, @X(new B() { int this; }) int c) { } }",
            "class A { void f(@X((int a) -> { new B() { int this; }; }) int c) { } }",
        ];
        for source in cases {
            let result = crate::parser::parse(source).map(|_| ());

            assert!(matches!(result, Err(ParseError::Diagnostic(_))), "{source}");
        }
    }

    #[test]
    fn when_first_parameter_with_each_name_then_returns_a_variable_or_a_receiver_with_its_qualifier()
     {
        let cases = [
            ("A a", ("variable", vec![], "a")),
            ("A... a", ("variable", vec![], "a")),
            ("A a[]", ("variable", vec![], "a")),
            ("A this", ("receiver", vec![], "this")),
            ("A b.this", ("receiver", vec!["b", "."], "this")),
            ("A b.C.this", ("receiver", vec!["b", ".", "C", "."], "this")),
            (
                "A this.b.this",
                ("receiver", vec!["this", ".", "b", "."], "this"),
            ),
            (
                "@X((int a) -> 1) A b.c.d",
                ("receiver", vec!["b", ".", "c", "."], "d"),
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

            let Ok((((), (parameter, _)), _)) =
                Seq(ThisIdent::Allowed, ParameterGrammar).run(input)
            else {
                panic!("the parameter reads: {source}");
            };

            let text = |lexeme: Lexeme| &source[lexeme.token.start..lexeme.token.end];
            let read = match parameter {
                super::Parameter::Formal { name, .. } => ("variable", vec![], text(name)),
                super::Parameter::Receiver {
                    qualifier, this, ..
                } => (
                    "receiver",
                    qualifier
                        .into_iter()
                        .flat_map(|(name, dot)| [text(name), text(dot)])
                        .collect(),
                    text(this),
                ),
            };
            assert_eq!(read, expected, "{source}");
        }
    }

    #[test]
    fn when_parse_with_a_parameter_javac_refuses_after_its_type_then_returns_javac_s_error() {
        let cases = [
            (
                "class A { void f(int... a[]) {} }",
                (
                    25,
                    "legacy array notation not allowed on variable-arity parameter",
                ),
            ),
            (
                "class A { void f(int... a[], int b) {} }",
                (
                    25,
                    "legacy array notation not allowed on variable-arity parameter",
                ),
            ),
            (
                "class A { void f(int a, int... b[][]) {} }",
                (
                    32,
                    "legacy array notation not allowed on variable-arity parameter",
                ),
            ),
            (
                "class A { void f(A @B... a // c\n []) {} }",
                (
                    33,
                    "legacy array notation not allowed on variable-arity parameter",
                ),
            ),
            (
                "class A { void f(void... a[]) {} }",
                (
                    26,
                    "legacy array notation not allowed on variable-arity parameter",
                ),
            ),
            (
                "class A { void f(void @B... a) {} }",
                (21, "<identifier> expected"),
            ),
            (
                "class A { void f(void @B a) {} }",
                (21, "<identifier> expected"),
            ),
            (
                "class A { void f(void @B[] a) {} }",
                (21, "<identifier> expected"),
            ),
            (
                "class A { void f(void @B... a[]) {} }",
                (21, "<identifier> expected"),
            ),
            (
                "class A { void f(void @B... a, int b) {} }",
                (21, "<identifier> expected"),
            ),
            (
                "class A { void f(int a, void @B... b) {} }",
                (28, "<identifier> expected"),
            ),
        ];
        for (source, (offset, message)) in cases {
            let result = crate::parser::parse(source).map(|_| source);

            assert_eq!(
                result,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned(),
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parameter_with_an_ellipsis_or_dimensions_then_returns_both() {
        let cases = [
            ("int a", (None, vec![])),
            ("int a[] @B []", (None, vec![0, 1])),
            ("int... a", (Some("..."), vec![])),
            ("int... a @B [] []", (Some("..."), vec![1, 0])),
            ("void a[]", (None, vec![0])),
            ("void... a", (Some("..."), vec![])),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let input = Input {
                scan: Parser::from(&scanned).scan,
                pos: 0,
                severed: None,
                overflow: Overflow::Failing,
            };

            let Ok((((), (super::Parameter::Formal { dimensions, .. }, ellipsis)), _)) =
                Seq(ThisIdent::Allowed, ParameterGrammar).run(input)
            else {
                panic!("the parameter reads as a formal parameter: {source}");
            };

            let read = (
                ellipsis.map(|ellipsis| &source[ellipsis.token.start..ellipsis.token.end]),
                dimensions
                    .iter()
                    .map(|dimension| dimension.annotations.len())
                    .collect::<Vec<usize>>(),
            );
            assert_eq!(read, expected, "{source}");
        }
    }

    #[test]
    fn when_parameter_with_pushed_back_annotations_then_returns_javac_s_varargs_annotations() {
        let cases = [
            (
                "String @A(x = new int[] @B {}) ... y",
                ("written", vec!["@A"]),
            ),
            (
                "List<@A(new int[] @B {}) String> ... y",
                ("pushed back", vec!["@B"]),
            ),
            (
                "List<@A(new int[] @B {}) String> @C ... y",
                ("written", vec!["@C"]),
            ),
            (
                "java.lang.@A(new int[] @B {}) String ... y",
                ("written", vec![]),
            ),
            (
                "java.lang.@A(new int[] @B {}) String[] ... y",
                ("pushed back", vec!["@B"]),
            ),
            (
                "Outer.Inner<@A(new int[] @B {}) String> ... y",
                ("pushed back", vec!["@B"]),
            ),
            (
                "String[].x<@A(new int[] @B {}) T> ... y",
                ("pushed back", vec!["@B"]),
            ),
            (
                "String[].x @A(new int[] @B {}) [] ... y",
                ("pushed back", vec!["@B"]),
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

            let Ok((((), (super::Parameter::Formal { annotations, .. }, _)), _)) =
                Seq(ThisIdent::Allowed, ParameterGrammar).run(input)
            else {
                panic!("the parameter reads as a formal parameter: {source}");
            };

            let (placed, read) = match &annotations {
                VarargsAnnotations::Written(read) => ("written", read),
                VarargsAnnotations::PushedBack(read) => ("pushed back", read),
            };
            let names: Vec<&str> = read
                .iter()
                .map(|annotation| &source[annotation.at.token.start..annotation.at.token.start + 2])
                .collect();
            assert_eq!((placed, names), expected, "{source}");
        }
    }

    #[test]
    fn when_project_with_formal_parameters_then_returns_each_name_in_its_parameter() {
        let source = "(int a, int b[], int... c)";
        let (scanned, _) = Scanned::new(source).expect("the source lexes");
        let read = Parser::from(&scanned)
            .read(FormalParametersGrammar)
            .expect("the parameters read");

        let Piece::Tree(tree) = Piece::from(read) else {
            panic!("the parameters are a tree: {source}");
        };

        let tokens: Vec<Vec<&str>> = tree
            .children
            .iter()
            .filter_map(|piece| match piece {
                Piece::Tree(tree) => Some(&tree.children),
                Piece::Token(_) => None,
            })
            .map(|children| {
                children
                    .iter()
                    .filter_map(|piece| match piece {
                        Piece::Token(lexeme) => Some(&source[lexeme.token.start..lexeme.token.end]),
                        Piece::Tree(_) => None,
                    })
                    .collect()
            })
            .collect();
        assert_eq!(tokens, [vec!["a"], vec!["b"], vec!["...", "c"]]);
    }

    #[test]
    fn when_parse_with_a_file_that_ends_behind_a_declarator_of_a_restricted_type_then_returns_javac_s_error()
     {
        let cases: [(&str, usize, &str); 14] = [
            (
                "class A { void f() { sealed x",
                21,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { permits x = 1",
                21,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { permits x = 1;",
                21,
                "'permits' is not allowed here",
            ),
            (
                "class A { void f() { var x[]",
                21,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { var x[];",
                21,
                "'var' is not allowed as an element type of an array",
            ),
            (
                "class A { void f() { var[] x = 1",
                21,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { var x, y",
                21,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { var x, y,",
                21,
                "'var' is not allowed in a compound declaration",
            ),
            (
                "class A { void f() { var x = 1, y[]",
                21,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { var x, y #",
                30,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { for (var x, y",
                26,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { try (var x[] = a",
                26,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { try (sealed x = a",
                26,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { try (sealed x = a)",
                26,
                "'sealed' is not allowed here",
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

    #[test]
    fn when_parse_with_a_constructor_named_like_a_restricted_type_then_returns_javac_s_error() {
        let cases = [
            ("class A { var() { } }", 10, "'var' is not allowed here"),
            ("class A { yield() { } }", 10, "'yield' is not allowed here"),
            (
                "class A { record() { } }",
                10,
                "'record' is not allowed here",
            ),
            (
                "class A { sealed(int x) { } }",
                10,
                "'sealed' is not allowed here",
            ),
            (
                "class A { permits() { } }",
                10,
                "'permits' is not allowed here",
            ),
            (
                "class A { va\u{ad}r() { } }",
                10,
                "'var' is not allowed here",
            ),
            (
                "class A { \\u0079ield() { } }",
                10,
                "'yield' is not allowed here",
            ),
            (
                "class A { @X yield() { } }",
                13,
                "'yield' is not allowed here",
            ),
            (
                "class A { <T> @X var() { } }",
                17,
                "'var' is not allowed here",
            ),
            (
                "class A { Object o = new B() { var() { } }; }",
                31,
                "'var' is not allowed here",
            ),
            (
                "record R(int x) { var { } }",
                18,
                "'var' is not allowed here",
            ),
            (
                "record R(int x) { record throws T { } }",
                18,
                "'record' is not allowed here",
            ),
            ("interface A { var(); }", 14, "'var' is not allowed here"),
            ("class A { var(#", 10, "'var' is not allowed here"),
            (
                "class A { void f() { class B { var() { } } } }",
                31,
                "'var' is not allowed here",
            ),
            (
                "int f() { class B { var() { } } } class C { var() { } }",
                44,
                "'var' is not allowed here",
            ),
            (
                "@X(new B() { var() { } }) void f() { }",
                13,
                "'var' is not allowed here",
            ),
            (
                "enum E { B; var() { } }",
                12,
                "enum constant not expected here",
            ),
            (
                "void f() { record R(int x) { record throws T { } } }",
                36,
                "invalid compact constructor in record R (...)",
            ),
        ];
        for (source, offset, message) in cases {
            let error = crate::parser::parse(source).map(|_| ());

            assert_eq!(
                error,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned(),
                })),
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_constructor_name_javac_does_not_refuse_then_returns_its_tree() {
        let cases = [
            (
                "class A { module() { } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ConstructorDecl (Modifiers) (FormalParameters) (Block)))))",
            ),
            (
                "class A { record R() { } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (RecordDecl (Modifiers) (RecordHeader) (ClassBody)))))",
            ),
            (
                "var() { }",
                "(CompilationUnit (ConstructorDecl (Modifiers) (FormalParameters) (Block)))",
            ),
            (
                "<@X(new B() { var() { } }) T> void f() { }",
                "(CompilationUnit (MethodDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers (Annotation (QualifiedName) (AnnotationArguments (NewClass (ClassType) (Arguments) (ClassBody (ConstructorDecl (Modifiers) (FormalParameters) (Block))))))))) (VoidType) (FormalParameters) (Block)))",
            ),
            (
                "A<@X(new B() { var() { } }) B> x;",
                "(CompilationUnit (FieldDecl (Modifiers) (ClassType (TypeArguments (ClassType (Annotation (QualifiedName) (AnnotationArguments (NewClass (ClassType) (Arguments) (ClassBody (ConstructorDecl (Modifiers) (FormalParameters) (Block))))))))) (VariableDeclarator)))",
            ),
            (
                "@X yield() { }",
                "(CompilationUnit (ConstructorDecl (Modifiers (Annotation (QualifiedName))) (FormalParameters) (Block)))",
            ),
            (
                "void f() { class B { var() { } } }",
                "(CompilationUnit (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (LocalClassDecl (ClassDecl (Modifiers) (ClassBody (ConstructorDecl (Modifiers) (FormalParameters) (Block))))))))",
            ),
            (
                "void f() { record R(int x) { var { } } }",
                "(CompilationUnit (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (LocalClassDecl (RecordDecl (Modifiers) (RecordHeader (RecordComponent (Modifiers) (PrimitiveType))) (ClassBody (CompactConstructorDecl (Modifiers) (Block))))))))",
            ),
            (
                "Object o = new B() { sealed() { } };",
                "(CompilationUnit (FieldDecl (Modifiers) (ClassType) (VariableDeclarator (NewClass (ClassType) (Arguments) (ClassBody (ConstructorDecl (Modifiers) (FormalParameters) (Block)))))))",
            ),
        ];
        for (source, expected) in cases {
            let tree = crate::parser::parse(source)
                .map(|unit| crate::parser::syntax::Node::from(&unit).to_string());

            assert_eq!(tree.as_deref(), Ok(expected), "{source}");
        }
    }

    #[test]
    fn when_parse_with_a_value_of_a_resource_then_returns_its_tree_or_javac_s_error() {
        let cases = [
            (
                "class A { void f() { try (A x [] = { }) { } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ClassType) (Dimension) (ArrayInitializer))) (Block)))))))",
                ),
            ),
            (
                "class A { void f() { try (A [] x = { }) { } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ArrayType (ClassType) (Dimension)) (ArrayInitializer))) (Block)))))))",
                ),
            ),
            (
                "class A { void f() { try (A x = { }) { } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ClassType) (ArrayInitializer))) (Block)))))))",
                ),
            ),
            (
                "class A { void f() { try (var x = { }) { } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ClassType) (ArrayInitializer))) (Block)))))))",
                ),
            ),
            (
                "class A { void f() { try (final A [] x = { }) { } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ArrayType (ClassType) (Dimension)) (ArrayInitializer))) (Block)))))))",
                ),
            ),
            (
                "class A { void f() { try (A [] x = { }; ) { } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ArrayType (ClassType) (Dimension)) (ArrayInitializer))) (Block)))))))",
                ),
            ),
            (
                "class A { void f() { try (A [] x = { 1, 2 }; B y = z) { } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ArrayType (ClassType) (Dimension)) (ArrayInitializer (Literal) (Literal))) (Resource (Modifiers) (ClassType) (Name))) (Block)))))))",
                ),
            ),
            (
                "class A { void f() { try (A x @D [] = { }) { } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ClassType) (Dimension (Annotation (QualifiedName))) (ArrayInitializer))) (Block)))))))",
                ),
            ),
            (
                "class A { void f() { try (A [][] x = { { 1 }, { }, { 2, 3 } }) { } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ArrayType (ClassType) (Dimension) (Dimension)) (ArrayInitializer (ArrayInitializer (Literal)) (ArrayInitializer) (ArrayInitializer (Literal) (Literal))))) (Block)))))))",
                ),
            ),
            (
                "class A { void f() { try (A [] x = { 1, }) { } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ArrayType (ClassType) (Dimension)) (ArrayInitializer (Literal)))) (Block)))))))",
                ),
            ),
            (
                "class A { void f() { try (A [] x = { , }) { } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ArrayType (ClassType) (Dimension)) (ArrayInitializer))) (Block)))))))",
                ),
            ),
            (
                "class A { void f() { try (A [] x = { /* a */ 1, // b\n 2 /* c */ }) { } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ArrayType (ClassType) (Dimension)) (ArrayInitializer (Literal) (Literal)))) (Block)))))))",
                ),
            ),
            (
                "class A { void f() { try (A [] x = { // b\n }) { } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ArrayType (ClassType) (Dimension)) (ArrayInitializer))) (Block)))))))",
                ),
            ),
            (
                "class A { void f() { try (A x = { ) { } } }",
                Err((34, "illegal start of expression")),
            ),
            (
                "class A { void f() { try (A x = { 1 2 }) { } } }",
                Err((35, "'}' expected")),
            ),
            (
                "class A { void f() { try (A x = } ) { } } }",
                Err((32, "illegal start of expression")),
            ),
            (
                "class A { void f() { try (A x = ) { } } }",
                Err((32, "illegal start of expression")),
            ),
            (
                "class A { void f() { try (A x = { }.a) { } } }",
                Err((35, "')' expected")),
            ),
            (
                "class A { void f() { try (A x = { } { }) { } } }",
                Err((35, "')' expected")),
            ),
            (
                "class A { void f() { try (A x = { 1 }, y = z) { } } }",
                Err((37, "')' expected")),
            ),
            (
                "class A { void f() { try (A x = {",
                Err((33, "reached end of file while parsing")),
            ),
            (
                "class A { void f() { try (A x = () -> { }) { } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ClassType) (Lambda (LambdaParameters) (Block)))) (Block)))))))",
                ),
            ),
            (
                "class A { void f() { try (A x = a ? b : c) { } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ClassType) (Conditional (Name) (Name) (Name)))) (Block)))))))",
                ),
            ),
            (
                "class A { void f() { try (A x = a ? { } : c) { } } }",
                Err((36, "illegal start of expression")),
            ),
            (
                "class A { void f() { try (x = { }) { } } }",
                Err((30, "illegal start of expression")),
            ),
            (
                "class A { void f() { try (var x [] = { }) { } } }",
                Err((26, "'var' is not allowed as an element type of an array")),
            ),
            (
                "class A { void f() { try (var [] x = { }) { } } }",
                Err((26, "'var' is not allowed as an element type of an array")),
            ),
            (
                "class A { void f() { try (final var x [] = { }) { } } }",
                Err((32, "'var' is not allowed as an element type of an array")),
            ),
            (
                "class A { void f() { try (yield x = { }) { } } }",
                Err((26, "'yield' is not allowed here")),
            ),
            (
                "class A { void f() { try (A _ = { }) { } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ClassType) (ArrayInitializer))) (Block)))))))",
                ),
            ),
            (
                "class A { void f() { try (A x { }) { } } }",
                Err((30, "= expected")),
            ),
            (
                "class A { void f() { try (A x = y = { }) { } } }",
                Err((36, "illegal start of expression")),
            ),
            (
                "class A { void f() { try (A x = { (var y) -> { }, new A[] { 1 } }) { } } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ClassType) (ArrayInitializer (Lambda (LambdaParameters (FormalParameter (Modifiers) (ClassType))) (Block)) (NewArray (ArrayType (ClassType) (Dimension)) (ArrayInitializer (Literal)))))) (Block)))))))",
                ),
            ),
            (
                "class A { void f() { try (A x = { 1; 2 }) { } } }",
                Err((35, "'}' expected")),
            ),
        ];
        for (source, expected) in cases {
            let result = crate::parser::parse(source)
                .map(|unit| crate::parser::syntax::Node::from(&unit).to_string());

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
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_parameter_list_in_the_type_of_a_parameter_then_returns_javac_s_answer() {
        let cases: [Case; 145] = [
            (
                "class A { void f(A @X((int a) -> 1) ... c) { } }",
                Err((19, "illegal start of type")),
            ),
            (
                "class A { void f(A<B> @X((int a) -> 1) ... c) { } }",
                Err((22, "illegal start of type")),
            ),
            (
                "class A { void f(int b, int @X((int a) -> 1) ... c) { } }",
                Err((28, "illegal start of type")),
            ),
            (
                "class A { void f(int b, int @X((int a, int c) -> 1) @Y ... c) { } }",
                Err((28, "illegal start of type")),
            ),
            (
                "class A { void f(A<B> @X(new B() { void g(int a) { } }) ... c) { } }",
                Err((22, "illegal start of type")),
            ),
            (
                "class A { void f(int @X(new B() { record R(int a) { } }) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(A.@X((int a) -> 1) B @Y ... c) { } }",
                Err((38, "illegal start of type")),
            ),
            (
                "class A { void f(A<@X((int a) -> 1) B> @Y ... c) { } }",
                Err((39, "illegal start of type")),
            ),
            (
                "class A { void f(int @X((int a) -> 1) [] @Y ... c) { } }",
                Err((41, "illegal start of type")),
            ),
            (
                "record A(int @X((int a) -> 1) ... c) { }",
                Err((13, "illegal start of type")),
            ),
            (
                "class A { Object o = (int @X((int a) -> 1) ... c) -> 1; }",
                Err((26, "illegal start of type")),
            ),
            (
                "class A { void f(int @X(new B() { void g(int a) { } }) @Y() ... c, int d) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X((int a) -> 1) ... c",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(@X((int a) -> 1) A @Y ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(A<B> @X(new B() { void g() { } }) ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X(() -> 1) ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X((a, d) -> 1) ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @Q(@X((int a) -> 1)) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X(new B() { B(int a) { } }) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X(new B() { void g(B this) { } }) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X(new B() { void g(B this, int a) { } }) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X(new B() { void g() { try { } catch (E e) { } } }) ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X((var a) -> 1) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X((final int a) -> 1) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X((int... a) -> 1) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X((a) -> 1) ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X(a -> 1) ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X(() -> { class C { C(int a) { } } }) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X(() -> { record R() { } }) ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X(() -> { record R(int a) { } }) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X(() -> { int g; }) ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X(() -> { b -> { } @A; }) ... c) { } }",
                Err((32, "not a statement")),
            ),
            (
                "class A { void f(int @X(() -> { b -> { }.g @A; }) ... c) { } }",
                Err((40, "not a statement")),
            ),
            (
                "class A { void f(int @X(() -> { b -> { }[] @A; }) ... c) { } }",
                Err((40, "not a statement")),
            ),
            (
                "class A { void f(int @X(() -> { for (int i : j) { } }) ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X(() -> { try (A r = s) { } }) ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X(o instanceof R(int a)) ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X(() -> { switch (o) { case R(int a) -> { } } }) ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X(x = 1, y = (int a) -> 1) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X({(int a) -> 1, 2}) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X(new int[]{1}) ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X(new B() { interface I { void g(int a); } }) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X(new B() { enum E { Y; void g(int a) { } } }) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X(new B() { @interface I { int g(); } }) ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X(new B() { <T> void g(T a) { } }) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X(new B() { Object o = (int a) -> 1; }) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X((B b @Y []) -> 1) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X((B @Y ... b) -> 1) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X((B @Y [] b) -> 1) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X((int a) -> 1) @Y ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @Y @X((int a) -> 1) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @Y @X((int a) -> 1) @Z ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(A<B> @Y @X((int a) -> 1) ... c) { } }",
                Err((22, "illegal start of type")),
            ),
            (
                "class A { void f(A.B @Y @X((int a) -> 1) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(a.b.C<D>.E @X((int a) -> 1) ... c) { } }",
                Err((28, "illegal start of type")),
            ),
            (
                "class A { void f(A<B>.@X((int a) -> 1) C ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(A<B>.@X((int a) -> 1) C @Y ... c) { } }",
                Err((41, "illegal start of type")),
            ),
            (
                "class A { void f(A.@X((int a) -> 1) B ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(A<@X((int a) -> 1) B> ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(A<@X((int a) -> 1) B> c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(A<? extends @X((int a) -> 1) B> @Y ... c) { } }",
                Err((49, "illegal start of type")),
            ),
            (
                "class A { void f(A<B @X((int a) -> 1) []> @Y ... c) { } }",
                Err((42, "illegal start of type")),
            ),
            (
                "class A { void f(int[] @X((int a) -> 1) ... c) { } }",
                Err((23, "illegal start of type")),
            ),
            (
                "class A { void f(int @Y [] @X((int a) -> 1) ... c) { } }",
                Err((27, "illegal start of type")),
            ),
            (
                "class A { void f(int @X((int a) -> 1) [] ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(A @X((int a) -> 1) [] @Y ... c) { } }",
                Err((39, "illegal start of type")),
            ),
            (
                "class A { void f(A @X((int a) -> 1) [] @Y [] c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(A[] @X((int a) -> 1) [] @Y ... c) { } }",
                Err((41, "illegal start of type")),
            ),
            (
                "class A { void f(int @X((int a) -> 1) c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(A @X((int a) -> 1) c) { } }",
                Err((19, "illegal start of type")),
            ),
            (
                "class A { void f(A @Y c) { } }",
                Err((19, "illegal start of type")),
            ),
            (
                "class A { void f(int @Y c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(var @X((int a) -> 1) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(var[] @X((int a) -> 1) ... c) { } }",
                Err((23, "illegal start of type")),
            ),
            (
                "class A { void f(record @X((int a) -> 1) ... c) { } }",
                Err((24, "illegal start of type")),
            ),
            (
                "class A { void f(record[] @X((int a) -> 1) ... c) { } }",
                Err((26, "illegal start of type")),
            ),
            (
                "class A { void f(yield[] @X((int a) -> 1) c) { } }",
                Err((25, "illegal start of type")),
            ),
            (
                "class A { void f(void @X((int a) -> 1) ... c) { } }",
                Err((21, "<identifier> expected")),
            ),
            (
                "class A { void f(int @X((int a) -> 1) this) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(A @X((int a) -> 1) this) { } }",
                Err((19, "illegal start of type")),
            ),
            (
                "class A { void f(A @X((int a) -> 1) ... this) { } }",
                Err((19, "illegal start of type")),
            ),
            (
                "class A { void f(@X((int a) -> 1) A this) { } }",
                Err((
                    36,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "class A { void f(int.x @X((int a) -> 1) ... c) { } }",
                Err((23, "illegal start of type")),
            ),
            (
                "class A { void f(int[].x @X((int a) -> 1) ... c) { } }",
                Err((25, "illegal start of type")),
            ),
            (
                "class A { void f(A @X((int a) -> 1) .B ... c) { } }",
                Err((19, "illegal start of type")),
            ),
            (
                "class A { void f(A<B> @X((int a) -> 1) .C ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(A<B> @X((int a) -> 1) .C @Y ... c) { } }",
                Err((42, "illegal start of type")),
            ),
            (
                "class A { void f(@X((int a) -> 1) final A @Y ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(final @X((int a) -> 1) A<B> @Y ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(A @Y ... c, int d) { } }",
                Err((26, "varargs parameter must be the last parameter")),
            ),
            (
                "class A { void f(A @X((int a) -> 1) ... c, int d) { } }",
                Err((19, "illegal start of type")),
            ),
            (
                "class A { void f(int @Y ... c, int @X((int a) -> 1) ... d) { } }",
                Err((28, "varargs parameter must be the last parameter")),
            ),
            (
                "class A { void f(int @X((int a) -> 1) b, int @Y ... d) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(@X((int a) -> 1) int b, int @Y ... d) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(A<B @Y> ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(A<B @Y> c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { A(int @X((int a) -> 1) ... c) { } }",
                Err((16, "illegal start of type")),
            ),
            (
                "interface A { void f(int @X((int a) -> 1) ... c); }",
                Err((25, "illegal start of type")),
            ),
            (
                "record A(A @X((int a) -> 1) ... c) { }",
                Err((11, "illegal start of type")),
            ),
            (
                "record A(int b, A @X((int a) -> 1) ... c) { }",
                Err((18, "illegal start of type")),
            ),
            (
                "record A(int @X((int a) -> 1) c) { }",
                Err((13, "illegal start of type")),
            ),
            (
                "class A { Object o = (A<B> @X((int a) -> 1) ... c) -> 1; }",
                Err((27, "illegal start of type")),
            ),
            (
                "class A { Object o = (int b, A<B> @X((int a) -> 1) ... c) -> 1; }",
                Err((34, "illegal start of type")),
            ),
            (
                "class A { Object o = (A @X((int a) -> 1) ... c) -> 1; }",
                Err((24, "illegal start of type")),
            ),
            (
                "class A { Object o = (var @X((int a) -> 1) ... c) -> 1; }",
                Err((26, "illegal start of type")),
            ),
            (
                "class A { Object o = (var[] @X((int a) -> 1) ... c) -> 1; }",
                Err((28, "illegal start of type")),
            ),
            (
                "class A { Object o = (A @X((int a) -> 1) c) -> 1; }",
                Err((24, "illegal start of expression")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c) { }",
                Err((11, "illegal start of type")),
            ),
            ("void f(int @X((a) -> 1) ... c) { }", Ok("accepted")),
            (
                "void main() { f((int @X((int a) -> 1) ... c) -> 1); }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { boolean b = o instanceof R(int @X((int a) -> 1) c); }",
                Err((41, "illegal start of type")),
            ),
            ("class A { int @X((int a) -> 1) [] c; }", Ok("accepted")),
            (
                "class A { void f() { int @X((int a) -> 1) [] c; } }",
                Ok("accepted"),
            ),
            (
                "class A { Object o = (int @X((int @Y((int b) -> 1) ... a) -> 1) ... c) -> 1; }",
                Err((34, "illegal start of type")),
            ),
            (
                "class A { <T extends B @X((int a) -> 1)> void f(int c) { } }",
                Err((23, "illegal start of type")),
            ),
            (
                "class A { void f(int",
                Err((20, "reached end of file while parsing")),
            ),
            (
                "class A { void f(int @X((int",
                Err((28, "reached end of file while parsing")),
            ),
            (
                "class A { void f(int @X((int a)",
                Err((31, "reached end of file while parsing")),
            ),
            (
                "class A { void f(int @X((int a) ->",
                Err((34, "reached end of file while parsing")),
            ),
            (
                "class A { void f(int @X((int a) -> 1)",
                Err((21, "reached end of file while parsing")),
            ),
            (
                "class A { void f(int @X((int a) -> 1) @Y",
                Err((21, "reached end of file while parsing")),
            ),
            (
                "class A { void f(int @X((int a) -> 1) @Y ...",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X((int a) -> 1) @Y ... c",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(A<B>",
                Err((21, "reached end of file while parsing")),
            ),
            (
                "class A { void f(A<B> @X((int",
                Err((29, "reached end of file while parsing")),
            ),
            (
                "class A { void f(A<B> @X((int a)",
                Err((32, "reached end of file while parsing")),
            ),
            (
                "class A { void f(A<B> @X((int a) ->",
                Err((35, "reached end of file while parsing")),
            ),
            (
                "class A { void f(A<B> @X((int a) -> 1)",
                Err((22, "reached end of file while parsing")),
            ),
            (
                "class A { void f(A<B> @X((int a) -> 1) ...",
                Err((22, "illegal start of type")),
            ),
            (
                "class A { void f(A<B> @X((int a) -> 1) ... c",
                Err((22, "illegal start of type")),
            ),
            (
                "class A { void f(A.@X((int",
                Err((26, "reached end of file while parsing")),
            ),
            (
                "class A { void f(A.@X((int a)",
                Err((29, "reached end of file while parsing")),
            ),
            (
                "class A { void f(A.@X((int a) ->",
                Err((32, "reached end of file while parsing")),
            ),
            (
                "class A { void f(A.@X((int a) -> 1)",
                Err((35, "reached end of file while parsing")),
            ),
            (
                "class A { void f(A.@X((int a) -> 1) B",
                Err((37, "reached end of file while parsing")),
            ),
            (
                "class A { void f(A.@X((int a) -> 1) B @Y",
                Err((38, "reached end of file while parsing")),
            ),
            (
                "class A { void f(A.@X((int a) -> 1) B @Y ...",
                Err((38, "illegal start of type")),
            ),
            (
                "class A { void f(A.@X((int a) -> 1) B @Y ... c",
                Err((38, "illegal start of type")),
            ),
            (
                "class A { void f(int.x[] @X((int a) -> 1) ... c) { } }",
                Err((25, "illegal start of type")),
            ),
            (
                "class A { void f(int.x[] @X((a) -> 1) ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int.x @X((int a) -> 1) [] @Y ... c) { } }",
                Err((43, "illegal start of type")),
            ),
            (
                "class A { void f(int.@X((int a) -> 1) x ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int.@X((int a) -> 1) x @Y ... c) { } }",
                Err((40, "illegal start of type")),
            ),
            (
                "class A { void f(int.@X((int a) -> 1) x[] @Y ... c) { } }",
                Err((42, "illegal start of type")),
            ),
            (
                "class A { void f(int.@X((int a) -> 1) x[] @Y [] ... c) { } }",
                Ok("accepted"),
            ),
        ];
        for (source, expected) in cases {
            let result = crate::parser::parse(source).map(|_| "accepted");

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
    fn when_parse_with_annotations_of_a_creator_in_the_type_of_a_parameter_then_returns_javac_s_answer()
     {
        let cases: [Case; 64] = [
            (
                "class A { void f(int @X(new int[] @Y {1}) ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X(new int[] @Y {1}) c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(A<@X(new int[] @Y {1}) B> ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(A<@X(new int[] @Y {1}) B> c) { } }",
                Err((32, "illegal start of type")),
            ),
            (
                "class A { void f(A<@X(new int[] @Y((int a) -> 1) {1}) B> ... c) { } }",
                Err((32, "illegal start of expression")),
            ),
            (
                "class A { void f(int @X(new int[] @Y((int a) -> 1) {1}) ... c) { } }",
                Err((34, "illegal start of expression")),
            ),
            (
                "class A { void f(int @X(new int[] @Y((a) -> 1) {1}) ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, (int a) -> 1}) ... c) { } }",
                Err((35, "illegal start of type")),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, (int... a) -> 1}) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, (int[] a) -> 1}) ... c) { } }",
                Err((35, "illegal start of type")),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, (B... a) -> 1}) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, (int @Z ... a) -> 1}) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, (void a) -> 1}) ... c) { } }",
                Err((35, "illegal start of type")),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, (void... a) -> 1}) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, (@Z int a) -> 1}) ... c) { } }",
                Err((35, "illegal start of type")),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, new B() { void g() { } }}) ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, new B() { void g(int a) { } }}) ... c) { } }",
                Err((35, "illegal start of type")),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, new B() { void g(int... a) { } }}) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, new B() { void g(B this) { } }}) ... c) { } }",
                Err((35, "illegal start of type")),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, new B() { record R(int... a) { } }}) ... c) { } }",
                Err((21, "illegal start of type")),
            ),
            (
                "class A { void f(int @X({(int a) -> 1, new int[] @Y {1}}) ... c) { } }",
                Err((49, "illegal start of expression")),
            ),
            (
                "class A { void f(int @X({(a) -> 1, new int[] @Y {1}}) ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(A<@X({new int[] @Y {1}, (int a) -> 1}) B> c) { } }",
                Err((33, "illegal start of type")),
            ),
            (
                "class A { void f(A<@X({new int[] @Y {1}, (int... a) -> 1}) B> c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(A<@X({new int[] @Y {1}, (int... a) -> 1}) B> ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(A<@X({new int[] @Y {1}, (int... a) -> 1}) B> @Z ... c) { } }",
                Err((62, "illegal start of type")),
            ),
            (
                "class A { void f(A<@X({new int[] @Y {1}, (a) -> 1}) B> c) { } }",
                Err((33, "illegal start of type")),
            ),
            (
                "class A { void f(A<@X({(int a) -> 1, new int[] @Y {1}}) B> c) { } }",
                Err((47, "illegal start of expression")),
            ),
            (
                "class A { void f(A<@X({(int a) -> new int[] @Y {1}}) B> ... c) { } }",
                Err((44, "illegal start of expression")),
            ),
            (
                "class A { void f(A<@X({(int a) -> new int[] @Y {1}}) B> c) { } }",
                Err((44, "illegal start of expression")),
            ),
            (
                "class A { void f(A<@X((@Q(new int[] @Y {1}) int a) -> 1) B> ... c) { } }",
                Err((36, "illegal start of type")),
            ),
            (
                "class A { void f(int @X((@Q(new int[] @Y {1}) int a) -> 1) ... c) { } }",
                Err((38, "illegal start of type")),
            ),
            (
                "class A { void f(int @X((@Q(new int[] @Y {1}) int... a) -> 1) [] c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X((@Q(new int[] @Y {1}) int a, int b) -> 1) [] c) { } }",
                Err((38, "illegal start of type")),
            ),
            (
                "class A { void f(int @X((int b, @Q(new int[] @Y {1}) int a) -> 1) [] c) { } }",
                Err((45, "illegal start of expression")),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, (int... a) -> 1}) [] c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, (int... a) -> 1}) [] ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, (int... a) -> 1, 2}) [] ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X(new B() { void g() { a.@Z(new int[] @Y {1}) C x; } }) [] c) { } }",
                Err((60, "illegal start of type")),
            ),
            (
                "class A { void f(int @X(new B() { void g() { a.@Z((int b) -> 1) C x; Object o = new int[] @Y {1}; } }) [] c) { } }",
                Err((90, "illegal start of expression")),
            ),
            (
                "class A { void f(int @X(new B() { a.@Z((int b) -> 1) C x; Object o = new int[] @Y {1}; }) [] c) { } }",
                Err((79, "illegal start of expression")),
            ),
            (
                "class A { void f(int @X(new B() { @Z((int b) -> 1) C x; Object o = new int[] @Y {1}; }) [] c) { } }",
                Err((77, "illegal start of expression")),
            ),
            (
                "class A { void f(int @X(() -> { @Z((int b) -> 1) C x; Object o = new int[] @Y {1}; }) [] c) { } }",
                Err((75, "illegal start of expression")),
            ),
            (
                "class A { void f(int @X(() -> { a.@Z((int b) -> 1) C x; Object o = new int[] @Y {1}; }) [] c) { } }",
                Err((77, "illegal start of expression")),
            ),
            (
                "class A { void f(int @X(() -> { C @Z((int b) -> 1) [] x; Object o = new int[] @Y {1}; }) [] c) { } }",
                Err((78, "illegal start of expression")),
            ),
            (
                "class A { void f(int @X(() -> { boolean p = q instanceof final @Z((int b) -> 1) C x; Object o = new int[] @Y {1}; }) [] c) { } }",
                Err((106, "illegal start of expression")),
            ),
            (
                "class A { void f(int @X(() -> { boolean p = q instanceof C @Z((int b) -> 1) [] x; Object o = new int[] @Y {1}; }) [] c) { } }",
                Err((103, "illegal start of expression")),
            ),
            (
                "class A { void f(int @X((void a) -> 1) [] c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X((void... a) -> 1) [] c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, (void a) -> 1}) [] c) { } }",
                Err((35, "illegal start of type")),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, (void... a) -> 1}) [] c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, (A a) -> 1}) [] c) { } }",
                Err((35, "illegal start of type")),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, (A... a) -> 1}) [] c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, (A.B... a) -> 1}) [] c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X({new int[] @Y {1}, (A<B>... a) -> 1}) [] c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X(() -> { a.@Z((int b) -> 1) C.d(new int[] @Y {1}); }) [] c) { } }",
                Err((65, "illegal start of expression")),
            ),
            (
                "class A { void f(int @X(() -> { a.@Z(new int[] @Y {1}) C.d(1); }) [] c) { } }",
                Err((47, "illegal start of type")),
            ),
            (
                "class A { void f(int @X(() -> { a.@Z(new int[] @Y {1}) C.d(1); }) [] ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X(() -> { a.@Z((int b) -> 1) C.d(); Object o = new int[] @Y {1}; }) [] c) { } }",
                Err((79, "illegal start of expression")),
            ),
            (
                "class A { void f(int @X(() -> { a.@Z(new int[] @Y {1}) C.d(); Object o = 1; }) [] c) { } }",
                Err((47, "illegal start of type")),
            ),
            (
                "class A { void f(int @X(() -> { a.@Z(new int[] @Y {1}) C.d(); Object o = 1; }) [] ... c) { } }",
                Ok("accepted"),
            ),
            (
                "class A { void f(int @X(() -> { for (a.@Z((int b) -> 1) C.d(); ; ) { } Object o = new int[] @Y {1}; }) [] c) { } }",
                Err((92, "illegal start of expression")),
            ),
            (
                "class A { void f(int @X(() -> { for (a.@Z(new int[] @Y {1}) C.d(); ; ) { } Object o = 1; }) [] c) { } }",
                Err((52, "illegal start of type")),
            ),
            (
                "class A { void f(int @X(() -> { for (a.@Z(new int[] @Y {1}) C.d(); ; ) { } Object o = 1; }) [] ... c) { } }",
                Ok("accepted"),
            ),
        ];
        for (source, expected) in cases {
            let result = crate::parser::parse(source).map(|_| "accepted");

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
}
