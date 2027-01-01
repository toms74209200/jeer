use super::declarations::{
    DimensionsOrQualifier, Member, MemberGrammar, ParameterTypeGrammar, QualifiedParameter,
    VarargsAnnotations, VariableDeclaratorId, VariableName,
};
use super::spelling::Spelling;
use std::borrow::Cow;
use std::marker::PhantomData;

use super::deprecation::Deprecation;
use super::grammar::{
    AT, Accept, Ahead, Alt, Any, COMMA, Fail, Failure, Grammar, IDENTIFIER, Input, Is, LEFT_BRACE,
    Lexeme, Many, Map, Message, Miss, Name, OneOf, Opt, Peek, RECORD_COMPONENT_MODIFIERS,
    RIGHT_BRACE, Ran, Reason, Refuse, Rule, Seq, ThisIdent, Word,
};
use super::instanceof::TypeRest;
use super::modifiers::{Annotation, Flag, Flagged, Modifiers, ModifiersGrammar};
use super::operators::Expression;
use super::projection::{Construct, Piece, Selecting, Tree, project};
use super::selectors::{Call, CallGrammar};
use super::syntax::NodeKind;
use super::types::{
    ANNOTATIONS, ArgumentType, DIMENSIONS, NameKind, PARSED_TYPE, SimpleName, TYPE_OR_VOID,
    TypeOrVoid,
};
use super::units::{QUALIFIED_NAME, QualifiedName};
use super::{ParseError, Parser, TypeContext};
use crate::lexer::token::{Keyword, Punct, TokenKind};

#[derive(Clone)]
pub(crate) struct TypeDeclaration {
    pub(crate) modifiers: Modifiers,
    pub(crate) keyword: Lexeme,
    pub(crate) name: Lexeme,
    pub(crate) form: Form,
}

#[derive(Clone)]
pub(crate) enum Form {
    Class {
        parameters: Option<TypeParameters>,
        extends: Option<Superclass>,
        implements: Option<Clause<TypeOrVoid>>,
        permits: Option<Clause<QualifiedName>>,
        body: ClassBody,
    },
    Interface {
        at: Option<Lexeme>,
        parameters: Option<TypeParameters>,
        extends: Option<Clause<TypeOrVoid>>,
        permits: Option<Clause<QualifiedName>>,
        body: ClassBody,
    },
    Enum {
        implements: Option<Clause<TypeOrVoid>>,
        body: EnumBody,
    },
    Record {
        parameters: Option<TypeParameters>,
        header: RecordHeader,
        implements: Option<Clause<TypeOrVoid>>,
        body: ClassBody,
    },
}

#[derive(Clone)]
pub(crate) struct Superclass {
    pub(crate) keyword: Lexeme,
    pub(crate) ty: TypeOrVoid,
}

#[derive(Clone)]
pub(crate) struct Clause<T> {
    pub(crate) keyword: Lexeme,
    pub(crate) first: T,
    pub(crate) rest: Vec<(Lexeme, T)>,
}

#[derive(Clone)]
pub(crate) struct TypeParameters {
    pub(crate) open: Lexeme,
    pub(crate) first: TypeParameter,
    pub(crate) rest: Vec<(Lexeme, TypeParameter)>,
    pub(crate) close: Lexeme,
}

#[derive(Clone)]
pub(crate) struct TypeParameter {
    pub(crate) annotations: Vec<Annotation>,
    pub(crate) name: Lexeme,
    pub(crate) bound: Option<Bound>,
}

#[derive(Clone)]
pub(crate) struct Bound {
    pub(crate) extends: Lexeme,
    pub(crate) first: TypeOrVoid,
    pub(crate) rest: Vec<(Lexeme, TypeOrVoid)>,
}

#[derive(Clone)]
pub(crate) struct ClassBody {
    pub(crate) open: Lexeme,
    pub(crate) members: Vec<Member>,
    pub(crate) close: Lexeme,
}

#[derive(Clone)]
pub(crate) struct EnumBody {
    pub(crate) open: Lexeme,
    pub(crate) items: Vec<EnumItem>,
    pub(crate) close: Lexeme,
}

#[derive(Clone)]
pub(crate) enum EnumItem {
    Constant(EnumConstant),
    Separator(Lexeme),
    Member(Member),
}

#[derive(Clone)]
pub(crate) struct EnumConstant {
    pub(crate) annotations: Vec<Annotation>,
    pub(crate) name: Lexeme,
    pub(crate) arguments: Option<Call>,
    pub(crate) body: Option<ClassBody>,
}

#[derive(Clone)]
pub(crate) struct RecordHeader {
    pub(crate) open: Lexeme,
    pub(crate) components: Option<(Component, Vec<(Lexeme, Component)>)>,
    pub(crate) close: Lexeme,
}

#[derive(Clone)]
pub(crate) struct Component {
    pub(crate) modifiers: Modifiers,
    pub(crate) ty: TypeOrVoid,
    pub(crate) rest: Box<TypeRest>,
    pub(crate) annotations: VarargsAnnotations,
    pub(crate) ellipsis: Option<Lexeme>,
    pub(crate) name: Lexeme,
    pub(crate) dimensions: DimensionsOrQualifier,
}

impl<'a> From<&'a Component> for VariableDeclaratorId<'a> {
    fn from(component: &'a Component) -> Self {
        VariableDeclaratorId {
            name: &component.name,
            dimensions: match &component.dimensions {
                DimensionsOrQualifier::Dimensions(dimensions) => dimensions,
                DimensionsOrQualifier::Qualifier(_) => &[],
            },
        }
    }
}

const EXTENDS: OneOf = OneOf(&[TokenKind::Keyword(Keyword::Extends)]);

const IMPLEMENTS: OneOf = OneOf(&[TokenKind::Keyword(Keyword::Implements)]);

const AMP: OneOf = OneOf(&[TokenKind::Punct(Punct::Amp)]);

const LESS: OneOf = OneOf(&[TokenKind::Punct(Punct::Lt)]);

#[derive(Clone, Copy)]
enum Sealing {
    Sealed,
    Unsealed,
}

#[derive(Clone, Copy)]
enum Placement {
    Enumerator,
    Member,
    Unknown,
}

#[derive(Clone, Copy)]
enum Section {
    Constants,
    Members,
}

#[derive(Clone, Copy)]
pub(super) struct TypeDeclarationGrammar;

