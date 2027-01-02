use std::marker::PhantomData;

use super::Scan;
use super::declarations::{Compound, VariableType};
use super::grammar::{
    AT, Accept, Ahead, Alt, COMMA, Close, Closing, Cut, DOT, Fail, Failure, Grammar, Here,
    IDENT_OR_UNDERSCORE, IDENTIFIER, Input, Is, LEFT_BRACKET, Lexeme, Many, Map, Message, Miss,
    Name, OneOf, Opt, Peek, Proposition, PushBack, RIGHT_BRACKET, Ran, Reason, Refuse, Route, Rule,
    Seq, Underscore,
};
use super::instanceof::{TypeRest, TypeRestGrammar};
use super::modifiers::{Annotation, AnnotationGrammar};
use super::operators::{Mode, Term, Unary, illegal};
use super::projection::Construct;
use super::spelling::Spelling;
use crate::lexer::token::{Keyword, Punct, TokenKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dimensions {
    Absent,
    Plain,
    Annotated,
}

pub(crate) struct DeclaratorShape(pub(super) Dimensions);

impl DeclaratorShape {
    pub(super) fn declare(self, ty: VariableType) -> Result<Compound, (Message, usize)> {
        match (ty, self.0) {
            (VariableType::Restricted(word, at), _) => Err((Message::NotAllowedHere(word), at)),
            (VariableType::Var(at), Dimensions::Plain)
            | (VariableType::VarArray(at), Dimensions::Absent | Dimensions::Plain) => {
                Err((Message::VarArrayElement(Route::Reported), at))
            }
            (VariableType::Var(at), Dimensions::Absent | Dimensions::Annotated)
            | (VariableType::VarArray(at), Dimensions::Annotated) => Ok(Compound::Var(at)),
            (VariableType::Explicit, _) => Ok(Compound::Other),
        }
    }
}

pub(crate) enum Restriction {
    Unrestricted,
    Var(Arrayed, RestrictedName),
    Restricted(RestrictedName),
}

pub(crate) struct RestrictedName {
    pub(super) word: &'static str,
    pub(super) at: usize,
}

pub(crate) enum Arrayed {
    No,
    Yes,
}

#[derive(Clone, Copy)]
pub(crate) enum NameKind {
    Plain,
    Var,
    Restricted(&'static str),
}

#[derive(Clone, Copy)]
pub(crate) struct TypeName {
    pub(crate) lexeme: Lexeme,
    pub(crate) kind: NameKind,
}

#[derive(Clone)]
pub(crate) struct Member<A> {
    pub(crate) lost: Vec<Annotation>,
    pub(crate) dot: Lexeme,
    pub(crate) annotations: Vec<Annotation>,
    pub(crate) name: Lexeme,
    pub(crate) arguments: Option<A>,
}

#[derive(Clone)]
pub(crate) struct ClassType<A> {
    pub(crate) name: TypeName,
    pub(crate) arguments: Option<A>,
    pub(crate) members: Vec<Member<A>>,
}

impl<A> ClassType<A> {
    fn applied(&self) -> Option<&A> {
        match (&self.arguments, self.members.as_slice()) {
            (Some(arguments), _) => Some(arguments),
            (None, members) => members.iter().find_map(|member| member.arguments.as_ref()),
        }
    }
}

#[derive(Clone)]
pub(crate) enum BaseKind<A> {
    Primitive(Lexeme),
    Class(ClassType<A>),
}

#[derive(Clone)]
pub(crate) struct Base<A> {
    pub(crate) annotations: Vec<Annotation>,
    pub(crate) kind: BaseKind<A>,
}

#[derive(Clone)]
pub(crate) struct Type<A = TypeArguments> {
    pub(crate) base: Base<A>,
    pub(crate) dimensions: Vec<Dimension>,
}

#[derive(Clone)]
pub(crate) enum Argument {
    Type(ArgumentType),
    Wildcard {
        annotations: Vec<Annotation>,
        question: Lexeme,
        bound: Option<(Lexeme, ArgumentType)>,
    },
}

#[derive(Clone)]
pub(crate) struct ArgumentType {
    pub(crate) ty: TypeOrVoid,
    pub(crate) rest: TypeRest,
}

#[derive(Clone)]
pub(crate) struct TypeArguments<A = Argument> {
    pub(crate) open: Lexeme,
    pub(crate) first: Box<A>,
    pub(crate) rest: Vec<(Lexeme, A)>,
    pub(crate) close: Closing,
}

#[derive(Clone)]
pub(crate) enum CreatorArguments<A = Argument> {
    Diamond { open: Lexeme, close: Lexeme },
    Arguments(TypeArguments<A>),
}

#[derive(Clone)]
pub(crate) enum TypeOrVoid {
    Void {
        annotations: Vec<Annotation>,
        keyword: Lexeme,
    },
    Type(Type),
}

#[derive(Clone)]
pub(crate) struct Unrestricted<T>(pub(super) T);

impl<T> AsRef<T> for Unrestricted<T> {
    fn as_ref(&self) -> &T {
        &self.0
    }
}

pub(crate) enum Ending<
    V = Unrestricted<TypeOrVoid>,
    T = Unrestricted<Type>,
    B = Unrestricted<Base<TypeArguments>>,
> {
    Void(V),
    Open(T),
    Closed {
        base: B,
        first: Dimension,
        dimensions: Vec<Dimension>,
    },
}

impl Unrestricted<TypeOrVoid> {
    pub(super) fn ending(self) -> Ending {
        match self.0.ending() {
            Ending::Void(void) => Ending::Void(Unrestricted(void)),
            Ending::Open(ty) => Ending::Open(Unrestricted(ty)),
            Ending::Closed {
                base,
                first,
                dimensions,
            } => Ending::Closed {
                base: Unrestricted(base),
                first,
                dimensions,
            },
        }
    }
}

impl TypeOrVoid {
    fn ending(self) -> Ending<TypeOrVoid, Type, Base<TypeArguments>> {
        match self {
            void @ TypeOrVoid::Void { .. } => Ending::Void(void),
            TypeOrVoid::Type(Type { base, dimensions }) => {
                let applied = match &base.kind {
                    BaseKind::Class(class) => class.applied(),
                    BaseKind::Primitive(_) => None,
                };
                let mut dimensions = dimensions.into_iter();
                match (applied, dimensions.next()) {
                    (Some(_), Some(first)) => Ending::Closed {
                        base,
                        first,
                        dimensions: dimensions.collect(),
                    },
                    (_, first) => Ending::Open(Type {
                        base,
                        dimensions: first.into_iter().chain(dimensions).collect(),
                    }),
                }
            }
        }
    }
}

pub(crate) trait Annotated {
    fn annotated(&self) -> Option<usize>;
}

pub(super) fn annotated_dimension(
    term: Option<&Dimension>,
    continued: &[Dimension],
) -> Option<usize> {
    match term.and_then(|dimension| dimension.annotations.first()) {
        Some(annotation) => Some(annotation.at.at),
        None => continued
            .iter()
            .find(|dimension| !dimension.annotations.is_empty())
            .map(|dimension| dimension.open.at),
    }
}

impl TypeRest {
    pub(super) fn annotated_dimension(&self, ty: &Type) -> Option<usize> {
        match (&self.bracketed, &*self.selected) {
            (Some(bracketed), _) => {
                annotated_dimension(Some(&bracketed.first), &bracketed.dimensions)
            }
            (None, []) => ty.annotated_dimension(),
            (None, [_, ..]) => None,
        }
    }

    pub(super) fn annotated(
        &self,
        base: Option<&Annotation>,
        ty: &Type,
        arguments: Option<&TypeArguments>,
    ) -> Option<usize> {
        let innermost = match &*self.selected {
            [] => None,
            [_, ..] => base,
        };
        self.annotated_dimension(ty)
            .or_else(|| {
                self.selected
                    .iter()
                    .rev()
                    .find_map(|selected| selected.type_annotations.first())
                    .or(innermost)
                    .map(|annotation| annotation.at.at)
            })
            .or_else(|| ty.annotated(base))
            .or_else(|| {
                arguments
                    .into_iter()
                    .chain(
                        self.selected
                            .iter()
                            .filter_map(|selected| selected.arguments.as_ref()),
                    )
                    .find_map(Annotated::annotated)
            })
    }
}

impl Type {
    fn annotated_dimension(&self) -> Option<usize> {
        match (&self.base.kind, self.dimensions.split_first()) {
            (BaseKind::Class(_), Some((first, later))) => annotated_dimension(Some(first), later),
            (BaseKind::Primitive(_), _) | (BaseKind::Class(_), None) => {
                annotated_dimension(None, &self.dimensions)
            }
        }
    }

    pub(super) fn annotated(&self, base: Option<&Annotation>) -> Option<usize> {
        let element = match &self.base.kind {
            BaseKind::Primitive(_) => base.map(|annotation| annotation.at.at),
            BaseKind::Class(class) => class.annotated(base),
        };
        self.annotated_dimension().or(element)
    }
}

impl<A: Annotated> ClassType<A> {
    pub(super) fn annotated(&self, base: Option<&Annotation>) -> Option<usize> {
        let named = self
            .members
            .iter()
            .rev()
            .find_map(|member| member.annotations.first())
            .or(base);
        let arguments = self.arguments.iter().chain(
            self.members
                .iter()
                .filter_map(|member| member.arguments.as_ref()),
        );
        named
            .map(|annotation| annotation.at.at)
            .or_else(|| arguments.into_iter().find_map(Annotated::annotated))
    }
}

impl<A: Annotated> Annotated for TypeArguments<A> {
    fn annotated(&self) -> Option<usize> {
        std::iter::once(self.first.as_ref())
            .chain(self.rest.iter().map(|(_, argument)| argument))
            .find_map(Annotated::annotated)
    }
}

impl<A: Annotated> Annotated for CreatorArguments<A> {
    fn annotated(&self) -> Option<usize> {
        match self {
            CreatorArguments::Diamond { .. } => None,
            CreatorArguments::Arguments(arguments) => arguments.annotated(),
        }
    }
}

impl Annotated for TypeOrVoid {
    fn annotated(&self) -> Option<usize> {
        match self {
            TypeOrVoid::Void { annotations, .. } => {
                annotations.first().map(|annotation| annotation.at.at)
            }
            TypeOrVoid::Type(ty) => ty.annotated(ty.base.annotations.first()),
        }
    }
}

impl Annotated for Argument {
    fn annotated(&self) -> Option<usize> {
        match self {
            Argument::Type(ty) => ty.annotated(),
            Argument::Wildcard {
                annotations, bound, ..
            } => match annotations.first() {
                Some(annotation) => Some(annotation.at.at),
                None => bound.as_ref().and_then(|(_, ty)| ty.annotated()),
            },
        }
    }
}

impl Annotated for ArgumentType {
    fn annotated(&self) -> Option<usize> {
        match &self.ty {
            TypeOrVoid::Void { .. } => self.ty.annotated(),
            TypeOrVoid::Type(ty) => self.rest.annotated(ty.base.annotations.first(), ty, None),
        }
    }
}

const RESTRICTED_TYPE_NAMES: [&str; 5] = ["var", "yield", "record", "sealed", "permits"];

impl Type {
    pub(super) fn named(&self) -> Option<TypeName> {
        match &self.base {
            Base {
                kind:
                    BaseKind::Class(ClassType {
                        name,
                        arguments: None,
                        members,
                    }),
                ..
            } if members.is_empty() => Some(*name),
            Base { .. } => None,
        }
    }

    pub(super) fn restriction(&self) -> Restriction {
        let refused = |word: &'static str, name: Lexeme| RestrictedName {
            word,
            at: self
                .dimensions
                .first()
                .map_or(name.at, |dimension| dimension.open.at),
        };
        match (self.named(), shape(&self.dimensions)) {
            (
                None
                | Some(TypeName {
                    kind: NameKind::Plain,
                    ..
                }),
                _,
            )
            | (
                Some(TypeName {
                    kind: NameKind::Var | NameKind::Restricted(_),
                    ..
                }),
                Dimensions::Annotated,
            ) => Restriction::Unrestricted,
            (
                Some(TypeName {
                    lexeme,
                    kind: NameKind::Var,
                }),
                Dimensions::Absent,
            ) => Restriction::Var(Arrayed::No, refused("var", lexeme)),
            (
                Some(TypeName {
                    lexeme,
                    kind: NameKind::Var,
                }),
                Dimensions::Plain,
            ) => Restriction::Var(Arrayed::Yes, refused("var", lexeme)),
            (
                Some(TypeName {
                    lexeme,
                    kind: NameKind::Restricted(word),
                }),
                Dimensions::Absent | Dimensions::Plain,
            ) => Restriction::Restricted(refused(word, lexeme)),
        }
    }
}

impl TypeOrVoid {
    pub(super) fn restriction(&self) -> Restriction {
        match self {
            TypeOrVoid::Void { .. } => Restriction::Unrestricted,
            TypeOrVoid::Type(ty) => ty.restriction(),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct SimpleName;

impl Grammar for SimpleName {
    type Output = TypeName;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, TypeName> {
        let (name, rest) = Name.run(input)?;
        let spelled = Spelling(name.token, input.scan.scanned);
        let kind = match RESTRICTED_TYPE_NAMES.iter().find(|word| spelled == **word) {
            Some(&"var") => NameKind::Var,
            Some(word) => NameKind::Restricted(word),
            None => NameKind::Plain,
        };
        Ok((TypeName { lexeme: name, kind }, rest))
    }
}

#[derive(Clone)]
pub(crate) struct Dimension {
    pub(crate) annotations: Vec<Annotation>,
    pub(crate) open: Lexeme,
    pub(crate) close: Lexeme,
}

pub(super) fn shape(dimensions: &[Dimension]) -> Dimensions {
    match (
        dimensions.is_empty(),
        dimensions
            .iter()
            .any(|dimension| !dimension.annotations.is_empty()),
    ) {
        (true, _) => Dimensions::Absent,
        (false, false) => Dimensions::Plain,
        (false, true) => Dimensions::Annotated,
    }
}

#[derive(Clone, Copy)]
pub(super) struct AnnotationsGrammar;

impl Grammar for AnnotationsGrammar {
    type Output = Vec<Annotation>;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Vec<Annotation>> {
        Term(
            input.scan.mode,
            Many(Map(Seq(Peek(AT), AnnotationGrammar), |((), annotation)| {
                annotation
            })),
        )
        .run(input)
    }
}

pub(super) const ANNOTATIONS: AnnotationsGrammar = AnnotationsGrammar;

pub(crate) struct Unbracketed {
    pub(super) first: Box<Annotation>,
    pub(super) rest: Vec<Annotation>,
}

impl Unbracketed {
    pub(super) fn read(annotations: Vec<Annotation>) -> Option<Unbracketed> {
        let mut annotations = annotations.into_iter();
        annotations.next().map(|first| Unbracketed {
            first: Box::new(first),
            rest: annotations.collect(),
        })
    }
}

#[derive(Clone, Copy)]
pub(super) struct BracketsOpt;

impl Grammar for BracketsOpt {
    type Output = (Vec<Dimension>, Option<Unbracketed>);
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (Vec<Dimension>, Option<Unbracketed>)> {
        self.gather(Vec::new(), input)
    }
}

impl BracketsOpt {
    fn gather<'a>(
        &self,
        mut read: Vec<Dimension>,
        input: Input<'a>,
    ) -> Ran<'a, (Vec<Dimension>, Option<Unbracketed>)> {
        let (annotations, after) = ANNOTATIONS.run(input)?;
        match after.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Punct(Punct::LBracket)) => {
                let ((open, close), rest) = Seq(LEFT_BRACKET, RIGHT_BRACKET).run(after)?;
                read.push(Dimension {
                    annotations,
                    open,
                    close,
                });
                self.gather(read, rest)
            }
            Some(_) | None => Ok(((read, Unbracketed::read(annotations)), after)),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Refusing<G>(pub(super) G);

impl<T, G: Grammar<Output = (T, Option<Unbracketed>), Failure = Failure>> Grammar for Refusing<G> {
    type Output = T;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, T> {
        let ((read, unbracketed), rest) = self.0.run(input)?;
        let pushed = match (unbracketed, rest.scan.pushback) {
            (None, _) => rest.scan.pushed,
            (Some(Unbracketed { first, .. }), PushBack::Permitted) => Some(first.at.at),
            (Some(Unbracketed { first, .. }), PushBack::Refused) => {
                return Err(illegal(rest.scan.mode, first.at.at, rest));
            }
        };
        Ok((
            read,
            Input {
                scan: Scan {
                    pushed,
                    ..rest.scan
                },
                ..rest
            },
        ))
    }
}

pub(super) type DimensionsGrammar = Refusing<BracketsOpt>;

pub(super) const DIMENSIONS: DimensionsGrammar = Refusing(BracketsOpt);

pub(super) const PRIMITIVE: OneOf = OneOf(&[
    TokenKind::Keyword(Keyword::Boolean),
    TokenKind::Keyword(Keyword::Byte),
    TokenKind::Keyword(Keyword::Short),
    TokenKind::Keyword(Keyword::Int),
    TokenKind::Keyword(Keyword::Long),
    TokenKind::Keyword(Keyword::Char),
    TokenKind::Keyword(Keyword::Float),
    TokenKind::Keyword(Keyword::Double),
]);

const NAME_START: OneOf = OneOf(&[
    TokenKind::Identifier,
    TokenKind::Keyword(Keyword::Underscore),
    TokenKind::Keyword(Keyword::Assert),
    TokenKind::Keyword(Keyword::Enum),
]);

const LESS_THAN: OneOf = OneOf(&[TokenKind::Punct(Punct::Lt)]);

const GREATER: OneOf = OneOf(&[TokenKind::Punct(Punct::Gt)]);

const QUESTION: OneOf = OneOf(&[TokenKind::Punct(Punct::Question)]);

const BOUND_KIND: OneOf = OneOf(&[
    TokenKind::Keyword(Keyword::Extends),
    TokenKind::Keyword(Keyword::Super),
]);

type Bound = Alt<
    Seq<OneOf, ParsedArgumentGrammar>,
    Alt<
        Refuse<(Lexeme, ArgumentType)>,
        Alt<Refuse<(Lexeme, ArgumentType)>, Refuse<(Lexeme, ArgumentType)>>,
    >,
>;

#[derive(Clone, Copy)]
pub(super) struct NamedWildcard;

impl Grammar for NamedWildcard {
    type Output = Argument;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Argument, Miss> {
        let (question, name) = Ahead(QUESTION, IDENTIFIER).run(input)?;
        Err(Miss::Failed(Failure {
            reason: Reason::Failed(Proposition {
                message: Message::ExpectedWildcardBound,
                rule: Rule::Earlier(question.at),
                at: name.pos + 1,
                severed: name.severed,
            }),
            committed: true,
        }))
    }
}

pub(super) type ArgumentGrammar = Map<
    Seq<
        AnnotationsGrammar,
        Alt<
            NamedWildcard,
            Alt<
                Map<
                    Seq<OneOf, Opt<Bound>>,
                    fn((Lexeme, Option<(Lexeme, ArgumentType)>)) -> Argument,
                >,
                Map<ParsedArgumentGrammar, fn(ArgumentType) -> Argument>,
            >,
        >,
    >,
    fn((Vec<Annotation>, Argument)) -> Argument,
>;

pub(super) const ARGUMENT: ArgumentGrammar = Map(
    Seq(
        ANNOTATIONS,
        Alt(
            NamedWildcard,
            Alt(
                Map(
                    Seq(
                        QUESTION,
                        Opt(Alt(
                            Seq(BOUND_KIND, PARSED_ARGUMENT),
                            Alt(
                                Refuse(
                                    TokenKind::Keyword(Keyword::Underscore),
                                    Message::UnderscoreName,
                                    Rule::Current,
                                    PhantomData,
                                ),
                                Alt(
                                    Refuse(
                                        TokenKind::Keyword(Keyword::Assert),
                                        Message::AssertName,
                                        Rule::Current,
                                        PhantomData,
                                    ),
                                    Refuse(
                                        TokenKind::Keyword(Keyword::Enum),
                                        Message::EnumName,
                                        Rule::Current,
                                        PhantomData,
                                    ),
                                ),
                            ),
                        )),
                    ),
                    |(question, bound)| Argument::Wildcard {
                        annotations: Vec::new(),
                        question,
                        bound,
                    },
                ),
                Map(PARSED_ARGUMENT, Argument::Type),
            ),
        ),
    ),
    |(annotations, argument)| match argument {
        Argument::Wildcard {
            question, bound, ..
        } => Argument::Wildcard {
            annotations,
            question,
            bound,
        },
        Argument::Type(ArgumentType { ty, rest }) => Argument::Type(ArgumentType {
            ty: ANNOTATED((annotations, ty)),
            rest,
        }),
    },
);

type ArgumentListGrammar = Seq<ArgumentGrammar, Many<Seq<Is, ArgumentGrammar>>>;

const ARGUMENT_LIST: ArgumentListGrammar = Seq(ARGUMENT, Many(Seq(COMMA, ARGUMENT)));

#[derive(Clone, Copy)]
pub(super) struct Finished<T>(T);

impl<T: Grammar<Output = TypeOrVoid, Failure = Failure>> Grammar for Finished<T> {
    type Output = Selection;
    type Failure = Failure;
    #[inline(never)]
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Selection> {
        let (ty, rest) = self.0.run(input)?;
        ty.select(rest)
    }
}

impl TypeOrVoid {
    pub(super) fn select(self, input: Input<'_>) -> Ran<'_, Selection> {
        match input.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Punct(Punct::Dot)) => match self.ending() {
                Ending::Open(ty) => {
                    let (selected, rest) = TYPE_REST.run(input)?;
                    Ok((Selection::Selects(ty, selected), rest))
                }
                ending => Ok((Selection::Plain(ending.into()), input)),
            },
            Some(_) | None => Ok((Selection::Plain(self), input)),
        }
    }
}

impl From<Ending<TypeOrVoid, Type, Base<TypeArguments>>> for TypeOrVoid {
    fn from(ending: Ending<TypeOrVoid, Type, Base<TypeArguments>>) -> Self {
        match ending {
            Ending::Void(void) => void,
            Ending::Open(ty) => TypeOrVoid::Type(ty),
            Ending::Closed {
                base,
                first,
                dimensions,
            } => TypeOrVoid::Type(Type {
                base,
                dimensions: std::iter::once(first).chain(dimensions).collect(),
            }),
        }
    }
}

pub(super) enum Selection {
    Plain(TypeOrVoid),
    Selects(Type, TypeRest),
}

impl From<Selection> for ArgumentType {
    fn from(selection: Selection) -> Self {
        match selection {
            Selection::Plain(ty) => ArgumentType {
                ty,
                rest: TypeRest::default(),
            },
            Selection::Selects(ty, rest) => ArgumentType {
                ty: TypeOrVoid::Type(ty),
                rest,
            },
        }
    }
}

struct Kept(Option<Unbracketed>);

impl Grammar for Kept {
    type Output = (TypeRest, Option<Unbracketed>);
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (TypeRest, Option<Unbracketed>)> {
        let pushed = match &self.0 {
            None => input.scan.pushed,
            Some(Unbracketed { first, .. }) => Some(first.at.at),
        };
        TypeRestGrammar.run(Input {
            scan: Scan {
                pushed,
                ..input.scan
            },
            ..input
        })
    }
}

#[derive(Clone, Copy)]
pub(super) struct PushedSelection(pub(super) Mode);

impl Grammar for PushedSelection {
    type Output = (Selection, Option<Unbracketed>);
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (Selection, Option<Unbracketed>)> {
        let ((ty, unbracketed), rest) = Map(
            Seq(ANNOTATIONS, Term(self.0, PUSHED_TYPE_OR_VOID)),
            |(annotations, (read, unbracketed)): (Vec<Annotation>, Pushed)| {
                (ANNOTATED((annotations, read)), unbracketed)
            },
        )
        .run(input)?;
        let next = rest.current().map(|lexeme| lexeme.token.kind);
        if let (Some(Unbracketed { first, .. }), PushBack::Refused) =
            (&unbracketed, rest.scan.pushback)
        {
            return Err(illegal(self.0, first.at.at, rest));
        }
        match (unbracketed, ty.ending(), next) {
            (unbracketed, Ending::Open(ty), Some(TokenKind::Punct(Punct::Dot))) => {
                let ((selected, unbracketed), after) = Term(self.0, Kept(unbracketed)).run(rest)?;
                Ok(((Selection::Selects(ty, selected), unbracketed), after))
            }
            (unbracketed, ending, _) => Ok(((Selection::Plain(ending.into()), unbracketed), rest)),
        }
    }
}

type ListGrammar = Seq<ArgumentListGrammar, Close>;

const LIST: ListGrammar = Seq(ARGUMENT_LIST, Close);

type Listed<A = Argument> = ((A, Vec<(Lexeme, A)>), Closing);

macro_rules! listed {
    () => {
        |(open, ((first, rest), close))| TypeArguments {
            open,
            first: Box::new(first),
            rest,
            close,
        }
    };
}

const LISTED: fn((Lexeme, Listed)) -> TypeArguments = listed!();

type TypeArgumentsGrammar = Map<Seq<OneOf, ListGrammar>, fn((Lexeme, Listed)) -> TypeArguments>;

pub(super) const TYPE_ARGUMENTS: TypeArgumentsGrammar = Map(Seq(LESS_THAN, LIST), LISTED);

type AcceptedListGrammar = Seq<ArgumentListGrammar, Map<Is, fn(Lexeme) -> Closing>>;

pub(super) type AcceptedTypeArgumentsGrammar =
    Map<Seq<OneOf, AcceptedListGrammar>, fn((Lexeme, Listed)) -> TypeArguments>;

pub(super) const ACCEPTED_TYPE_ARGUMENTS: AcceptedTypeArgumentsGrammar = Map(
    Seq(
        LESS_THAN,
        Seq(ARGUMENT_LIST, Map(Is(Accept::Greater), Closing::Whole)),
    ),
    LISTED,
);

type ExpressionListGrammar =
    Seq<Seq<ParsedArgumentGrammar, Many<Seq<Is, ParsedArgumentGrammar>>>, Close>;

const EXPRESSION_LIST: ExpressionListGrammar = Seq(
    Seq(PARSED_ARGUMENT, Many(Seq(COMMA, PARSED_ARGUMENT))),
    Close,
);

pub(super) type ExpressionArgumentsGrammar = Map<
    Seq<OneOf, ExpressionListGrammar>,
    fn((Lexeme, Listed<ArgumentType>)) -> TypeArguments<ArgumentType>,
>;

pub(super) const EXPRESSION_ARGUMENTS: ExpressionArgumentsGrammar =
    Map(Seq(LESS_THAN, EXPRESSION_LIST), listed!());

pub(crate) enum Opened<A = Argument> {
    Diamond(Lexeme),
    Listed(Box<Listed<A>>),
}

pub(super) type CreatorArgumentsGrammar = Map<
    Seq<OneOf, Alt<Map<OneOf, fn(Lexeme) -> Opened>, Map<ListGrammar, fn(Listed) -> Opened>>>,
    fn((Lexeme, Opened)) -> CreatorArguments,
>;

pub(super) const CREATOR_ARGUMENTS: CreatorArgumentsGrammar = Map(
    Seq(
        LESS_THAN,
        Alt(
            Map(GREATER, Opened::Diamond),
            Map(LIST, |listed| Opened::Listed(Box::new(listed))),
        ),
    ),
    |(open, opened)| match opened {
        Opened::Diamond(close) => CreatorArguments::Diamond { open, close },
        Opened::Listed(listed) => CreatorArguments::Arguments(LISTED((open, *listed))),
    },
);

pub(super) type InnerArgumentsGrammar = Map<
    Seq<
        OneOf,
        Alt<
            Map<OneOf, fn(Lexeme) -> Opened<ArgumentType>>,
            Map<ExpressionListGrammar, fn(Listed<ArgumentType>) -> Opened<ArgumentType>>,
        >,
    >,
    fn((Lexeme, Opened<ArgumentType>)) -> CreatorArguments<ArgumentType>,
>;

pub(super) const INNER_ARGUMENTS: InnerArgumentsGrammar = Map(
    Seq(
        LESS_THAN,
        Alt(
            Map(GREATER, Opened::Diamond),
            Map(EXPRESSION_LIST, |listed| Opened::Listed(Box::new(listed))),
        ),
    ),
    |(open, opened)| match opened {
        Opened::Diamond(close) => CreatorArguments::Diamond { open, close },
        Opened::Listed(listed) => CreatorArguments::Arguments((listed!())((open, *listed))),
    },
);

#[derive(Clone, Copy)]
pub(super) struct Arguments;

impl Grammar for Arguments {
    type Output = TypeArguments;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, TypeArguments, Miss> {
        TYPE_ARGUMENTS.run(input)
    }
}

pub(super) const UNTYPED: Opt<Refuse<()>> = Opt(Refuse(
    TokenKind::Punct(Punct::Lt),
    Message::IllegalStartOfType,
    Rule::Current,
    PhantomData,
));

type MemberGrammar<A, O> = Map<
    Seq<Is, Seq<Opt<Refuse<()>>, Seq<AnnotationsGrammar, Seq<Name, Opt<A>>>>>,
    fn((Lexeme, (Option<()>, (Vec<Annotation>, (Lexeme, Option<O>))))) -> Member<O>,
>;

const MEMBER: MemberGrammar<Arguments, TypeArguments> = Map(
    Seq(
        DOT,
        Seq(UNTYPED, Seq(ANNOTATIONS, Seq(Name, Opt(Arguments)))),
    ),
    |(dot, (_, (annotations, (name, arguments))))| Member {
        lost: Vec::new(),
        dot,
        annotations,
        name,
        arguments,
    },
);

type ClassTypeGrammar<A, O> = Map<
    Seq<SimpleName, Seq<Opt<A>, Many<MemberGrammar<A, O>>>>,
    fn((TypeName, (Option<O>, Vec<Member<O>>))) -> ClassType<O>,
>;

const CLASS_TYPE: ClassTypeGrammar<Arguments, TypeArguments> = Map(
    Seq(SimpleName, Seq(Opt(Arguments), Many(MEMBER))),
    |(name, (arguments, members))| ClassType {
        name,
        arguments,
        members,
    },
);

type BaseGrammar<A, O> = Map<
    Seq<
        AnnotationsGrammar,
        Alt<
            Map<OneOf, fn(Lexeme) -> BaseKind<O>>,
            Alt<
                Map<
                    Seq<Peek<OneOf>, Cut<ClassTypeGrammar<A, O>>>,
                    fn(((), ClassType<O>)) -> BaseKind<O>,
                >,
                Untyped<BaseKind<O>>,
            >,
        >,
    >,
    fn((Vec<Annotation>, BaseKind<O>)) -> Base<O>,
>;

macro_rules! base {
    ($class:expr, $fallback:expr) => {
        Map(
            Seq(
                ANNOTATIONS,
                Alt(
                    Map(PRIMITIVE, BaseKind::Primitive),
                    Alt(
                        Map(Seq(Peek(NAME_START), Cut($class)), |((), class)| {
                            BaseKind::Class(class)
                        }),
                        $fallback,
                    ),
                ),
            ),
            |(annotations, kind)| Base { annotations, kind },
        )
    };
}

#[derive(Clone, Copy)]
pub(super) struct Untyped<T>(PhantomData<fn() -> T>);

impl<T> Grammar for Untyped<T> {
    type Output = T;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, T> {
        let refused = Fail(Message::IllegalStartOfType, Rule::Current, PhantomData);
        match input.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Keyword(Keyword::Switch)) => match Unary.run(input) {
                Ok(_) => refused.run(input),
                Err(failure) => Err(failure),
            },
            _ => refused.run(input),
        }
    }
}