impl Grammar for TypeDeclarationGrammar {
    type Output = TypeDeclaration;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, TypeDeclaration> {
        let (modifiers, after) = ModifiersGrammar.run(input)?;
        let sealing = match modifiers.flags.contains(&Flag::Sealed) {
            true => Sealing::Sealed,
            false => Sealing::Unsealed,
        };
        let view = Parser {
            scan: after.scan,
            pos: after.pos,
            raw: 0,
            severed: after.severed,
        };
        match view.kind(0) {
            TokenKind::Keyword(Keyword::Class) => {
                let (keyword, after) = Any.run(after)?;
                let (name, after) = TypeName.run(after)?;
                let (parameters, after) = TypeParametersGrammar.run(after)?;
                let (extends, after) = Opt(Map(Seq(EXTENDS, PARSED_TYPE), |(keyword, ty)| {
                    Superclass { keyword, ty }
                }))
                .run(after)?;
                let (implements, after) = TypeList(IMPLEMENTS).run(after)?;
                let (permits, after) = permits(sealing, after)?;
                let (body, rest) = ClassBodyGrammar(TypeContext::Class(Some(name))).run(after)?;
                Ok((
                    TypeDeclaration {
                        modifiers,
                        keyword,
                        name,
                        form: Form::Class {
                            parameters,
                            extends,
                            implements,
                            permits,
                            body,
                        },
                    },
                    rest,
                ))
            }
            TokenKind::Keyword(Keyword::Interface) | TokenKind::Punct(Punct::At) => {
                let (at, after) = Opt(AT).run(after)?;
                let (keyword, after) = Any.run(after)?;
                let (name, after) = TypeName.run(after)?;
                let (parameters, after) = TypeParametersGrammar.run(after)?;
                let (extends, after) = TypeList(EXTENDS).run(after)?;
                let (permits, after) = permits(sealing, after)?;
                let (body, rest) = ClassBodyGrammar(TypeContext::Interface).run(after)?;
                Ok((
                    TypeDeclaration {
                        modifiers,
                        keyword,
                        name,
                        form: Form::Interface {
                            at,
                            parameters,
                            extends,
                            permits,
                            body,
                        },
                    },
                    rest,
                ))
            }
            TokenKind::Keyword(Keyword::Enum) => {
                let (keyword, after) = Any.run(after)?;
                let (name, after) = TypeName.run(after)?;
                let after = without_type_parameters(after)?;
                let (implements, after) = TypeList(IMPLEMENTS).run(after)?;
                let (body, rest) = EnumBodyGrammar(name).run(after)?;
                Ok((
                    TypeDeclaration {
                        modifiers,
                        keyword,
                        name,
                        form: Form::Enum { implements, body },
                    },
                    rest,
                ))
            }
            TokenKind::Identifier
                if matches!(view.token(0), Some(word) if Spelling(word, view.scan.scanned) == "record")
                    && view.kind(1) == TokenKind::Identifier =>
            {
                let (keyword, after) = Any.run(after)?;
                let (name, after) = TypeName.run(after)?;
                let (parameters, after) = TypeParametersGrammar.run(after)?;
                let (header, after) = RecordHeaderGrammar.run(after)?;
                let (implements, after) = TypeList(IMPLEMENTS).run(after)?;
                let (body, rest) = ClassBodyGrammar(TypeContext::Record(name)).run(after)?;
                Ok((
                    TypeDeclaration {
                        modifiers,
                        keyword,
                        name,
                        form: Form::Record {
                            parameters,
                            header,
                            implements,
                            body,
                        },
                    },
                    rest,
                ))
            }
            TokenKind::Identifier | TokenKind::Keyword(Keyword::Underscore | Keyword::Assert) => {
                let (name, read) = Name.run(after)?;
                Fail(
                    Message::DefinitionExpected,
                    Rule::Earlier(name.at),
                    PhantomData,
                )
                .run(read)
            }
            _ => Fail(Message::DefinitionExpected, Rule::Current, PhantomData).run(after),
        }
    }
}