pub(super) const TYPE_BASE: BaseGrammar<Arguments, TypeArguments> =
    base!(CLASS_TYPE, Untyped(PhantomData));

#[derive(Clone, Copy)]
pub(super) struct TypeTerm;

impl Grammar for TypeTerm {
    type Output = (Type, Option<Unbracketed>);
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (Type, Option<Unbracketed>)> {
        let ((base, bracketed), rest) = Seq(TYPE_BASE, BracketsOpt).run(input)?;
        match bracketed {
            (dimensions, None) => Ok(((Type { base, dimensions }, None), rest)),
            (dimensions, Some(unbracketed)) => {
                self.select(Type { base, dimensions }, unbracketed, rest)
            }
        }
    }
}

impl TypeTerm {
    fn select<'a>(
        &self,
        ty: Type,
        unbracketed: Unbracketed,
        input: Input<'a>,
    ) -> Ran<'a, (Type, Option<Unbracketed>)> {
        match (
            ty.base,
            ty.dimensions.is_empty(),
            input.current().map(|lexeme| lexeme.token.kind),
        ) {
            (
                Base {
                    annotations,
                    kind: BaseKind::Class(mut class),
                },
                true,
                Some(TokenKind::Punct(Punct::Dot)),
            ) if let Some(_) = class.applied() => {
                let (((member, more), (dimensions, unbracketed_next)), after) =
                    Seq(Seq(MEMBER, Many(MEMBER)), BracketsOpt).run(input)?;
                class.members.push(Member {
                    lost: std::iter::once(*unbracketed.first)
                        .chain(unbracketed.rest)
                        .collect(),
                    ..member
                });
                class.members.extend(more);
                let ty = Type {
                    base: Base {
                        annotations,
                        kind: BaseKind::Class(class),
                    },
                    dimensions,
                };
                match unbracketed_next {
                    None => Ok(((ty, None), after)),
                    Some(next) => self.select(ty, next, after),
                }
            }
            (
                Base {
                    kind: BaseKind::Class(class),
                    ..
                },
                true,
                next,
            ) if let None = class.applied()
                && (next != Some(TokenKind::Punct(Punct::Ellipsis))
                    || matches!(input.scan.pushback, PushBack::Refused)) =>
            {
                Cut(Fail(
                    Message::IllegalStartOfType,
                    Rule::Earlier(unbracketed.first.at.at),
                    PhantomData,
                ))
                .run(input)
            }
            (base, _, _) => Ok((
                (
                    Type {
                        base,
                        dimensions: ty.dimensions,
                    },
                    Some(unbracketed),
                ),
                input,
            )),
        }
    }
}

pub(super) type TypeGrammar = Term<Refusing<TypeTerm>>;

pub(super) const TYPE: TypeGrammar = Term(Mode::Type, Refusing(TypeTerm));

pub(super) const TYPE_REST: Term<Refusing<TypeRestGrammar>> =
    Term(Mode::Type, Refusing(TypeRestGrammar));

fn selected<'a>(
    kind: &BaseKind<TypeArguments>,
    input: Input<'a>,
) -> Result<Option<Input<'a>>, Failure> {
    match (kind, input.current().map(|lexeme| lexeme.token.kind)) {
        (BaseKind::Class(class), Some(TokenKind::Punct(Punct::Dot)))
            if let Some(_) = class.applied() =>
        {
            Ok(None)
        }
        (_, Some(TokenKind::Punct(Punct::Dot))) => {
            let (_, after) = TYPE_REST.run(input)?;
            Ok(Some(after))
        }
        (_, _) => Ok(None),
    }
}

#[derive(Clone, Copy)]
pub(super) struct Unselected<N>(pub(super) N);

impl<N: Grammar<Failure = Failure>> Grammar for Unselected<N> {
    type Output = Type;
    type Failure = Failure;
    #[inline(never)]
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Type> {
        let read = TYPE.run(input);
        if let Ok((ty, rest)) = &read
            && let Some(after) = selected(&ty.base.kind, *rest)?
        {
            self.0.run(after)?;
        }
        read
    }
}