fn permits(sealing: Sealing, input: Input<'_>) -> Ran<'_, Option<Clause<QualifiedName>>> {
    let view = Parser {
        scan: input.scan,
        pos: input.pos,
        raw: 0,
        severed: input.severed,
    };
    let scanned = view.scan.scanned;
    match (view.token(0), sealing) {
        (Some(word), Sealing::Unsealed) if Spelling(word, scanned) == "permits" => {
            Fail(Message::InvalidPermits, Rule::Current, PhantomData).run(input)
        }
        (Some(word), Sealing::Sealed) if Spelling(word, scanned) == "permits" => {
            let (keyword, after) = Any.run(input)?;
            let ((first, rest), after) =
                Seq(QUALIFIED_NAME, Many(Seq(COMMA, QUALIFIED_NAME))).run(after)?;
            Ok((
                Some(Clause {
                    keyword,
                    first,
                    rest,
                }),
                after,
            ))
        }
        (_, _) => Ok((None, input)),
    }
}

fn without_type_parameters(input: Input<'_>) -> Result<Input<'_>, Failure> {
    match input
        .current()
        .map_or(TokenKind::Eof, |lexeme| lexeme.token.kind)
    {
        TokenKind::Punct(Punct::Lt) => match input
            .scan
            .scanned
            .lexeme(input.pos + 1)
            .map(|l| l.token.kind)
        {
            Some(TokenKind::Punct(Punct::Gt)) => {
                Fail(Message::GenericEnum, Rule::Earlier(input.pos), PhantomData)
                    .run(Input {
                        pos: input.pos + 2,
                        ..input
                    })
                    .map(|((), rest)| rest)
            }
            _ => {
                let (parameters, after) = TypeParametersGrammar.run(input)?;
                let first = parameters.map_or(input.pos, |parameters| {
                    parameters
                        .first
                        .annotations
                        .first()
                        .map_or(parameters.first.name.at, |annotation| annotation.at.at)
                });
                Fail(Message::GenericEnum, Rule::Earlier(first), PhantomData)
                    .run(after)
                    .map(|((), rest)| rest)
            }
        },
        _ => Ok(input),
    }
}

#[derive(Clone, Copy)]
struct TypeName;

impl Grammar for TypeName {
    type Output = Lexeme;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Lexeme> {
        let (name, rest) = SimpleName.run(input)?;
        match name.kind {
            NameKind::Var => Fail(
                Message::RestrictedTypeName("var"),
                Rule::Earlier(input.pos),
                PhantomData,
            )
            .run(rest),
            NameKind::Restricted(word) => Fail(
                Message::RestrictedTypeName(word),
                Rule::Earlier(input.pos),
                PhantomData,
            )
            .run(rest),
            NameKind::Plain => Ok((name.lexeme, rest)),
        }
    }
}

#[derive(Clone, Copy)]
struct TypeList(OneOf);

impl Grammar for TypeList {
    type Output = Option<Clause<TypeOrVoid>>;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Option<Clause<TypeOrVoid>>> {
        match Opt(self.0).run(input)? {
            (Some(keyword), after) => {
                let ((first, rest), after) =
                    Seq(PARSED_TYPE, Many(Seq(COMMA, PARSED_TYPE))).run(after)?;
                Ok((
                    Some(Clause {
                        keyword,
                        first,
                        rest,
                    }),
                    after,
                ))
            }
            (None, _) => Ok((None, input)),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct TypeParametersGrammar;

impl Grammar for TypeParametersGrammar {
    type Output = Option<TypeParameters>;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Option<TypeParameters>> {
        match Opt(LESS).run(input)? {
            (Some(open), after) => {
                let (((first, rest), close), after) = Seq(
                    Seq(TypeParameterGrammar, Many(Seq(COMMA, TypeParameterGrammar))),
                    Is(Accept::Greater),
                )
                .run(after)?;
                Ok((
                    Some(TypeParameters {
                        open,
                        first,
                        rest,
                        close,
                    }),
                    after,
                ))
            }
            (None, _) => Ok((None, input)),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct RecoveredTypeParameters;

impl Grammar for RecoveredTypeParameters {
    type Output = ();
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (), Miss> {
        let (_, after) = Seq(
            LESS,
            Seq(
                Seq(
                    RecoveredTypeParameter,
                    Many(Seq(COMMA, RecoveredTypeParameter)),
                ),
                Opt(Is(Accept::Greater)),
            ),
        )
        .run(input)?;
        Ok(((), after))
    }
}

#[derive(Clone, Copy)]
struct RecoveredTypeParameter;

impl Grammar for RecoveredTypeParameter {
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        let (_, after) = Seq(
            ANNOTATIONS,
            Seq(
                Opt(SimpleName),
                Opt(Seq(
                    EXTENDS,
                    Seq(Opt(TYPE_OR_VOID), Many(Seq(AMP, Opt(TYPE_OR_VOID)))),
                )),
            ),
        )
        .run(input)?;
        Ok(((), after))
    }
}

#[derive(Clone, Copy)]
struct TypeParameterGrammar;

impl Grammar for TypeParameterGrammar {
    type Output = TypeParameter;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, TypeParameter> {
        let ((annotations, (name, bound)), after) = Seq(
            ANNOTATIONS,
            Seq(
                TypeName,
                Opt(Map(
                    Seq(EXTENDS, Seq(PARSED_TYPE, Many(Seq(AMP, PARSED_TYPE)))),
                    |(extends, (first, rest))| Bound {
                        extends,
                        first,
                        rest,
                    },
                )),
            ),
        )
        .run(input)?;
        Ok((
            TypeParameter {
                annotations,
                name,
                bound,
            },
            after,
        ))
    }
}

#[derive(Clone, Copy)]
pub(super) struct ClassBodyGrammar(pub(super) TypeContext);

impl Grammar for ClassBodyGrammar {
    type Output = ClassBody;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ClassBody> {
        let (open, after) = LEFT_BRACE.run(input)?;
        let (members, after) = members(self.0, Vec::new(), after)?;
        let (close, rest) = RIGHT_BRACE.run(after)?;
        Ok((
            ClassBody {
                open,
                members,
                close,
            },
            rest,
        ))
    }
}

fn members(context: TypeContext, mut read: Vec<Member>, input: Input<'_>) -> Ran<'_, Vec<Member>> {
    match input
        .current()
        .map_or(TokenKind::Eof, |lexeme| lexeme.token.kind)
    {
        TokenKind::Punct(Punct::RBrace) | TokenKind::Eof => Ok((read, input)),
        _ => {
            let (member, rest) = MemberGrammar(context).run(input)?;
            read.push(member);
            members(context, read, rest)
        }
    }
}

#[derive(Clone, Copy)]
struct EnumBodyGrammar(Lexeme);

impl Grammar for EnumBodyGrammar {
    type Output = EnumBody;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, EnumBody> {
        let (open, after) = LEFT_BRACE.run(input)?;
        let (items, section, after) = match after
            .current()
            .map_or(TokenKind::Eof, |lexeme| lexeme.token.kind)
        {
            TokenKind::Punct(Punct::Comma) => {
                let (comma, after) = Any.run(after)?;
                match after
                    .current()
                    .map_or(TokenKind::Eof, |lexeme| lexeme.token.kind)
                {
                    TokenKind::Punct(Punct::Semicolon) => {
                        let (semicolon, after) = Any.run(after)?;
                        (
                            vec![EnumItem::Separator(comma), EnumItem::Separator(semicolon)],
                            Section::Members,
                            after,
                        )
                    }
                    TokenKind::Punct(Punct::RBrace) => {
                        (vec![EnumItem::Separator(comma)], Section::Constants, after)
                    }
                    _ => {
                        return Fail(
                            Message::ExpectedBraceOrSemicolon,
                            Rule::PreviousEnd,
                            PhantomData,
                        )
                        .run(after);
                    }
                }
            }
            _ => (Vec::new(), Section::Constants, after),
        };
        let held = Cow::from(Spelling(self.0.token, input.scan.scanned));
        let (items, after) = enumerated(self.0, &held, section, items, after)?;
        let (close, rest) = RIGHT_BRACE.run(after)?;
        Ok((EnumBody { open, items, close }, rest))
    }
}

fn enumerated<'a>(
    name: Lexeme,
    held: &str,
    section: Section,
    mut read: Vec<EnumItem>,
    input: Input<'a>,
) -> Ran<'a, Vec<EnumItem>> {
    let (section, after) = match (
        input
            .current()
            .map_or(TokenKind::Eof, |lexeme| lexeme.token.kind),
        section,
    ) {
        (TokenKind::Punct(Punct::RBrace) | TokenKind::Eof, _) => return Ok((read, input)),
        (TokenKind::Punct(Punct::Semicolon), _) => {
            let (semicolon, after) = Any.run(input)?;
            read.push(EnumItem::Separator(semicolon));
            match after
                .current()
                .map_or(TokenKind::Eof, |lexeme| lexeme.token.kind)
            {
                TokenKind::Punct(Punct::RBrace) | TokenKind::Eof => return Ok((read, after)),
                _ => (Section::Members, after),
            }
        }
        (_, section) => (section, input),
    };
    match (placement(held, after), section) {
        (Placement::Enumerator, Section::Members) => {
            Fail(Message::EnumConstantNotExpected, Rule::Current, PhantomData).run(after)
        }
        (Placement::Enumerator, Section::Constants) | (Placement::Unknown, Section::Constants) => {
            let (constant, after) = EnumConstantGrammar.run(after)?;
            read.push(EnumItem::Constant(constant));
            match after
                .current()
                .map_or(TokenKind::Eof, |lexeme| lexeme.token.kind)
            {
                TokenKind::Punct(Punct::RBrace | Punct::Semicolon) | TokenKind::Eof => {
                    enumerated(name, held, section, read, after)
                }
                TokenKind::Punct(Punct::Comma) => {
                    let (comma, after) = Any.run(after)?;
                    read.push(EnumItem::Separator(comma));
                    enumerated(name, held, section, read, after)
                }
                _ => Fail(
                    Message::ExpectedCommaBraceOrSemicolon,
                    Rule::PreviousEnd,
                    PhantomData,
                )
                .run(after),
            }
        }
        (Placement::Member, Section::Constants) => {
            Fail(Message::EnumConstantExpected, Rule::Current, PhantomData).run(after)
        }
        (Placement::Member | Placement::Unknown, Section::Members) => {
            let (member, after) = MemberGrammar(TypeContext::Class(Some(name))).run(after)?;
            read.push(EnumItem::Member(member));
            enumerated(name, held, section, read, after)
        }
    }
}

fn placement(held: &str, input: Input<'_>) -> Placement {
    let view = Parser {
        scan: input.scan,
        pos: input.pos,
        raw: 0,
        severed: input.severed,
    };
    let record = Peek(Ahead(Word("record"), IDENTIFIER)).run(input);
    match (view.kind(0), record) {
        (TokenKind::Identifier, Ok(_)) => Placement::Member,
        (TokenKind::Identifier | TokenKind::Keyword(Keyword::Underscore), _)
            if matches!(view.token(0), Some(word) if Spelling(word, view.scan.scanned) != held)
                && matches!(
                    view.kind(1),
                    TokenKind::Punct(
                        Punct::LParen | Punct::LBrace | Punct::Comma | Punct::Semicolon
                    )
                ) =>
        {
            Placement::Enumerator
        }
        (
            TokenKind::Identifier
            | TokenKind::Punct(Punct::At | Punct::Lt)
            | TokenKind::Keyword(Keyword::Underscore),
            _,
        ) => Placement::Unknown,
        (_, _) => Placement::Member,
    }
}

#[derive(Clone, Copy)]
struct EnumConstantGrammar;

impl Grammar for EnumConstantGrammar {
    type Output = EnumConstant;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, EnumConstant> {
        let (annotations, after) = ANNOTATIONS.run(input)?;
        let (name, after) = match (
            after
                .current()
                .map_or(TokenKind::Eof, |lexeme| lexeme.token.kind),
            annotations.is_empty(),
        ) {
            (TokenKind::Punct(Punct::Lt), _) => {
                return Fail(Message::from(after.scan.mode), Rule::Current, PhantomData).run(after);
            }
            (TokenKind::Identifier, _) => Any.run(after)?,
            (TokenKind::Keyword(Keyword::Underscore), _) => {
                return Fail(Message::UnderscoreName, Rule::Current, PhantomData).run(after);
            }
            (_, _) => {
                return Fail(
                    Message::Expected(Accept::Identifier),
                    Rule::PreviousEnd,
                    PhantomData,
                )
                .run(after);
            }
        };
        let (arguments, after) = Opt(CallGrammar(Expression)).run(after)?;
        let (body, rest) = match after.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Punct(Punct::LBrace)) => {
                let (body, rest) = ClassBodyGrammar(TypeContext::Class(None)).run(after)?;
                (Some(body), rest)
            }
            _ => (None, after),
        };
        Ok((
            EnumConstant {
                annotations,
                name,
                arguments,
                body,
            },
            rest,
        ))
    }
}

#[derive(Clone, Copy)]
struct RecordHeaderGrammar;

impl Grammar for RecordHeaderGrammar {
    type Output = RecordHeader;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, RecordHeader> {
        let (open, after) = Is(Accept::LeftParen).run(input)?;
        let (components, after) = match after
            .current()
            .map_or(TokenKind::Eof, |lexeme| lexeme.token.kind)
        {
            TokenKind::Punct(Punct::RParen) => (None, after),
            _ => {
                let ((), after) = ThisIdent::Refused.run(after)?;
                let (first, after) = ComponentGrammar.run(after)?;
                let ((), after) = match &first.dimensions {
                    DimensionsOrQualifier::Qualifier(_) => {
                        QualifiedParameter(PhantomData).run(after)?
                    }
                    DimensionsOrQualifier::Dimensions(_) => ((), after),
                };
                let (rest, after) = components(first.ellipsis, Vec::new(), after)?;
                (Some((first, rest)), after)
            }
        };
        let (close, rest) = Alt(
            Is(Accept::RightParen),
            Fail(
                Message::ExpectedCommaParenOrBracket,
                Rule::PreviousEnd,
                PhantomData,
            ),
        )
        .run(after)?;
        Ok((
            RecordHeader {
                open,
                components,
                close,
            },
            rest,
        ))
    }
}

fn components(
    ellipsis: Option<Lexeme>,
    mut read: Vec<(Lexeme, Component)>,
    input: Input<'_>,
) -> Ran<'_, Vec<(Lexeme, Component)>> {
    match (
        input
            .current()
            .map_or(TokenKind::Eof, |lexeme| lexeme.token.kind),
        ellipsis,
    ) {
        (TokenKind::Punct(Punct::Comma), Some(ellipsis)) => Fail(
            Message::VarargsNotLast,
            Rule::Earlier(ellipsis.at + 1),
            PhantomData,
        )
        .run(input),
        (TokenKind::Punct(Punct::Comma), None) => {
            let ((comma, component), rest) = Seq(COMMA, ComponentGrammar).run(input)?;
            let ellipsis = component.ellipsis;
            read.push((comma, component));
            components(ellipsis, read, rest)
        }
        (_, _) => Ok((read, input)),
    }
}

#[derive(Clone, Copy)]
struct ComponentGrammar;

impl Grammar for ComponentGrammar {
    type Output = Component;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Component> {
        let deprecation = Deprecation::from(&input);
        let (modifiers, after) = ModifiersGrammar.run(input)?;
        let next = after.current().map(|lexeme| lexeme.token.kind);
        let after = match modifiers.flagged(deprecation, next) {
            Flagged::No => after,
            Flagged::Placed => {
                return Fail(
                    Message::RecordComponentModifiers,
                    Rule::Earlier(input.pos),
                    PhantomData,
                )
                .run(after);
            }
            Flagged::Unplaced => {
                return Err(Failure {
                    reason: Reason::Diagnosed(ParseError::Unplaced(
                        RECORD_COMPONENT_MODIFIERS.to_owned(),
                    )),
                    committed: true,
                });
            }
        };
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
        let type_rest = Box::new(type_rest);
        let legacy_array = match ellipsis {
            Some(_) => Message::VarargsLegacyArray,
            None => Message::ComponentLegacyArray,
        };
        let ((qualifier, name), after) = VariableName.run(after)?;
        let (dimensions, rest) = match qualifier {
            Some(names) => (DimensionsOrQualifier::Qualifier(names), after),
            None => {
                let (_, after) = Opt(Refuse::<()>(
                    TokenKind::Punct(Punct::LBracket),
                    legacy_array,
                    Rule::Current,
                    PhantomData,
                ))
                .run(after)?;
                let (dimensions, rest) = DIMENSIONS.run(after)?;
                (DimensionsOrQualifier::Dimensions(dimensions), rest)
            }
        };
        Ok((
            Component {
                modifiers,
                ty,
                rest: type_rest,
                annotations,
                ellipsis,
                name,
                dimensions,
            },
            rest,
        ))
    }
}

impl From<TypeDeclaration> for Tree {
    fn from(declaration: TypeDeclaration) -> Self {
        let modifiers = Piece::Tree(Tree::from(declaration.modifiers));
        let keyword = Piece::Token(declaration.keyword);
        let name = Piece::Token(declaration.name);
        let (kind, children): (NodeKind, Vec<Piece>) = match declaration.form {
            Form::Class {
                parameters,
                extends,
                implements,
                permits,
                body,
            } => (
                NodeKind::ClassDecl,
                [modifiers, keyword, name]
                    .into_iter()
                    .chain(parameters.map(Piece::from))
                    .chain(extends.map(|superclass| {
                        Piece::Tree(Tree {
                            kind: NodeKind::ExtendsClause,
                            children: vec![
                                Piece::Token(superclass.keyword),
                                Piece::Tree(project(Construct::TypeOrVoid(superclass.ty))),
                            ],
                        })
                    }))
                    .chain(implements.map(|clause| clause.piece(NodeKind::ImplementsClause)))
                    .chain(permits.map(Piece::from))
                    .chain([Piece::from(body)])
                    .collect(),
            ),
            Form::Interface {
                at,
                parameters,
                extends,
                permits,
                body,
            } => (
                match at {
                    Some(_) => NodeKind::AnnotationTypeDecl,
                    None => NodeKind::InterfaceDecl,
                },
                std::iter::once(modifiers)
                    .chain(at.map(Piece::Token))
                    .chain([keyword, name])
                    .chain(parameters.map(Piece::from))
                    .chain(extends.map(|clause| clause.piece(NodeKind::ExtendsClause)))
                    .chain(permits.map(Piece::from))
                    .chain([Piece::from(body)])
                    .collect(),
            ),
            Form::Enum { implements, body } => (
                NodeKind::EnumDecl,
                [modifiers, keyword, name]
                    .into_iter()
                    .chain(implements.map(|clause| clause.piece(NodeKind::ImplementsClause)))
                    .chain([Piece::from(body)])
                    .collect(),
            ),
            Form::Record {
                parameters,
                header,
                implements,
                body,
            } => (
                NodeKind::RecordDecl,
                [modifiers, keyword, name]
                    .into_iter()
                    .chain(parameters.map(Piece::from))
                    .chain([Piece::from(header)])
                    .chain(implements.map(|clause| clause.piece(NodeKind::ImplementsClause)))
                    .chain([Piece::from(body)])
                    .collect(),
            ),
        };
        Tree { kind, children }
    }
}

impl Clause<TypeOrVoid> {
    fn piece(self, kind: NodeKind) -> Piece {
        let ty = |ty: TypeOrVoid| Piece::Tree(project(Construct::TypeOrVoid(ty)));
        Piece::Tree(Tree {
            kind,
            children: [Piece::Token(self.keyword), ty(self.first)]
                .into_iter()
                .chain(
                    self.rest
                        .into_iter()
                        .flat_map(|(comma, item)| [Piece::Token(comma), ty(item)]),
                )
                .collect(),
        })
    }
}

impl From<Clause<QualifiedName>> for Piece {
    fn from(clause: Clause<QualifiedName>) -> Self {
        let name = |name: QualifiedName| {
            Piece::Tree(Tree {
                kind: NodeKind::ClassType,
                children: std::iter::once(name.first)
                    .chain(name.rest.into_iter().flat_map(|(dot, part)| [dot, part]))
                    .map(Piece::Token)
                    .collect(),
            })
        };
        Piece::Tree(Tree {
            kind: NodeKind::PermitsClause,
            children: [Piece::Token(clause.keyword), name(clause.first)]
                .into_iter()
                .chain(
                    clause
                        .rest
                        .into_iter()
                        .flat_map(|(comma, item)| [Piece::Token(comma), name(item)]),
                )
                .collect(),
        })
    }
}

impl From<TypeParameters> for Piece {
    fn from(parameters: TypeParameters) -> Self {
        Piece::Tree(Tree::from(parameters))
    }
}

impl From<TypeParameters> for Tree {
    fn from(parameters: TypeParameters) -> Self {
        Tree {
            kind: NodeKind::TypeParameters,
            children: [Piece::Token(parameters.open), Piece::from(parameters.first)]
                .into_iter()
                .chain(
                    parameters
                        .rest
                        .into_iter()
                        .flat_map(|(comma, parameter)| [Piece::Token(comma), parameter.into()]),
                )
                .chain([Piece::Token(parameters.close)])
                .collect(),
        }
    }
}

impl From<TypeParameter> for Piece {
    fn from(parameter: TypeParameter) -> Self {
        let ty = |ty: TypeOrVoid| Piece::Tree(project(Construct::TypeOrVoid(ty)));
        let bound = parameter.bound.map(|bound| {
            Piece::Tree(Tree {
                kind: NodeKind::TypeBound,
                children: [Piece::Token(bound.extends), ty(bound.first)]
                    .into_iter()
                    .chain(
                        bound
                            .rest
                            .into_iter()
                            .flat_map(|(amp, item)| [Piece::Token(amp), ty(item)]),
                    )
                    .collect(),
            })
        });
        Piece::Tree(Tree {
            kind: NodeKind::TypeParameter,
            children: [
                Piece::Tree(Tree {
                    kind: NodeKind::Modifiers,
                    children: parameter.annotations.into_iter().map(Piece::from).collect(),
                }),
                Piece::Token(parameter.name),
            ]
            .into_iter()
            .chain(bound)
            .collect(),
        })
    }
}

impl From<ClassBody> for Piece {
    fn from(body: ClassBody) -> Self {
        Piece::Tree(Tree::from(body))
    }
}

impl From<ClassBody> for Tree {
    #[inline(always)]
    fn from(body: ClassBody) -> Self {
        Tree {
            kind: NodeKind::ClassBody,
            children: std::iter::once(Piece::Token(body.open))
                .chain(
                    body.members
                        .into_iter()
                        .map(|member| Piece::Tree(Tree::from(member))),
                )
                .chain([Piece::Token(body.close)])
                .collect(),
        }
    }
}

impl From<EnumBody> for Piece {
    fn from(body: EnumBody) -> Self {
        Piece::Tree(Tree {
            kind: NodeKind::EnumBody,
            children: std::iter::once(Piece::Token(body.open))
                .chain(body.items.into_iter().map(|item| {
                    match item {
                        EnumItem::Constant(constant) => Piece::Tree(Tree {
                            kind: NodeKind::EnumConstant,
                            children: [
                                Piece::Tree(Tree {
                                    kind: NodeKind::Modifiers,
                                    children: constant
                                        .annotations
                                        .into_iter()
                                        .map(Piece::from)
                                        .collect(),
                                }),
                                Piece::Token(constant.name),
                            ]
                            .into_iter()
                            .chain(constant.arguments.map(Piece::from))
                            .chain(constant.body.map(Piece::from))
                            .collect(),
                        }),
                        EnumItem::Separator(separator) => Piece::Token(separator),
                        EnumItem::Member(member) => Piece::Tree(Tree::from(member)),
                    }
                }))
                .chain([Piece::Token(body.close)])
                .collect(),
        })
    }
}

impl From<RecordHeader> for Piece {
    fn from(header: RecordHeader) -> Self {
        let component = |component: Component| {
            Piece::Tree(Tree {
                kind: NodeKind::RecordComponent,
                children: [
                    Piece::Tree(Tree::from(component.modifiers)),
                    Piece::Tree(
                        component
                            .rest
                            .on(project(Construct::TypeOrVoid(component.ty))),
                    ),
                ]
                .into_iter()
                .chain(
                    match component.annotations {
                        VarargsAnnotations::Written(annotations) => annotations,
                        VarargsAnnotations::PushedBack(_) => Vec::new(),
                    }
                    .into_iter()
                    .map(Piece::from),
                )
                .chain(component.ellipsis.map(Piece::Token))
                .chain(component.dimensions.around(Some(component.name)))
                .collect(),
            })
        };
        Piece::Tree(Tree {
            kind: NodeKind::RecordHeader,
            children: std::iter::once(Piece::Token(header.open))
                .chain(header.components.into_iter().flat_map(|(first, rest)| {
                    std::iter::once(component(first)).chain(
                        rest.into_iter()
                            .flat_map(|(comma, item)| [Piece::Token(comma), component(item)]),
                    )
                }))
                .chain([Piece::Token(header.close)])
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{ComponentGrammar, RecordHeaderGrammar};
    use crate::parser::declarations::{VarargsAnnotations, VariableDeclaratorId};
    use crate::parser::grammar::{Grammar, Input};
    use crate::parser::literals::Overflow;
    use crate::parser::projection::Piece;
    use crate::parser::{Diagnostic, ParseError};
    use crate::parser::{Parser, Scanned};

    type Case<'c> = (&'c str, Result<&'c str, (usize, &'c str)>);

    type PlacedCase<'c> = (&'c str, Result<&'c str, (Option<usize>, &'c str)>);

    #[test]
    fn when_parse_with_a_type_declaration_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 91] = [
            (
                "class A {}",
                Ok("(CompilationUnit (ClassDecl (Modifiers) (ClassBody)))"),
            ),
            (
                "final class A<T> extends B implements C, D {}",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (ExtendsClause (ClassType)) (ImplementsClause (ClassType) (ClassType)) (ClassBody)))",
                ),
            ),
            (
                "sealed interface I<T extends A & B> extends J, K permits L, m.N {}",
                Ok(
                    "(CompilationUnit (InterfaceDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers) (TypeBound (ClassType) (ClassType)))) (ExtendsClause (ClassType) (ClassType)) (PermitsClause (ClassType) (ClassType)) (ClassBody)))",
                ),
            ),
            (
                "@interface A { int x(); }",
                Ok(
                    "(CompilationUnit (AnnotationTypeDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (PrimitiveType) (FormalParameters)))))",
                ),
            ),
            (
                "enum E implements I { A, B(1), C { void f() {} }; int x; }",
                Ok(
                    "(CompilationUnit (EnumDecl (Modifiers) (ImplementsClause (ClassType)) (EnumBody (EnumConstant (Modifiers)) (EnumConstant (Modifiers) (Arguments (Literal))) (EnumConstant (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block)))) (FieldDecl (Modifiers) (PrimitiveType) (VariableDeclarator)))))",
                ),
            ),
            (
                "enum E { , ; int x; }",
                Ok(
                    "(CompilationUnit (EnumDecl (Modifiers) (EnumBody (FieldDecl (Modifiers) (PrimitiveType) (VariableDeclarator)))))",
                ),
            ),
            (
                "enum E { ; }",
                Ok("(CompilationUnit (EnumDecl (Modifiers) (EnumBody)))"),
            ),
            (
                "enum E { , }",
                Ok("(CompilationUnit (EnumDecl (Modifiers) (EnumBody)))"),
            ),
            (
                "enum E { A, }",
                Ok(
                    "(CompilationUnit (EnumDecl (Modifiers) (EnumBody (EnumConstant (Modifiers)))))",
                ),
            ),
            (
                "enum E { @A B, _ }",
                Err((15, "underscore not allowed here")),
            ),
            (
                "record R<T>(int x, @A String... ys) implements I { R {} }",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (RecordHeader (RecordComponent (Modifiers) (PrimitiveType)) (RecordComponent (Modifiers (Annotation (QualifiedName))) (ClassType))) (ImplementsClause (ClassType)) (ClassBody (CompactConstructorDecl (Modifiers) (Block)))))",
                ),
            ),
            (
                "record R() {}",
                Ok("(CompilationUnit (RecordDecl (Modifiers) (RecordHeader) (ClassBody)))"),
            ),
            (
                "class A { class B { class C {} } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ClassDecl (Modifiers) (ClassBody (ClassDecl (Modifiers) (ClassBody)))))))",
                ),
            ),
            (
                "class A { void f() { class L {} } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (LocalClassDecl (ClassDecl (Modifiers) (ClassBody))))))))",
                ),
            ),
            (
                "class A<@B T> {}",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers (Annotation (QualifiedName))))) (ClassBody)))",
                ),
            ),
            (
                "class A<T> extends B<T>.C {}",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (ExtendsClause (ClassType (TypeArguments (ClassType)))) (ClassBody)))",
                ),
            ),
            (
                "class A permits B {}",
                Err((8, "invalid permits clause (...)")),
            ),
            ("enum E<T> {}", Err((7, "enums cannot be generic"))),
            ("enum E<> {}", Err((6, "enums cannot be generic"))),
            ("enum E<@A T> {}", Err((7, "enums cannot be generic"))),
            ("class var {}", Err((6, "'var' not allowed here (...)"))),
            ("class var", Err((6, "reached end of file while parsing"))),
            (
                "class A extends var {}",
                Err((16, "'var' is not allowed here")),
            ),
            (
                "class A extends yield[] {}",
                Err((21, "'yield' is not allowed here")),
            ),
            (
                "class A implements record {}",
                Err((19, "'record' is not allowed here")),
            ),
            (
                "interface A extends sealed {}",
                Err((20, "'sealed' is not allowed here")),
            ),
            (
                "enum E implements permits {}",
                Err((18, "'permits' is not allowed here")),
            ),
            (
                "record R() implements var {}",
                Err((22, "'var' is not allowed here")),
            ),
            (
                "class A<T extends yield> {}",
                Err((18, "'yield' is not allowed here")),
            ),
            (
                "class A<T extends B & record> {}",
                Err((22, "'record' is not allowed here")),
            ),
            (
                "class A<T extends a.sealed & @B a.permits> extends a.var implements a.yield {}",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers) (TypeBound (ClassType) (ClassType (Annotation (QualifiedName)))))) (ExtendsClause (ClassType)) (ImplementsClause (ClassType)) (ClassBody)))",
                ),
            ),
            ("class _ {}", Err((6, "underscore not allowed here"))),
            ("class yield {}", Err((6, "'yield' not allowed here (...)"))),
            ("class yield", Err((6, "reached end of file while parsing"))),
            (
                "record R(final int x) {}",
                Err((9, "record components cannot have modifiers")),
            ),
            (
                "record R(@A final int x) {}",
                Err((9, "record components cannot have modifiers")),
            ),
            (
                "record R(int... xs, int y) {}",
                Err((16, "varargs parameter must be the last parameter")),
            ),
            ("record R(int x,) {}", Err((15, "illegal start of type"))),
            ("record R(int @A x) {}", Err((13, "illegal start of type"))),
            ("record R(int x {}", Err((14, "',', ')', or '[' expected"))),
            ("record R(int) {}", Err((12, "<identifier> expected"))),
            (
                "record R(int.x a) {}",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader (RecordComponent (Modifiers) (ClassType))) (ClassBody)))",
                ),
            ),
            (
                "record R(int.x[] a) {}",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader (RecordComponent (Modifiers) (ArrayType (ClassType) (Dimension)))) (ClassBody)))",
                ),
            ),
            (
                "record R(int.x.y a) {}",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader (RecordComponent (Modifiers) (ClassType (ClassType)))) (ClassBody)))",
                ),
            ),
            (
                "record R(int.x<T> a) {}",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader (RecordComponent (Modifiers) (ClassType (TypeArguments (ClassType))))) (ClassBody)))",
                ),
            ),
            (
                "record R(int[].x a) {}",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader (RecordComponent (Modifiers) (ClassType (ArrayType (PrimitiveType) (Dimension))))) (ClassBody)))",
                ),
            ),
            (
                "record R(A[].x a) {}",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader (RecordComponent (Modifiers) (ClassType (ArrayType (ClassType) (Dimension))))) (ClassBody)))",
                ),
            ),
            (
                "record R(int.x... a) {}",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader (RecordComponent (Modifiers) (ClassType))) (ClassBody)))",
                ),
            ),
            (
                "record R(int.x @B ... a) {}",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader (RecordComponent (Modifiers) (ClassType) (Annotation (QualifiedName)))) (ClassBody)))",
                ),
            ),
            (
                "record R(int.x @B [] @C ... a) {}",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader (RecordComponent (Modifiers) (ArrayType (ClassType) (Dimension (Annotation (QualifiedName)))) (Annotation (QualifiedName)))) (ClassBody)))",
                ),
            ),
            (
                "record R(@B int.x a) {}",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader (RecordComponent (Modifiers (Annotation (QualifiedName))) (ClassType))) (ClassBody)))",
                ),
            ),
            (
                "record R(int.@B x a) {}",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader (RecordComponent (Modifiers) (ClassType (Annotation (QualifiedName))))) (ClassBody)))",
                ),
            ),
            ("record R(void.x a) {}", Err((13, "<identifier> expected"))),
            ("record R(int a @B) {}", Err((15, "illegal start of type"))),
            ("record R(int a @B [1]) {}", Err((19, "']' expected"))),
            (
                "record R(int a @B [], int b) {}",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader (RecordComponent (Modifiers) (PrimitiveType) (Dimension (Annotation (QualifiedName)))) (RecordComponent (Modifiers) (PrimitiveType))) (ClassBody)))",
                ),
            ),
            (
                "record R(int a, void... b @B [] [] @B @C []) {}",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader (RecordComponent (Modifiers) (PrimitiveType)) (RecordComponent (Modifiers) (VoidType) (Dimension (Annotation (QualifiedName))) (Dimension) (Dimension (Annotation (QualifiedName)) (Annotation (QualifiedName))))) (ClassBody)))",
                ),
            ),
            (
                "record R(int... a @B [], int b) {}",
                Err((16, "varargs parameter must be the last parameter")),
            ),
            (
                "record R(int[] a[] @B []) {}",
                Err((16, "legacy array notation not allowed on record components")),
            ),
            ("enum E { , A }", Err((10, "'}' or ';' expected"))),
            ("enum E { A B }", Err((10, "',', '}', or ';' expected"))),
            (
                "enum E { void f() {} }",
                Err((9, "enum constant expected here")),
            ),
            (
                "enum E { A; B; }",
                Err((12, "enum constant not expected here")),
            ),
            ("enum E { <T> A }", Err((9, "illegal start of type"))),
            ("enum E { @A <T> B }", Err((12, "illegal start of type"))),
            ("enum E { @A }", Err((11, "<identifier> expected"))),
            (
                "enum E { record R() {} }",
                Err((9, "enum constant expected here")),
            ),
            (
                "enum E { E() {} }",
                Ok(
                    "(CompilationUnit (EnumDecl (Modifiers) (EnumBody (EnumConstant (Modifiers) (Arguments) (ClassBody)))))",
                ),
            ),
            ("record R() permits A {}", Err((10, "'{' expected"))),
            (
                "class A implements B, {}",
                Err((22, "illegal start of type")),
            ),
            ("class A extends B, C {}", Err((17, "'{' expected"))),
            ("class A<T {}", Err((9, "> expected"))),
            ("class A<T>> {}", Err((9, "> expected"))),
            (
                "class A { int x; ",
                Err((16, "reached end of file while parsing")),
            ),
            ("class {}", Err((5, "<identifier> expected"))),
            (
                "record R(int a[]) {}",
                Err((14, "legacy array notation not allowed on record components")),
            ),
            (
                "record R(void a [], int b) {}",
                Err((16, "legacy array notation not allowed on record components")),
            ),
            (
                "record R(int a, int... b[]) {}",
                Err((
                    24,
                    "legacy array notation not allowed on variable-arity parameter",
                )),
            ),
            (
                "record R(int... a[], int b) {}",
                Err((
                    17,
                    "legacy array notation not allowed on variable-arity parameter",
                )),
            ),
            (
                "record R(void @B... a) {}",
                Err((13, "<identifier> expected")),
            ),
            ("record R(void @B a) {}", Err((13, "<identifier> expected"))),
            (
                "record R(A this) {}",
                Err((
                    11,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "record R(A b.this) {}",
                Err((
                    13,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "record R(A... this) {}",
                Err((
                    14,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "record R(A b.C[]) {}",
                Err((14, "',', ')', or '[' expected")),
            ),
            ("record R(A _) {}", Err((11, "underscore not allowed here"))),
            ("record R(A b.int) {}", Err((13, "<identifier> expected"))),
            (
                "record R(int a, A this) {}",
                Err((
                    18,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "record R(A assert) {}",
                Err((
                    11,
                    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
                )),
            ),
            ("class A", Err((7, "reached end of file while parsing"))),
            (
                "new A() {};",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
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
    fn when_component_with_pushed_back_annotations_then_returns_javac_s_varargs_annotations() {
        let cases = [
            (
                "String @A(x = new int[] @B {}) ... y",
                ("written", vec!["@A"]),
            ),
            (
                "List<@A(new int[] @B {}) String> ... y",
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

            let Ok((component, _)) = ComponentGrammar.run(input) else {
                panic!("the component reads: {source}");
            };

            let (placed, read) = match &component.annotations {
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
    fn when_view_with_a_component_then_returns_its_name_with_the_dimensions_after_it() {
        let cases = [
            ("int a", ("a", vec![])),
            ("int[] b", ("b", vec![])),
            ("@A String @B [] @C ... c", ("c", vec![])),
            ("int d @A []", ("d", vec![1])),
            ("int @A [] e @A @B [] [] @C []", ("e", vec![2, 0, 1])),
            ("int @A ... f @B @C []", ("f", vec![2])),
            ("int @A [] g.h", ("h", vec![])),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let input = Input {
                scan: Parser::from(&scanned).scan,
                pos: 0,
                severed: None,
                overflow: Overflow::Failing,
            };
            let Ok((component, _)) = ComponentGrammar.run(input) else {
                panic!("the component reads: {source}");
            };

            let VariableDeclaratorId { name, dimensions } = VariableDeclaratorId::from(&component);

            let annotations: Vec<usize> = dimensions
                .iter()
                .map(|dimension| dimension.annotations.len())
                .collect();
            let read = (&source[name.token.start..name.token.end], annotations);
            assert_eq!(read, expected, "{source}");
        }
    }

    #[test]
    fn when_project_with_a_record_header_then_returns_each_name_in_its_component() {
        let cases = [
            ("(int a, int... b)", vec![vec!["a"], vec!["...", "b"]]),
            (
                "(int a, int b.c, int... d.e.f)",
                vec![
                    vec!["a"],
                    vec!["b", ".", "c"],
                    vec!["...", "d", ".", "e", ".", "f"],
                ],
            ),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let read = Parser::from(&scanned)
                .read(RecordHeaderGrammar)
                .expect("the components read");

            let Piece::Tree(tree) = Piece::from(read) else {
                panic!("the components are a tree: {source}");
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
                            Piece::Token(lexeme) => {
                                Some(&source[lexeme.token.start..lexeme.token.end])
                            }
                            Piece::Tree(_) => None,
                        })
                        .collect()
                })
                .collect();
            assert_eq!(tokens, expected, "{source}");
        }
    }

    #[test]
    fn when_parse_with_each_flag_of_a_record_component_then_returns_its_tree_or_javac_s_error_and_place()
     {
        let cases: Vec<PlacedCase> = vec![
            (
                "record R(/** @deprecated */ int a) { }",
                Err((None, "record components cannot have modifiers")),
            ),
            (
                "record R(int a, /** @deprecated */ int b) { }",
                Err((None, "record components cannot have modifiers")),
            ),
            (
                "record R(/** @deprecated */ int... a) { }",
                Err((None, "record components cannot have modifiers")),
            ),
            (
                "class A { record R(/** @deprecated */ int a) { } }",
                Err((None, "record components cannot have modifiers")),
            ),
            (
                "record R(/** @deprecated */ @A int a) { }",
                Err((Some(28), "record components cannot have modifiers")),
            ),
            (
                "record R(@A /** @deprecated */ int a) { }",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader (RecordComponent (Modifiers (Annotation (QualifiedName))) (PrimitiveType))) (ClassBody)))",
                ),
            ),
            (
                "record R(/** @deprecated */) { }",
                Ok("(CompilationUnit (RecordDecl (Modifiers) (RecordHeader) (ClassBody)))"),
            ),
            (
                "record R(/** d */ int a) { }",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader (RecordComponent (Modifiers) (PrimitiveType))) (ClassBody)))",
                ),
            ),
            (
                "record R(/** @deprecated */ enum a) { }",
                Err((None, "record components cannot have modifiers")),
            ),
            (
                "record R(/** @deprecated */ interface a) { }",
                Err((None, "record components cannot have modifiers")),
            ),
            (
                "record R(/** @deprecated */ @interface a) { }",
                Err((Some(28), "record components cannot have modifiers")),
            ),
            (
                "record R(/** @deprecated */ final int a) { }",
                Err((Some(28), "record components cannot have modifiers")),
            ),
            (
                "record R(/** @deprecated */ @A final int a) { }",
                Err((Some(28), "record components cannot have modifiers")),
            ),
            (
                "record R(@A /** @deprecated */ final int a) { }",
                Err((Some(9), "record components cannot have modifiers")),
            ),
            (
                "record R(enum a) { }",
                Err((None, "record components cannot have modifiers")),
            ),
            (
                "record R(interface a) { }",
                Err((None, "record components cannot have modifiers")),
            ),
            (
                "record R(@interface a) { }",
                Err((Some(9), "record components cannot have modifiers")),
            ),
            (
                "record R(@A enum a) { }",
                Err((Some(9), "record components cannot have modifiers")),
            ),
            (
                "record R(@A interface a) { }",
                Err((Some(9), "record components cannot have modifiers")),
            ),
            (
                "record R(@A @interface a) { }",
                Err((Some(9), "record components cannot have modifiers")),
            ),
            (
                "record R(final int a) { }",
                Err((Some(9), "record components cannot have modifiers")),
            ),
            (
                "record R(/** @deprecated */ int a[]) { }",
                Err((None, "record components cannot have modifiers")),
            ),
            (
                "record R(/** @deprecated */ 1) { }",
                Err((None, "record components cannot have modifiers")),
            ),
            (
                "record R(/** @deprecated */ @A(9999999999) int a) { }",
                Err((Some(31), "integer number too large")),
            ),
            (
                "record R(int a, /** @deprecated */ ) { }",
                Err((None, "record components cannot have modifiers")),
            ),
            (
                "record R(/** @deprecated */ ",
                Err((None, "record components cannot have modifiers")),
            ),
            (
                "record R(/** @deprecated */ int",
                Err((None, "record components cannot have modifiers")),
            ),
            (
                "record R(/** @deprecated */ int #",
                Err((None, "record components cannot have modifiers")),
            ),
            (
                "record R(/** @deprecated */ #",
                Err((Some(28), "illegal character: '#'")),
            ),
        ];
        for (source, expected) in cases {
            let result = crate::parser::parse(source)
                .map(|unit| crate::parser::syntax::Node::from(&unit).to_string());

            assert_eq!(
                result,
                expected
                    .map(str::to_owned)
                    .map_err(|(place, message)| match place {
                        Some(offset) => ParseError::Diagnostic(Diagnostic {
                            offset,
                            message: message.to_owned(),
                        }),
                        None => ParseError::Unplaced(message.to_owned()),
                    }),
                "{source}"
            );
        }
    }
}