type QualifiedMemberGrammar = Map<
    Seq<Is, Seq<AnnotationsGrammar, Name>>,
    fn((Lexeme, (Vec<Annotation>, Lexeme))) -> Member<TypeArguments>,
>;

type ThrownGrammar = Map<
    Seq<AnnotationsGrammar, Seq<SimpleName, Many<QualifiedMemberGrammar>>>,
    fn((Vec<Annotation>, (TypeName, Vec<Member<TypeArguments>>))) -> Type,
>;

pub(super) const THROWN_TYPE: ThrownGrammar = Map(
    Seq(
        ANNOTATIONS,
        Seq(
            SimpleName,
            Many(Map(
                Seq(DOT, Seq(ANNOTATIONS, Name)),
                |(dot, (annotations, name))| Member {
                    lost: Vec::new(),
                    dot,
                    annotations,
                    name,
                    arguments: None,
                },
            )),
        ),
    ),
    |(annotations, (name, members))| Type {
        base: Base {
            annotations,
            kind: BaseKind::Class(ClassType {
                name,
                arguments: None,
                members,
            }),
        },
        dimensions: Vec::new(),
    },
);

const VOID: OneOf = OneOf(&[TokenKind::Keyword(Keyword::Void)]);

const ANNOTATED: fn((Vec<Annotation>, TypeOrVoid)) -> TypeOrVoid = |(annotations, read)| match read
{
    TypeOrVoid::Void { keyword, .. } => TypeOrVoid::Void {
        annotations,
        keyword,
    },
    TypeOrVoid::Type(Type { base, dimensions }) => TypeOrVoid::Type(Type {
        base: Base {
            annotations: annotations.into_iter().chain(base.annotations).collect(),
            kind: base.kind,
        },
        dimensions,
    }),
};

pub(super) type TypeOrVoidGrammar<G> = Map<
    Seq<
        AnnotationsGrammar,
        Alt<Map<OneOf, fn(Lexeme) -> TypeOrVoid>, Map<G, fn(Type) -> TypeOrVoid>>,
    >,
    fn((Vec<Annotation>, TypeOrVoid)) -> TypeOrVoid,
>;

macro_rules! type_or_void {
    ($ty:expr) => {
        Map(
            Seq(
                ANNOTATIONS,
                Alt(
                    Map(VOID, |keyword| TypeOrVoid::Void {
                        annotations: Vec::new(),
                        keyword,
                    }),
                    Map($ty, TypeOrVoid::Type),
                ),
            ),
            ANNOTATED,
        )
    };
}

pub(super) const TYPE_OR_VOID: TypeOrVoidGrammar<TypeGrammar> = type_or_void!(TYPE);

type Pushed = (TypeOrVoid, Option<Unbracketed>);

type PushedGrammar =
    Alt<Map<OneOf, fn(Lexeme) -> Pushed>, Map<TypeTerm, fn((Type, Option<Unbracketed>)) -> Pushed>>;

const PUSHED_TYPE_OR_VOID: PushedGrammar = Alt(
    Map(VOID, |keyword| {
        (
            TypeOrVoid::Void {
                annotations: Vec::new(),
                keyword,
            },
            None,
        )
    }),
    Map(TypeTerm, |(ty, unbracketed)| {
        (TypeOrVoid::Type(ty), unbracketed)
    }),
);

#[derive(Clone, Copy)]
pub(super) struct Refused<G, F>(G, F);

impl<G: Grammar<Failure = Failure>, T, F: Fn(G::Output) -> Result<T, RestrictedName>> Grammar
    for Refused<G, F>
{
    type Output = T;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, T> {
        let (read, rest) = self.0.run(input)?;
        let allowed = (self.1)(read).map_err(|RestrictedName { word, at }| Failure {
            reason: Reason::Failed(Proposition {
                message: Message::NotAllowedHere(word),
                rule: Rule::Earlier(at),
                at: rest.pos,
                severed: rest.severed,
            }),
            committed: true,
        })?;
        Ok((allowed, rest))
    }
}

pub(super) type UnrestrictedGrammar<G, T, U = T> =
    Refused<G, fn(T) -> Result<Unrestricted<U>, RestrictedName>>;

type FinishedTypeGrammar = Finished<Map<TypeGrammar, fn(Type) -> TypeOrVoid>>;

pub(super) const UNRESTRICTED_TYPE: UnrestrictedGrammar<
    FinishedTypeGrammar,
    Selection,
    ArgumentType,
> = Refused(
    Finished(Map(TYPE, TypeOrVoid::Type)),
    UNRESTRICTED_SELECTION,
);

const UNRESTRICTED: fn(TypeOrVoid) -> Result<Unrestricted<TypeOrVoid>, RestrictedName> =
    |ty| match ty.restriction() {
        Restriction::Unrestricted => Ok(Unrestricted(ty)),
        Restriction::Var(_, name) | Restriction::Restricted(name) => Err(name),
    };

pub(super) const UNRESTRICTED_TYPE_OR_VOID: UnrestrictedGrammar<
    TypeOrVoidGrammar<Unselected<Here>>,
    TypeOrVoid,
> = Refused(type_or_void!(Unselected(Here)), UNRESTRICTED);

pub(super) const UNRESTRICTED_NAME: UnrestrictedGrammar<SimpleName, TypeName, Lexeme> =
    Refused(SimpleName, |TypeName { lexeme, kind }| {
        let refused = |word: &'static str| RestrictedName {
            word,
            at: lexeme.at,
        };
        match kind {
            NameKind::Plain => Ok(Unrestricted(lexeme)),
            NameKind::Var => Err(refused("var")),
            NameKind::Restricted(word) => Err(refused(word)),
        }
    });

pub(super) type InferredGrammar<G, T> = Refused<G, fn(T) -> Result<T, RestrictedName>>;

pub(super) const INFERRED_TYPE_OR_VOID: InferredGrammar<
    TypeOrVoidGrammar<Unselected<Alt<Underscore, Name>>>,
    TypeOrVoid,
> = Refused(
    type_or_void!(Unselected(IDENT_OR_UNDERSCORE)),
    |ty| match ty.restriction() {
        Restriction::Unrestricted | Restriction::Var(..) => Ok(ty),
        Restriction::Restricted(name) => Err(name),
    },
);

pub(super) type ParsedTypeGrammar = Map<
    UnrestrictedGrammar<TypeOrVoidGrammar<Unselected<Here>>, TypeOrVoid>,
    fn(Unrestricted<TypeOrVoid>) -> TypeOrVoid,
>;

pub(super) const PARSED_TYPE: ParsedTypeGrammar =
    Map(UNRESTRICTED_TYPE_OR_VOID, |Unrestricted(ty)| ty);

pub(super) type ParsedArgumentGrammar = Map<
    UnrestrictedGrammar<Finished<TypeOrVoidGrammar<TypeGrammar>>, Selection, ArgumentType>,
    fn(Unrestricted<ArgumentType>) -> ArgumentType,
>;

const PARSED_ARGUMENT: ParsedArgumentGrammar = Map(
    Refused(Finished(TYPE_OR_VOID), UNRESTRICTED_SELECTION),
    |Unrestricted(argument)| argument,
);

impl From<Unrestricted<Type>> for Construct {
    fn from(Unrestricted(ty): Unrestricted<Type>) -> Self {
        Construct::Type(ty)
    }
}

pub(super) const SELECTED_TYPE_OR_VOID: Refusing<PushedSelection> =
    Refusing(PushedSelection(Mode::Type));

pub(super) const UNRESTRICTED_SELECTION: fn(
    Selection,
) -> Result<Unrestricted<ArgumentType>, RestrictedName> = |selection| match selection {
    Selection::Plain(ty) => {
        UNRESTRICTED(ty).map(|Unrestricted(ty)| Unrestricted(Selection::Plain(ty).into()))
    }
    Selection::Selects(..) => Ok(Unrestricted(selection.into())),
};

pub(super) const UNRESTRICTED_SELECTED_TYPE_OR_VOID: UnrestrictedGrammar<
    Refusing<PushedSelection>,
    Selection,
    ArgumentType,
> = Refused(SELECTED_TYPE_OR_VOID, UNRESTRICTED_SELECTION);

impl From<Unrestricted<TypeOrVoid>> for Construct {
    fn from(Unrestricted(ty): Unrestricted<TypeOrVoid>) -> Self {
        Construct::TypeOrVoid(ty)
    }
}

#[cfg(test)]
mod tests {
    use super::Dimensions;
    use crate::parser::grammar::Pushing;
    use crate::parser::syntax::Element;
    use crate::parser::{Diagnostic, ParseError};
    use crate::parser::{Parser, Scanned};

    #[test]
    fn when_annotations_with_each_source_then_returns_the_annotations_read() {
        let cases = [
            (
                "@A @B(1) x",
                "(Annotation (QualifiedName))(Annotation (QualifiedName) (AnnotationArguments (Literal)))",
                "@A @B(1)",
            ),
            ("@A x", "(Annotation (QualifiedName))", "@A"),
            ("x", "", ""),
        ];
        for (source, trees, text) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let read = parser
                .read(super::ANNOTATIONS)
                .expect("the annotations read");
            let split = parser.scan.split(parser.severed);
            let annotations: Vec<Element> = read
                .into_iter()
                .flat_map(|annotation| {
                    parser.thread(super::super::projection::Piece::from(annotation), &split)
                })
                .collect();

            let shown: String = annotations
                .iter()
                .map(|element| match element {
                    Element::Node(node) => node.to_string(),
                    Element::Token(_) => String::new(),
                })
                .collect();
            let read: String = annotations
                .iter()
                .flat_map(Element::tokens)
                .map(|token| &source[token.start..token.end])
                .collect();
            assert_eq!((shown.as_str(), read.as_str()), (trees, text), "{source}");
        }
    }

    #[test]
    fn when_unbracketed_with_annotations_then_returns_the_first_and_the_rest_or_none() {
        let cases = [
            ("x", None),
            ("@A x", Some((0, 0))),
            ("@A @B @C x", Some((0, 2))),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let annotations = Parser::from(&scanned)
                .read(super::ANNOTATIONS)
                .expect("the annotations read");

            let read = super::Unbracketed::read(annotations)
                .map(|unbracketed| (unbracketed.first.at.token.start, unbracketed.rest.len()));

            assert_eq!(read, expected, "{source}");
        }
    }

    #[test]
    fn when_brackets_with_each_source_then_returns_the_dimensions_and_the_annotations_without_one()
    {
        type Read<'c> = Result<(Vec<usize>, Dimensions, Vec<usize>, &'c str), (usize, &'c str)>;
        let cases: [(&str, Read); 9] = [
            ("x", Ok((vec![], Dimensions::Absent, vec![], "x"))),
            ("[] [] x", Ok((vec![0, 0], Dimensions::Plain, vec![], "x"))),
            (
                "[] @A [] x",
                Ok((vec![0, 1], Dimensions::Annotated, vec![], "x")),
            ),
            (
                "@A @B [] x",
                Ok((vec![2], Dimensions::Annotated, vec![], "x")),
            ),
            ("@A x", Ok((vec![], Dimensions::Absent, vec![0], "x"))),
            (
                "[] @A @B(1) ...",
                Ok((vec![0], Dimensions::Plain, vec![3, 6], "...")),
            ),
            ("[ x", Err((1, "']' expected"))),
            ("@A [1]", Err((4, "']' expected"))),
            ("[] @A(, x", Err((6, "illegal start of expression"))),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let read = parser
                .read(super::BracketsOpt)
                .map(|(dimensions, unbracketed)| {
                    let next = parser
                        .read(super::super::grammar::Any)
                        .expect("a token follows");
                    (
                        dimensions
                            .iter()
                            .map(|dimension| dimension.annotations.len())
                            .collect::<Vec<_>>(),
                        super::shape(&dimensions),
                        unbracketed
                            .into_iter()
                            .flat_map(|unbracketed| {
                                std::iter::once(*unbracketed.first).chain(unbracketed.rest)
                            })
                            .map(|annotation| annotation.at.token.start)
                            .collect::<Vec<_>>(),
                        &source[next.token.start..next.token.end],
                    )
                });

            assert_eq!(
                read,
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
    fn when_refusing_with_annotations_without_a_bracket_then_returns_javac_s_error_at_the_first() {
        let brackets = |mode| {
            move |parser: &mut Parser| {
                parser
                    .read(super::Opt(super::Term(mode, super::DIMENSIONS)))
                    .map(|dimensions| dimensions.map_or(0, |dimensions| dimensions.len()))
            }
        };
        let rest = |parser: &mut Parser| {
            parser
                .read(super::TYPE_REST)
                .map(|rest| rest.selected.len())
        };
        let selected = |parser: &mut Parser| {
            parser
                .read(super::SELECTED_TYPE_OR_VOID)
                .map(|selection| super::ArgumentType::from(selection).rest.selected.len())
        };
        type Count<'c> = &'c dyn Fn(&mut Parser) -> Result<usize, ParseError>;
        let cases: [(&str, Count, _); 8] = [
            ("[] [] x", &brackets(super::Mode::Type), Ok(2)),
            (
                "[] @A @B x",
                &brackets(super::Mode::Type),
                Err((3, "illegal start of type")),
            ),
            (
                "@A x",
                &brackets(super::Mode::Lambdas),
                Err((0, "illegal start of expression")),
            ),
            (".b.c x", &rest, Ok(2)),
            (".b @A x", &rest, Err((3, "illegal start of type"))),
            (".b[] @A x", &rest, Err((5, "illegal start of type"))),
            ("int.b.c x", &selected, Ok(2)),
            ("int.b @A x", &selected, Err((6, "illegal start of type"))),
        ];
        for (source, take, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let read = take(&mut parser);

            assert_eq!(
                read,
                expected.map_err(|(offset, message): (usize, &str)| {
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
    fn when_refusing_with_annotations_that_may_be_pushed_back_then_returns_the_read_with_their_place()
     {
        let brackets = |parser: &mut Parser| {
            parser
                .read(Pushing(super::DIMENSIONS))
                .map(|(dimensions, pushed)| (dimensions.len(), pushed))
        };
        let rest = |parser: &mut Parser| {
            parser
                .read(Pushing(super::TYPE_REST))
                .map(|(rest, pushed)| (rest.selected.len(), pushed))
        };
        let selected = |parser: &mut Parser| {
            parser
                .read(Pushing(super::SELECTED_TYPE_OR_VOID))
                .map(|(selection, pushed)| {
                    (
                        super::ArgumentType::from(selection).rest.selected.len(),
                        pushed,
                    )
                })
        };
        type Count<'c> = &'c dyn Fn(&mut Parser) -> Result<(usize, Option<usize>), ParseError>;
        let cases: [(&str, Count, _); 6] = [
            ("[] [] x", &brackets, Ok((2, None))),
            ("[] @A @B x", &brackets, Ok((1, Some(3)))),
            (".b.c x", &rest, Ok((2, None))),
            (".b @A x", &rest, Ok((1, Some(3)))),
            ("int.b @A x", &selected, Ok((1, Some(6)))),
            (
                "[] @A(, x",
                &brackets,
                Err((6, "illegal start of expression")),
            ),
        ];
        for (source, take, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let read = take(&mut parser).map(|(count, pushed)| {
                (
                    count,
                    pushed
                        .and_then(|at| scanned.lexeme(at))
                        .map(|lexeme| lexeme.token.start),
                )
            });

            assert_eq!(
                read,
                expected.map_err(|(offset, message): (usize, &str)| {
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
    fn when_type_term_with_annotations_behind_a_plain_name_then_returns_javac_s_error_unless_an_ellipsis_may_take_them()
     {
        let starts = |unbracketed: Option<super::Unbracketed>| {
            unbracketed
                .into_iter()
                .flat_map(|unbracketed| std::iter::once(*unbracketed.first).chain(unbracketed.rest))
                .map(|annotation| annotation.at.token.start)
                .collect::<Vec<_>>()
        };
        let permitted = |parser: &mut Parser| {
            parser
                .read(Pushing(super::TypeTerm))
                .map(|((_, unbracketed), _)| starts(unbracketed))
        };
        let refused = |parser: &mut Parser| {
            parser
                .read(super::TypeTerm)
                .map(|(_, unbracketed)| starts(unbracketed))
        };
        type Starts<'c> = &'c dyn Fn(&mut Parser) -> Result<Vec<usize>, ParseError>;
        let cases: [(&str, Starts, _); 8] = [
            ("a @A ... x", &permitted, Ok(vec![2])),
            ("a.b @A @B ... x", &permitted, Ok(vec![4, 7])),
            ("a @A x", &permitted, Err((2, "illegal start of type"))),
            (
                "a.b @A() .c x",
                &permitted,
                Err((4, "illegal start of type")),
            ),
            ("a<b> @A x", &permitted, Ok(vec![5])),
            ("a[] @A x", &permitted, Ok(vec![4])),
            ("a @A ... x", &refused, Err((2, "illegal start of type"))),
            ("a @A() .b x", &refused, Err((2, "illegal start of type"))),
        ];
        for (source, take, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let read = take(&mut parser);

            assert_eq!(
                read,
                expected.map_err(|(offset, message): (usize, &str)| {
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
    fn when_parse_with_a_file_that_ends_behind_annotations_of_a_type_then_returns_javac_s_error() {
        let cases: [(&str, usize, &str); 41] = [
            (
                "class A { Object o = (@X i",
                22,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { int @X",
                25,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { x = @A b",
                25,
                "reached end of file while parsing",
            ),
            (
                "class A { Object o = (void",
                22,
                "reached end of file while parsing",
            ),
            ("class A { int @B", 14, "reached end of file while parsing"),
            (
                "class A { List<B> @A",
                18,
                "reached end of file while parsing",
            ),
            (
                "record R(String @A",
                16,
                "reached end of file while parsing",
            ),
            (
                "class A { void f(final int @A",
                27,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { x = @A",
                27,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { x = @A b ;",
                25,
                "illegal start of expression",
            ),
            (
                "class A { void f() { x = <T>@A f()",
                28,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { x = <T>@A f() ;",
                28,
                "illegal start of expression",
            ),
            (
                "class A { void f() { x = a @B(1)",
                27,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { x = a @B ;",
                27,
                "illegal start of expression",
            ),
            (
                "class A { void f() { a.@A B @C",
                28,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { x = a @B [1",
                27,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { x = a @B [1]",
                27,
                "illegal start of expression",
            ),
            (
                "class A { void f() { x = a.<T>b @B",
                32,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { x = a.<T>b @B ;",
                32,
                "illegal start of expression",
            ),
            (
                "class A { void f() { x = a.<T>b @B [1",
                32,
                "reached end of file while parsing",
            ),
            ("class A { void f() { x = a.<T>b @B(1 ;", 36, "')' expected"),
            ("class A { B @A", 12, "reached end of file while parsing"),
            ("class A { B @A ;", 12, "illegal start of type"),
            (
                "class A { void f(B @A",
                19,
                "reached end of file while parsing",
            ),
            ("class A { void f(B @A ;", 19, "illegal start of type"),
            (
                "class A { List<B @A",
                17,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { B @A",
                23,
                "reached end of file while parsing",
            ),
            (
                "class A { Object o = void ;",
                21,
                "illegal start of expression",
            ),
            (
                "class A { void f() { x = f() @A",
                29,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { x = f() @A ;",
                29,
                "illegal start of expression",
            ),
            ("class A { List<B> @A ;", 18, "illegal start of type"),
            (
                "class A { void f() { x = a instanceof List<B> @A",
                46,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { x = a[] @A",
                29,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { x = A<B>.C[] @A",
                34,
                "reached end of file while parsing",
            ),
            (
                "class A { int x @A",
                16,
                "reached end of file while parsing",
            ),
            (
                "class A { Object o = (a, b @A @B",
                27,
                "reached end of file while parsing",
            ),
            (
                "class A { Object o = (a, b @A ;",
                27,
                "illegal start of expression",
            ),
            (
                "class A { Object o = (int a, b @B",
                31,
                "reached end of file while parsing",
            ),
            (
                "class A { Object o = new int[] @A",
                31,
                "reached end of file while parsing",
            ),
            (
                "class A { Object o = (int @A",
                26,
                "reached end of file while parsing",
            ),
            ("class A { <T> @B A(", 14, "illegal start of type"),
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
    fn when_pushed_selection_with_each_type_then_returns_it_with_the_annotations_pushed_back() {
        let cases = [
            ("void x", ("void", 0, None, vec![], None)),
            ("@A void @B x", ("void", 0, Some(0), vec![], None)),
            ("int[] x", ("type", 0, None, vec![], None)),
            (
                "@A int @B [] @C @D ... x",
                ("type", 0, Some(10), vec![13, 16], None),
            ),
            ("a.b @A ... x", ("type", 0, None, vec![4], None)),
            ("a.b[] @A x", ("type", 0, None, vec![6], None)),
            ("int @A() .b x", ("selects", 1, None, vec![], Some(4))),
            ("int @A() .b @B x", ("selects", 1, None, vec![12], Some(4))),
            ("a<b>[].c x", ("type", 0, None, vec![], None)),
            ("int.b.c x", ("selects", 2, None, vec![], None)),
            ("@A int.b @B x", ("selects", 1, Some(0), vec![9], None)),
            ("int[].b[] @A x", ("selects", 1, None, vec![10], None)),
            (
                "int @A(new int[] @B {1}) [].b x",
                ("selects", 1, Some(25), vec![], Some(17)),
            ),
            (
                "int @A(new int[] @B {1}) [] @C() .b x",
                ("selects", 1, Some(25), vec![], Some(28)),
            ),
            ("a<int @A> x", ("type", 0, None, vec![], Some(6))),
            ("a<b<c> @A> x", ("type", 0, None, vec![], Some(7))),
            ("a<b[] @A> x", ("type", 0, None, vec![], Some(6))),
            ("a<? extends int @A> x", ("type", 0, None, vec![], Some(16))),
            (
                "a<int @A, int[] @B @C> x",
                ("type", 0, None, vec![], Some(16)),
            ),
            (
                "a<int @A>.b<int @B> @C x",
                ("type", 0, None, vec![20], Some(16)),
            ),
            ("a<int @A() .b> x", ("type", 0, None, vec![], Some(6))),
            ("a<int.b @A> x", ("type", 0, None, vec![], Some(8))),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let ((selection, unbracketed), kept) = parser
                .read(Pushing(super::PushedSelection(super::Mode::Type)))
                .expect("the type reads");

            let pushed = unbracketed
                .into_iter()
                .flat_map(|unbracketed| std::iter::once(*unbracketed.first).chain(unbracketed.rest))
                .map(|annotation| annotation.at.token.start)
                .collect::<Vec<_>>();
            let (kind, selected) = match &selection {
                super::Selection::Plain(super::TypeOrVoid::Void { .. }) => ("void", 0),
                super::Selection::Plain(super::TypeOrVoid::Type(_)) => ("type", 0),
                super::Selection::Selects(_, rest) => ("selects", rest.selected.len()),
            };
            let annotated = super::Annotated::annotated(&super::ArgumentType::from(selection))
                .and_then(|at| scanned.lexeme(at))
                .map(|lexeme| lexeme.token.start);
            let kept = kept
                .and_then(|at| scanned.lexeme(at))
                .map(|lexeme| lexeme.token.start);
            let read = (kind, selected, annotated, pushed, kept);
            assert_eq!(read, expected, "{source}");
        }
    }

    #[test]
    fn when_pushed_selection_with_annotations_not_to_be_pushed_back_then_returns_javac_s_error() {
        let cases = [
            ("@A int @B ... x", 7),
            ("a.b @A @B ... x", 4),
            ("a.b[] @A ... x", 6),
            ("a<b> @A ... x", 5),
            ("int.b @A ... x", 6),
        ];
        for (source, offset) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let result = parser
                .read(super::PushedSelection(super::Mode::Type))
                .map(|_| "read");

            assert_eq!(
                result,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: "illegal start of type".to_owned(),
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_type_wrong_after_its_dot_then_returns_javac_s_error() {
        let cases = [
            ("class A { B. }", (12, "<identifier> expected")),
            ("class A { B.\n  int x; }", (12, "<identifier> expected")),
            (
                "class A { B.\n  void f() {} }",
                (12, "<identifier> expected"),
            ),
            ("class A { B.\n  @X int x; }", (17, "<identifier> expected")),
            (
                "class A { private B.\n  int x; }",
                (20, "<identifier> expected"),
            ),
            ("class A { B<C>.\n  int x; }", (15, "<identifier> expected")),
            (
                "class A { void f() { final B.\n    int x; } }",
                (29, "<identifier> expected"),
            ),
            (
                "class A { void f() { @X B.\n    return; } }",
                (26, "<identifier> expected"),
            ),
            ("class A { a.@Y int x; }", (14, "<identifier> expected")),
            ("class A extends B. { }", (18, "<identifier> expected")),
            ("class A implements B. { }", (21, "<identifier> expected")),
            ("class A { void f(B.) { } }", (19, "<identifier> expected")),
            (
                "class A { void f(B.\n  int x) { } }",
                (19, "<identifier> expected"),
            ),
            (
                "class A { void f() { @X a.class; } }",
                (26, "<identifier> expected"),
            ),
            (
                "class A { void f() { @X a.<T>b; } }",
                (26, "illegal start of type"),
            ),
            (
                "class A { void f() { @X B<C>.<D>b; } }",
                (29, "illegal start of type"),
            ),
            (
                "class A { void f() { @X int[].this; } }",
                (30, crate::parser::RECEIVER_THIS),
            ),
            (
                "class A { void f() { @X int[].class; } }",
                (30, "<identifier> expected"),
            ),
            (
                "class A { void f() { @X int.x; } }",
                (29, "<identifier> expected"),
            ),
            (
                "class A { void f() { try (final B.class x = y) { } } }",
                (34, "<identifier> expected"),
            ),
            (
                "class A { void f() { for (final B.class x : y) { } } }",
                (34, "<identifier> expected"),
            ),
            (
                "class A { void f() { @X B<C> @X() .b; } }",
                (36, "<identifier> expected"),
            ),
            (
                "class A { void f() { try (B<C> @X() .g()) { } } }",
                (38, "')' expected"),
            ),
            (
                "class A { B<C>. @X D.<E>f x; }",
                (21, "illegal start of type"),
            ),
            (
                "class A { B<C> @X() .<D>e x; }",
                (21, "illegal start of type"),
            ),
            ("class A { B<C>[]. x; }", (16, "<identifier> expected")),
            ("class A { B @X() .c x; }", (12, "illegal start of type")),
            (
                "class A { B<C>[] @X() .d x; }",
                (17, "illegal start of type"),
            ),
            ("class A { int[] x.y; }", (17, "';' expected")),
            ("class A { boolean.<T>b x; }", (18, "illegal start of type")),
            ("class A { int. x; }", (16, "<identifier> expected")),
            ("class A { int.b @X x; }", (16, "illegal start of type")),
            ("class A { int. }", (14, "<identifier> expected")),
            (
                "class A { <T extends B.> void f() { } }",
                (23, "<identifier> expected"),
            ),
            (
                "class A { int[].class f() { } }",
                (16, "<identifier> expected"),
            ),
            ("class A extends int[]. { }", (22, "<identifier> expected")),
            (
                "class A { void f() throws B. { } }",
                (28, "<identifier> expected"),
            ),
            (
                "class A { void f() throws B<C> { } }",
                (27, "'{' or ';' expected"),
            ),
            (
                "class A { void f() throws B<C>.d { } }",
                (27, "'{' or ';' expected"),
            ),
            (
                "class A { void f() throws B.<C>d { } }",
                (28, "<identifier> expected"),
            ),
            (
                "class A { void f() throws @X B.@Y { } }",
                (33, "<identifier> expected"),
            ),
            (
                "class A { void f() throws B.this { } }",
                (28, crate::parser::RECEIVER_THIS),
            ),
            ("class A { B<void.> x; }", (16, "> or ',' expected")),
            ("class A { B<void.this> x; }", (16, "> or ',' expected")),
            ("class A { B<a<b>[].> x; }", (18, "> or ',' expected")),
            (
                "class A { B<? extends a<b>[].class> x; }",
                (28, "> or ',' expected"),
            ),
            ("class A { B<void[]> x; }", (16, "> or ',' expected")),
            (
                "class A { void f() { x.<void.>g(); } }",
                (28, "> or ',' expected"),
            ),
            (
                "class A { void f() { try { } catch (B. | C x) { } } }",
                (38, "<identifier> expected"),
            ),
            (
                "class A { void f() { try { } catch (int.this x) { } } }",
                (40, crate::parser::RECEIVER_THIS),
            ),
            (
                "class A { void f() { final int.b 1; } }",
                (32, "<identifier> expected"),
            ),
            (
                "class A { void f() { B<C> @X() .d; } }",
                (26, "not a statement"),
            ),
            (
                "class A { void f() { B<C> @X() .@Y d; } }",
                (32, "not a statement"),
            ),
            (
                "class A { boolean f = x instanceof B<C> @X() .1; }",
                (40, "illegal start of type"),
            ),
            (
                "class A { B f = new <B<C> @X() .d>E[1]; }",
                (26, "cannot create array with type arguments"),
            ),
            (
                "class A { B f = new <B<C> @X() .@Y d>E[1]; }",
                (32, "cannot create array with type arguments"),
            ),
            (
                "class A { B f = new <B<C> @X() .d<F>>E[1]; }",
                (33, "cannot create array with type arguments"),
            ),
            (
                "class A { B f = new <B<C>.d>E[1]; }",
                (25, "cannot create array with type arguments"),
            ),
        ];
        for (source, (offset, message)) in cases {
            let error = crate::parser::parse(source).err();

            assert_eq!(
                error,
                Some(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned(),
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_annotations_javac_loses_before_a_dot_then_returns_the_tree_with_them() {
        let cases = [
            (
                "class A { B<C> @X() .b x; }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ClassType (TypeArguments (ClassType)) (Annotation (QualifiedName) (AnnotationArguments))) (VariableDeclarator)))))",
            ),
            (
                "class A { B<C> @X() .@Y b[] x; }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ArrayType (ClassType (TypeArguments (ClassType)) (Annotation (QualifiedName) (AnnotationArguments)) (Annotation (QualifiedName))) (Dimension)) (VariableDeclarator)))))",
            ),
            (
                "class A { void f() { B<C> @X() .b x; } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (LocalVariableDecl (Modifiers) (ClassType (TypeArguments (ClassType)) (Annotation (QualifiedName) (AnnotationArguments))) (VariableDeclarator)))))))",
            ),
            (
                "class A { void f() { try (B<C> @X() .g) { } } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (ClassType (TypeArguments (ClassType)) (Annotation (QualifiedName) (AnnotationArguments))))) (Block)))))))",
            ),
        ];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).expect("the source parses");

            let tree = crate::parser::syntax::Node::from(&unit).to_string();

            assert_eq!(tree, expected, "{source}");
        }
    }

    #[test]
    fn when_type_term_with_annotations_after_a_type_then_returns_those_of_a_dot_with_its_name() {
        type Read<'c> = (Vec<Vec<usize>>, usize, Vec<usize>, &'c str);
        let cases: [(&str, Read); 9] = [
            ("a.b<c>.d x", (vec![vec![], vec![]], 0, vec![], "x")),
            ("a<b> @A() .c x", (vec![vec![5]], 0, vec![], "x")),
            (
                "a<b> @A() @B() .c.d<e> @C() .f[] x",
                (vec![vec![5, 10], vec![], vec![23]], 1, vec![], "x"),
            ),
            ("a.b<c> @A() .d x", (vec![vec![], vec![7]], 0, vec![], "x")),
            ("a<b> @A() .c @B x", (vec![vec![5]], 0, vec![13], "x")),
            ("a<b> @A [] x", (vec![], 1, vec![], "x")),
            ("a<b> @A x", (vec![], 0, vec![5], "x")),
            ("a<b>[] @A() .c x", (vec![], 1, vec![7], ".")),
            ("int @A() .b x", (vec![], 0, vec![4], ".")),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let (ty, unbracketed) = parser.read(super::TypeTerm).expect("the type reads");

            let next = parser
                .read(super::super::grammar::Any)
                .expect("a token follows");
            let starts = |annotations: Vec<super::Annotation>| {
                annotations
                    .iter()
                    .map(|annotation| annotation.at.token.start)
                    .collect::<Vec<_>>()
            };
            let lost = match ty.base.kind {
                super::BaseKind::Primitive(_) => Vec::new(),
                super::BaseKind::Class(class) => class
                    .members
                    .into_iter()
                    .map(|member| starts(member.lost))
                    .collect(),
            };
            let pushed = unbracketed
                .into_iter()
                .flat_map(|unbracketed| std::iter::once(*unbracketed.first).chain(unbracketed.rest))
                .collect();
            let read = (
                lost,
                ty.dimensions.len(),
                starts(pushed),
                &source[next.token.start..next.token.end],
            );
            assert_eq!(read, expected, "{source}");
        }
    }

    #[test]
    fn when_unrestricted_type_with_each_type_then_returns_it_with_what_it_selects_or_javac_s_error()
    {
        let cases = [
            ("int x", Ok((0, false, "x"))),
            ("int.b x", Ok((1, false, "x"))),
            ("a[].b.c<d>[] x", Ok((2, true, "x"))),
            ("var[].b x", Ok((1, false, "x"))),
            ("a<b>[].c x", Ok((0, false, "."))),
            ("var[] x", Err((3, "'var' is not allowed here"))),
            ("int.+ x", Err((4, "<identifier> expected"))),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let read = parser.read(super::UNRESTRICTED_TYPE).map(|read| {
                let next = parser
                    .read(super::super::grammar::Any)
                    .expect("a token follows");
                let rest = &read.as_ref().rest;
                (
                    rest.selected.len(),
                    rest.bracketed.is_some(),
                    &source[next.token.start..next.token.end],
                )
            });

            assert_eq!(
                read,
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
    fn when_unselected_with_a_dot_after_a_type_then_returns_the_type_before_it_or_javac_s_error() {
        type Read = fn(&mut Parser) -> Result<(), ParseError>;
        let named: Read = |parser| {
            parser
                .read(super::Unselected(super::IDENT_OR_UNDERSCORE))
                .map(|_| ())
        };
        let unnamed: Read = |parser| parser.read(super::Unselected(super::Here)).map(|_| ());
        let local: Read = |parser| parser.read(super::INFERRED_TYPE_OR_VOID).map(|_| ());
        let cases = [
            ("a.b x", named, Ok("x")),
            ("a.b 1", named, Ok("1")),
            ("int.b x", named, Ok(".")),
            ("int.b _", named, Ok(".")),
            ("int.b 1", named, Err((5, "<identifier> expected"))),
            ("int.b _", local, Ok(".")),
            ("int.b 1", local, Err((5, "<identifier> expected"))),
            ("a[].b @A x", named, Err((6, "illegal start of type"))),
            ("a[].b 1", unnamed, Ok(".")),
            ("a[]. 1", unnamed, Err((4, "<identifier> expected"))),
            ("a<b>[].c 1", named, Ok(".")),
            ("a.b<c>[].class", named, Ok(".")),
        ];
        for (source, take, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let read = take(&mut parser).map(|_| {
                let next = parser
                    .read(super::super::grammar::Any)
                    .expect("a token follows");
                &source[next.token.start..next.token.end]
            });

            assert_eq!(
                read,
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
    fn when_type_with_a_switch_expression_then_returns_javac_s_error_in_it_or_refuses_it_at_its_start()
     {
        let cases = [
            ("switch (a) { } x", (0, "illegal start of type")),
            (
                "switch (a) { case 1 -> 2; default -> 3; } x",
                (0, "illegal start of type"),
            ),
            ("@A switch (a) { } x", (3, "illegal start of type")),
            ("switch a x", (6, "'(' expected")),
            ("switch (a) x", (10, "'{' expected")),
            ("switch (a) { x; }", (13, "case, default, or '}' expected")),
            (
                "switch (final switch (b) { } c) { } x",
                (8, "illegal start of expression"),
            ),
        ];
        for (source, (offset, message)) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let read = parser.read(super::TYPE).map(|_| ());

            assert_eq!(
                read,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned(),
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_an_error_in_a_switch_expression_read_as_a_type_then_returns_javac_s_error() {
        let cases = [
            (
                "class A { void f() { final switch (a) x; } }",
                (37, "'{' expected"),
            ),
            (
                "class A { void f() { final switch (a) { x; } }",
                (40, "case, default, or '}' expected"),
            ),
            (
                "class A { void f() { final switch (final switch (b) { } c) { } x; } }",
                (35, "illegal start of expression"),
            ),
            (
                "class A { void f() { final switch a x; } }",
                (33, "'(' expected"),
            ),
            (
                "class A { void f() { @A switch () { } x; } }",
                (32, "illegal start of expression"),
            ),
            ("class A { void f(switch (a) x) { } }", (27, "'{' expected")),
            (
                "class A { B<switch (a) { case }> x; }",
                (30, "illegal start of expression"),
            ),
            (
                "class A { void f() { x = a instanceof switch (a) { case 1 -> } b; } }",
                (61, "illegal start of expression"),
            ),
            (
                "class A extends switch (a) { default -> { yield; } } { }",
                (47, "illegal start of expression"),
            ),
        ];
        for (source, (offset, message)) in cases {
            let error = crate::parser::parse(source).err();

            assert_eq!(
                error,
                Some(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned(),
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_applied_with_type_arguments_at_each_name_then_returns_the_first_or_none() {
        let cases = [
            ("a", None),
            ("a.b", None),
            ("a<b>.c", Some(1)),
            ("a.b.c<d>", Some(5)),
            ("a.b<c>.d<e>", Some(3)),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let class = Parser::from(&scanned)
                .read(super::CLASS_TYPE)
                .expect("the type reads");

            let applied = class.applied().map(|arguments| arguments.open.token.start);

            assert_eq!(applied, expected, "{source}");
        }
    }

    type Take<'c> = &'c dyn Fn(&mut Parser) -> Result<Element, crate::parser::ParseError>;

    type Case<'c> = (
        &'c str,
        Take<'c>,
        Result<(&'c str, &'c str), (usize, &'c str)>,
    );

    #[test]
    fn when_take_with_each_type_construct_then_returns_its_tree_or_javac_s_error() {
        let ty: Take = &|p| {
            p.read(super::TYPE).map(|output| {
                Element::Node(p.weave(super::super::projection::project(
                    super::super::projection::Construct::Type(output),
                )))
            })
        };
        let type_or_void: Take = &|p| {
            p.read(super::TYPE_OR_VOID).map(|output| {
                Element::Node(p.weave(super::super::projection::project(
                    super::super::projection::Construct::TypeOrVoid(output),
                )))
            })
        };
        let unrestricted: Take = &|p| {
            p.read(super::UNRESTRICTED_TYPE).map(|output| {
                Element::Node(p.weave(super::super::projection::project(
                    super::super::projection::Construct::TypeOrVoid(output.as_ref().ty.clone()),
                )))
            })
        };
        let parsed: Take = &|p| {
            p.read(super::PARSED_TYPE).map(|output| {
                Element::Node(p.weave(super::super::projection::project(
                    super::super::projection::Construct::TypeOrVoid(output),
                )))
            })
        };
        let thrown: Take = &|p| {
            p.read(super::THROWN_TYPE).map(|output| {
                Element::Node(p.weave(super::super::projection::project(
                    super::super::projection::Construct::Type(output),
                )))
            })
        };
        let base: Take = &|p| {
            p.read(super::Map(super::TYPE_BASE, |base| super::Type {
                base,
                dimensions: Vec::new(),
            }))
            .map(|output| {
                Element::Node(p.weave(super::super::projection::project(
                    super::super::projection::Construct::Type(output),
                )))
            })
        };
        let class: Take = &|p| {
            p.read(super::Map(super::CLASS_TYPE, |class| super::Type {
                base: super::Base {
                    annotations: Vec::new(),
                    kind: super::BaseKind::Class(class),
                },
                dimensions: Vec::new(),
            }))
            .map(|output| {
                Element::Node(p.weave(super::super::projection::project(
                    super::super::projection::Construct::Type(output),
                )))
            })
        };
        let cases: [Case; 33] = [
            ("int", ty, Ok(("(PrimitiveType)", "int"))),
            (
                "@A int",
                ty,
                Ok(("(PrimitiveType (Annotation (QualifiedName)))", "@A int")),
            ),
            ("a.b", ty, Ok(("(ClassType)", "a.b"))),
            (
                "a. @A b",
                ty,
                Ok(("(ClassType (Annotation (QualifiedName)))", "a. @A b")),
            ),
            (
                "a<b>.c<d>",
                ty,
                Ok((
                    "(ClassType (TypeArguments (ClassType)) (TypeArguments (ClassType)))",
                    "a<b>.c<d>",
                )),
            ),
            ("a.this", ty, Err((2, crate::parser::RECEIVER_THIS))),
            (
                "int[] @A []",
                ty,
                Ok((
                    "(ArrayType (PrimitiveType) (Dimension) (Dimension (Annotation (QualifiedName))))",
                    "int[] @A []",
                )),
            ),
            ("1", ty, Err((0, "illegal start of type"))),
            ("_", ty, Err((0, "underscore not allowed here"))),
            ("enum", ty, Err((0, crate::parser::ENUM_KEYWORD))),
            ("assert", ty, Err((0, crate::parser::ASSERT_KEYWORD))),
            ("int @A x", ty, Err((4, "illegal start of type"))),
            (
                "@A e",
                thrown,
                Ok(("(ClassType (Annotation (QualifiedName)))", "@A e")),
            ),
            (
                "@A e. @B f.g",
                thrown,
                Ok((
                    "(ClassType (Annotation (QualifiedName)) (Annotation (QualifiedName)))",
                    "@A e. @B f.g",
                )),
            ),
            ("e<f>.g", thrown, Ok(("(ClassType)", "e"))),
            (
                "@A int[]",
                base,
                Ok(("(PrimitiveType (Annotation (QualifiedName)))", "@A int")),
            ),
            (
                "a<b>.c",
                class,
                Ok(("(ClassType (TypeArguments (ClassType)))", "a<b>.c")),
            ),
            ("void", type_or_void, Ok(("(VoidType)", "void"))),
            (
                "@A void",
                type_or_void,
                Ok(("(VoidType (Annotation (QualifiedName)))", "@A void")),
            ),
            ("int", type_or_void, Ok(("(PrimitiveType)", "int"))),
            (
                "var",
                unrestricted,
                Err((0, "reached end of file while parsing")),
            ),
            ("var a", unrestricted, Err((0, "'var' is not allowed here"))),
            (
                "yield[] a",
                unrestricted,
                Err((5, "'yield' is not allowed here")),
            ),
            (
                "var @A []",
                unrestricted,
                Ok((
                    "(ArrayType (ClassType) (Dimension (Annotation (QualifiedName))))",
                    "var @A []",
                )),
            ),
            ("a.var", unrestricted, Ok(("(ClassType)", "a.var"))),
            ("@A var a", parsed, Err((3, "'var' is not allowed here"))),
            ("yield a", parsed, Err((0, "'yield' is not allowed here"))),
            (
                "@A record[] a",
                parsed,
                Err((9, "'record' is not allowed here")),
            ),
            ("sealed a", parsed, Err((0, "'sealed' is not allowed here"))),
            (
                "permits a",
                parsed,
                Err((0, "'permits' is not allowed here")),
            ),
            (
                "@A a.var",
                parsed,
                Ok(("(ClassType (Annotation (QualifiedName)))", "@A a.var")),
            ),
            (
                "@A var @B []",
                parsed,
                Ok((
                    "(ArrayType (ClassType (Annotation (QualifiedName))) (Dimension (Annotation (QualifiedName))))",
                    "@A var @B []",
                )),
            ),
            (
                "@A void",
                parsed,
                Ok(("(VoidType (Annotation (QualifiedName)))", "@A void")),
            ),
        ];
        for (source, take, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let result = take(&mut parser).map(|element| {
                let text: String = element
                    .tokens()
                    .iter()
                    .map(|token| &source[token.start..token.end])
                    .collect();
                let tree = match element {
                    Element::Node(node) => node.to_string(),
                    Element::Token(_) => String::new(),
                };
                (tree, text)
            });

            assert_eq!(
                result,
                expected
                    .map(|(tree, text)| (tree.to_owned(), text.to_owned()))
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
    fn when_restriction_with_each_named_type_then_returns_javac_s_restriction() {
        let cases = [
            ("var", "var unarrayed"),
            ("var[]", "var arrayed"),
            ("var @A []", "unrestricted"),
            ("record", "restricted"),
            ("permits[]", "restricted"),
            ("a.var", "unrestricted"),
            ("var<a>", "unrestricted"),
            ("@A var", "var unarrayed"),
            ("int", "unrestricted"),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);
            let ty = parser.read(super::TYPE).expect("the type reads");

            let restriction = match ty.restriction() {
                super::Restriction::Unrestricted => "unrestricted",
                super::Restriction::Var(super::Arrayed::No, _) => "var unarrayed",
                super::Restriction::Var(super::Arrayed::Yes, _) => "var arrayed",
                super::Restriction::Restricted(_) => "restricted",
            };

            assert_eq!(restriction, expected, "{source}");
        }
    }

    #[test]
    fn when_take_if_with_type_arguments_then_returns_them_none_or_javac_s_error() {
        let cases = [
            (
                "<a, ? extends b>",
                Ok(Some("(TypeArguments (ClassType) (Wildcard (ClassType)))")),
            ),
            ("a", Ok(None)),
            ("<a;", Err((2, "> or ',' expected"))),
            (
                "<a<b>>",
                Ok(Some(
                    "(TypeArguments (ClassType (TypeArguments (ClassType))))",
                )),
            ),
            (
                "<@A ? super b, @B int>",
                Ok(Some(
                    "(TypeArguments (Wildcard (Annotation (QualifiedName)) (ClassType)) (PrimitiveType (Annotation (QualifiedName))))",
                )),
            ),
            ("<void>", Ok(Some("(TypeArguments (VoidType))"))),
            ("<? x>", Err((1, ">, extends, or super expected"))),
            ("<? x", Err((1, "reached end of file while parsing"))),
            ("<? _>", Err((3, "underscore not allowed here"))),
            ("<? assert>", Err((3, crate::parser::ASSERT_KEYWORD))),
            ("<? enum>", Err((3, crate::parser::ENUM_KEYWORD))),
            ("<a.>", Err((3, "<identifier> expected"))),
            ("<a. @A>", Err((6, "<identifier> expected"))),
            ("<a.class>", Err((3, "<identifier> expected"))),
            ("<? extends a.>", Err((13, "<identifier> expected"))),
            ("<a[>", Err((3, "']' expected"))),
            ("<a[1]>", Err((3, "']' expected"))),
            ("<?[>", Err((2, "> or ',' expected"))),
            ("<int.x>", Ok(Some("(TypeArguments (ClassType))"))),
            (
                "<int[].x.@A y<b>[]>",
                Ok(Some(
                    "(TypeArguments (ArrayType (ClassType (ClassType (ArrayType (PrimitiveType) (Dimension))) (Annotation (QualifiedName)) (TypeArguments (ClassType))) (Dimension)))",
                )),
            ),
            (
                "<int[].x @A() .y>",
                Ok(Some(
                    "(TypeArguments (ClassType (ClassType (ArrayType (PrimitiveType) (Dimension))) (Annotation (QualifiedName) (AnnotationArguments))))",
                )),
            ),
            ("<int[].x @A .y>", Err((9, "illegal start of type"))),
            (
                "<? extends int.x>",
                Ok(Some("(TypeArguments (Wildcard (ClassType)))")),
            ),
            ("<int.class>", Err((5, "<identifier> expected"))),
            ("<int.<b>x>", Err((5, "illegal start of type"))),
            ("<int.x<b>[].y>", Err((11, "> or ',' expected"))),
            ("<a<b>[].x>", Err((7, "> or ',' expected"))),
            ("<void.x>", Err((5, "> or ',' expected"))),
            ("<var>", Err((1, "'var' is not allowed here"))),
            ("<@A yield[]>", Err((9, "'yield' is not allowed here"))),
            (
                "<? extends record>",
                Err((11, "'record' is not allowed here")),
            ),
            (
                "<? super @A sealed>",
                Err((12, "'sealed' is not allowed here")),
            ),
            ("<a, permits>", Err((4, "'permits' is not allowed here"))),
            (
                "<var[].x>",
                Ok(Some(
                    "(TypeArguments (ClassType (ArrayType (ClassType) (Dimension))))",
                )),
            ),
            (
                "<@A a.var, ? extends a.yield>",
                Ok(Some(
                    "(TypeArguments (ClassType (Annotation (QualifiedName))) (Wildcard (ClassType)))",
                )),
            ),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let taken = parser.read(super::Opt(super::TYPE_ARGUMENTS)).map(|read| {
                read.map(|arguments| {
                    Element::Node(
                        parser.weave(super::super::projection::Projected::tree(arguments)),
                    )
                })
            });

            let shown = taken.map(|element| {
                element.map(|element| match element {
                    Element::Node(node) => node.to_string(),
                    Element::Token(_) => String::new(),
                })
            });
            assert_eq!(
                shown,
                expected.map(|tree| tree.map(str::to_owned)).map_err(
                    |(offset, message): (usize, &str)| {
                        ParseError::Diagnostic(Diagnostic {
                            offset,
                            message: message.to_owned(),
                        })
                    }
                ),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_file_that_ends_behind_a_restricted_type_name_then_returns_javac_s_error() {
        let cases: [(&str, usize, &str); 29] = [
            ("class A { var", 10, "reached end of file while parsing"),
            ("class A { var x", 10, "'var' is not allowed here"),
            ("class A { var[]", 13, "reached end of file while parsing"),
            (
                "class A { yield @A []",
                21,
                "reached end of file while parsing",
            ),
            ("class A { record", 10, "reached end of file while parsing"),
            ("class A { sealed", 10, "reached end of file while parsing"),
            (
                "class A { List<sealed",
                15,
                "reached end of file while parsing",
            ),
            (
                "class A { List<sealed>>",
                15,
                "'sealed' is not allowed here",
            ),
            (
                "class A { List<? extends record",
                25,
                "reached end of file while parsing",
            ),
            (
                "class A extends yield",
                16,
                "reached end of file while parsing",
            ),
            (
                "enum E implements permits",
                18,
                "reached end of file while parsing",
            ),
            ("record R(var", 9, "reached end of file while parsing"),
            ("class A { void f(var x", 17, "'var' is not allowed here"),
            (
                "class A { void f() throws sealed",
                32,
                "reached end of file while parsing",
            ),
            (
                "class A<T extends permits",
                18,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { x = o instanceof sealed",
                38,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { x = o instanceof var[]",
                41,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { x = o instanceof R(sealed",
                40,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { x = o instanceof R(var",
                43,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { switch (o) { case final yield",
                45,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { x = (sealed & B",
                36,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { x = (final sealed",
                32,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { x = (sealed a",
                26,
                "'sealed' is not allowed here",
            ),
            (
                "class A { void f() { x = a.<sealed",
                28,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { final yield",
                27,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { final sealed x",
                27,
                "'sealed' is not allowed here",
            ),
            (
                "class A { void f() { try { } catch (var",
                36,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { try { } catch (A | yield",
                40,
                "reached end of file while parsing",
            ),
            ("class A { var #", 14, "illegal character: '#'"),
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
