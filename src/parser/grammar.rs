use super::literals::Overflow;
use super::spelling::Spelling;
use super::{Asked, Diagnostic, ParseError, Scan};
use std::borrow::Cow;
use std::marker::PhantomData;

use crate::lexer::token::{Keyword, Punct, Token, TokenKind};

#[derive(Clone, Copy)]
pub(super) struct Input<'a> {
    pub(super) scan: Scan<'a>,
    pub(super) pos: usize,
    pub(super) severed: Option<usize>,
    pub(super) overflow: Overflow<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Severed {
    pub(super) piece: Lexeme,
    pub(super) rest: Token,
    pub(super) earlier: Option<usize>,
}

#[derive(Clone, Copy)]
pub(super) enum PushBack {
    Permitted,
    Refused,
}

#[derive(Clone, Copy)]
pub(super) struct Pushing<P>(pub(super) P);

impl<P: Grammar> Grammar for Pushing<P> {
    type Output = (P::Output, Option<usize>);
    type Failure = P::Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (P::Output, Option<usize>), P::Failure> {
        let (kept, (pushback, pushed)) = match input.scan.attempt {
            Attempt::Trial => (None, (input.scan.pushback, input.scan.pushed)),
            Attempt::Only | Attempt::Speculated => (input.scan.pushed, (PushBack::Refused, None)),
        };
        let (output, rest) = self.0.run(Input {
            scan: Scan {
                pushback: PushBack::Permitted,
                pushed: kept,
                ..input.scan
            },
            ..input
        })?;
        Ok((
            (output, rest.scan.pushed),
            Input {
                scan: Scan {
                    pushback,
                    pushed,
                    ..rest.scan
                },
                ..rest
            },
        ))
    }
}

#[derive(Clone, Copy)]
pub(super) enum ThisIdent {
    Allowed,
    Refused,
}

impl Grammar for ThisIdent {
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        Ok((
            (),
            Input {
                scan: Scan {
                    this: *self,
                    ..input.scan
                },
                ..input
            },
        ))
    }
}

#[derive(Clone, Copy)]
pub(super) enum Attempt {
    Only,
    Trial,
    Speculated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Lexeme {
    pub(crate) token: Token,
    pub(super) at: usize,
}

pub(super) type Ran<'a, T, F = Failure> = Result<(T, Input<'a>), F>;

pub(super) trait Grammar {
    type Output;
    type Failure: Fails;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Self::Output, Self::Failure>;
}

pub(super) trait Fails: From<Failure> {
    fn settle(self) -> Option<Failure>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Route {
    Logged,
    Reported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Message {
    Expected(Accept),
    EndOfInput,
    UnderscoreName,
    UnderscoreBrackets,
    AssertName,
    EnumName,
    ThisName,
    InvalidModuleDirective,
    ExpectedWord(&'static str),
    RepeatedModifier,
    IllegalStartOfType,
    IllegalStartOfExpression,
    NotAllowedHere(&'static str),
    ExpectedGreaterOrComma,
    ExpectedWildcardBound,
    ExpectedParenOrBracket,
    ExpectedParenOrComma,
    ArrayDimensionMissing,
    DimensionAndInitializer,
    ArrayWithDiamond,
    ArrayWithTypeArguments,
    ModifierNotAllowed(&'static str),
    VarargsNotLast,
    InvalidLambdaParameters,
    VarArrayElement(Route),
    VarCompound,
    ExpectedCommaParenOrBracket,
    VarargsLegacyArray,
    ComponentLegacyArray,
    DotClassExpected,
    NoAnnotationsOnDotClass(Route),
    RecordPatternAnnotations,
    NotAStatement,
    VariableNotAllowed,
    ClassNotAllowed,
    SealedLocalClass,
    BadForInitializer,
    ResourceNeedsVariable,
    IllegalStartOfStatement,
    ElseWithoutIf,
    FinallyWithoutTry,
    CatchWithoutTry,
    TryWithoutCatch,
    Orphaned(&'static str),
    GuardNotAllowed,
    UnexpectedCaseStatement,
    CaseDefaultOrBrace,
    InvalidYield,
    DefaultLabelNotAllowed,
    ExtraneousSemicolon,
    ExpectedModule,
    StatementNotExpected(Route),
    TypeDeclarationExpected,
    DefinitionExpected,
    CompactSourcePackage,
    InvalidPermits,
    GenericEnum,
    RestrictedTypeName(&'static str),
    ExpectedBraceOrSemicolon,
    ExpectedCommaBraceOrSemicolon,
    EnumConstantExpected,
    EnumConstantNotExpected,
    RecordComponentModifiers,
    UnnamedMember,
    VarargsReceiver,
    ArrayReceiver,
    WrongReceiver,
    InitializerInInterface,
    InstanceInitializerInRecord,
    RecordInstanceField,
    ExpectedOpenBraceOrSemicolon,
    InvalidCompactConstructor(Lexeme),
    IntegerTooLarge,
    IllegalBinaryDigit,
    IllegalOctalDigit,
    FloatTooLarge,
    FloatTooSmall,
    AnnotationMissingElementValue,
}

impl Message {
    pub(super) fn route(self) -> Route {
        match self {
            Message::StatementNotExpected(route)
            | Message::VarArrayElement(route)
            | Message::NoAnnotationsOnDotClass(route) => route,
            Message::ModifierNotAllowed(_)
            | Message::UnderscoreName
            | Message::UnderscoreBrackets
            | Message::AssertName
            | Message::EnumName
            | Message::ThisName
            | Message::ExpectedWord(_)
            | Message::InvalidPermits
            | Message::GenericEnum
            | Message::VarargsReceiver
            | Message::ArrayReceiver
            | Message::WrongReceiver
            | Message::InvalidCompactConstructor(_)
            | Message::IntegerTooLarge
            | Message::IllegalBinaryDigit
            | Message::IllegalOctalDigit
            | Message::FloatTooLarge
            | Message::FloatTooSmall
            | Message::UnnamedMember
            | Message::InitializerInInterface
            | Message::InstanceInitializerInRecord
            | Message::RecordComponentModifiers
            | Message::CompactSourcePackage
            | Message::RepeatedModifier
            | Message::VarargsNotLast
            | Message::InvalidLambdaParameters
            | Message::VarargsLegacyArray
            | Message::ComponentLegacyArray
            | Message::RecordPatternAnnotations
            | Message::NotAStatement
            | Message::VariableNotAllowed
            | Message::ClassNotAllowed
            | Message::SealedLocalClass
            | Message::BadForInitializer
            | Message::TryWithoutCatch
            | Message::UnexpectedCaseStatement
            | Message::InvalidYield
            | Message::ResourceNeedsVariable => Route::Logged,
            Message::Expected(_)
            | Message::EndOfInput
            | Message::InvalidModuleDirective
            | Message::ExtraneousSemicolon
            | Message::ExpectedModule
            | Message::TypeDeclarationExpected
            | Message::DefinitionExpected
            | Message::RestrictedTypeName(_)
            | Message::ExpectedBraceOrSemicolon
            | Message::ExpectedCommaBraceOrSemicolon
            | Message::EnumConstantExpected
            | Message::EnumConstantNotExpected
            | Message::AnnotationMissingElementValue
            | Message::RecordInstanceField
            | Message::ExpectedOpenBraceOrSemicolon
            | Message::IllegalStartOfType
            | Message::IllegalStartOfExpression
            | Message::NotAllowedHere(_)
            | Message::ExpectedGreaterOrComma
            | Message::ExpectedWildcardBound
            | Message::ExpectedParenOrBracket
            | Message::ExpectedParenOrComma
            | Message::ArrayDimensionMissing
            | Message::DimensionAndInitializer
            | Message::ArrayWithDiamond
            | Message::VarCompound
            | Message::ExpectedCommaParenOrBracket
            | Message::DotClassExpected
            | Message::ArrayWithTypeArguments
            | Message::IllegalStartOfStatement
            | Message::ElseWithoutIf
            | Message::FinallyWithoutTry
            | Message::CatchWithoutTry
            | Message::Orphaned(_)
            | Message::GuardNotAllowed
            | Message::CaseDefaultOrBrace
            | Message::DefaultLabelNotAllowed => Route::Reported,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Accept {
    Identifier,
    Dot,
    Semicolon,
    Comma,
    LeftBrace,
    RightBrace,
    Star,
    Static,
    At,
    LeftBracket,
    RightBracket,
    Class,
    LeftParen,
    RightParen,
    Arrow,
    Greater,
    Colon,
    While,
    ColonOrArrow,
    Assign,
}

impl Accept {
    fn kind(self) -> TokenKind {
        match self {
            Accept::Identifier => TokenKind::Identifier,
            Accept::Dot => TokenKind::Punct(Punct::Dot),
            Accept::Semicolon => TokenKind::Punct(Punct::Semicolon),
            Accept::Comma => TokenKind::Punct(Punct::Comma),
            Accept::LeftBrace => TokenKind::Punct(Punct::LBrace),
            Accept::RightBrace => TokenKind::Punct(Punct::RBrace),
            Accept::Star => TokenKind::Punct(Punct::Star),
            Accept::Static => TokenKind::Keyword(Keyword::Static),
            Accept::At => TokenKind::Punct(Punct::At),
            Accept::LeftBracket => TokenKind::Punct(Punct::LBracket),
            Accept::RightBracket => TokenKind::Punct(Punct::RBracket),
            Accept::Class => TokenKind::Keyword(Keyword::Class),
            Accept::LeftParen => TokenKind::Punct(Punct::LParen),
            Accept::RightParen => TokenKind::Punct(Punct::RParen),
            Accept::Arrow => TokenKind::Punct(Punct::Arrow),
            Accept::Greater => TokenKind::Punct(Punct::Gt),
            Accept::Colon => TokenKind::Punct(Punct::Colon),
            Accept::While => TokenKind::Keyword(Keyword::While),
            Accept::ColonOrArrow => TokenKind::Punct(Punct::Colon),
            Accept::Assign => TokenKind::Punct(Punct::Assign),
        }
    }

    fn javac_name(self) -> &'static str {
        match self {
            Accept::Identifier => "<identifier>",
            Accept::Dot => "'.'",
            Accept::Semicolon => "';'",
            Accept::Comma => "','",
            Accept::LeftBrace => "'{'",
            Accept::RightBrace => "'}'",
            Accept::Star => "*",
            Accept::Static => "static",
            Accept::At => "@",
            Accept::LeftBracket => "'['",
            Accept::RightBracket => "']'",
            Accept::Class => "class",
            Accept::LeftParen => "'('",
            Accept::RightParen => "')'",
            Accept::Arrow => "->",
            Accept::Greater => ">",
            Accept::Colon => ":",
            Accept::While => "while",
            Accept::ColonOrArrow => ": or ->",
            Accept::Assign => "=",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rule {
    PreviousEnd,
    Current,
    Within(usize),
    Earlier(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Proposition {
    pub(super) message: Message,
    pub(super) rule: Rule,
    pub(super) at: usize,
    pub(super) severed: Option<usize>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Reason {
    Failed(Proposition),
    Logged(Proposition),
    Diagnosed(ParseError),
    ReadPast(ParseError),
}

impl Reason {
    pub(super) fn route(&self) -> Route {
        match self {
            Reason::Failed(proposition) => proposition.message.route(),
            Reason::Logged(_) | Reason::Diagnosed(_) => Route::Logged,
            Reason::ReadPast(_) => Route::Reported,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Reading {
    Short(ParseError),
    NotKnown,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Failure {
    pub(super) reason: Reason,
    pub(super) committed: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Miss {
    Declined,
    Failed(Failure),
}

impl From<Failure> for Miss {
    fn from(failure: Failure) -> Self {
        Miss::Failed(failure)
    }
}

impl Fails for Failure {
    fn settle(self) -> Option<Failure> {
        match self.committed {
            true => Some(self),
            false => None,
        }
    }
}

impl Fails for Miss {
    fn settle(self) -> Option<Failure> {
        match self {
            Miss::Declined => None,
            Miss::Failed(failure) => failure.settle(),
        }
    }
}

impl Input<'_> {
    pub(super) fn current(&self) -> Option<Lexeme> {
        match self.scan.pending(self.pos, self.severed) {
            Some(token) => Some(Lexeme {
                token,
                at: self.pos,
            }),
            None => self.scan.scanned.lexeme(self.pos),
        }
    }
}

impl Scan<'_> {
    pub(super) fn pending(&self, pos: usize, severed: Option<usize>) -> Option<Token> {
        let log = self.scanned.severed.borrow();
        severed
            .map(|at| log[at])
            .filter(|cut| cut.piece.at == pos)
            .map(|cut| cut.rest)
    }

    pub(super) fn error(&self, failure: Failure) -> ParseError {
        match failure.reason {
            Reason::Failed(proposition) | Reason::Logged(proposition) => self.diagnose(proposition),
            Reason::Diagnosed(error) | Reason::ReadPast(error) => error,
        }
    }

    pub(super) fn reading(&self, failure: Failure) -> Reading {
        match failure.reason {
            Reason::Failed(_) | Reason::Logged(_) | Reason::Diagnosed(_) => {
                let reported = self.error(failure);
                match self.scanned.asked.get() {
                    Asked::Within => Reading::Short(reported),
                    Asked::End => Reading::NotKnown,
                }
            }
            Reason::ReadPast(_) => Reading::NotKnown,
        }
    }

    fn diagnose(&self, proposition: Proposition) -> ParseError {
        let found = Input {
            scan: *self,
            pos: proposition.at,
            severed: proposition.severed,
            overflow: Overflow::Failing,
        }
        .current();
        let start = |token: Option<Lexeme>| {
            token.map_or(self.scanned.end_of_file, |lexeme| lexeme.token.start)
        };
        let offset = match (
            proposition.rule,
            self.pending(proposition.at, proposition.severed),
            proposition.at.checked_sub(1),
        ) {
            (Rule::Current, _, _) => start(found),
            (Rule::Within(index), _, _) => start(found) + index,
            (Rule::PreviousEnd, Some(rest), _) => rest.start,
            (Rule::PreviousEnd, None, Some(previous)) => self.scanned.lexemes[previous].token.end,
            (Rule::PreviousEnd, None, None) => 0,
            (Rule::Earlier(index), _, _) => start(self.scanned.lexeme(index)),
        };
        let message = match (found, proposition.message.route()) {
            (None, Route::Reported) => super::PREMATURE_EOF.to_owned(),
            (Some(_), Route::Reported) | (_, Route::Logged) => match proposition.message {
                Message::ModifierNotAllowed(name) => format!("modifier {name} not allowed here"),
                Message::Expected(accept) => format!("{} expected", accept.javac_name()),
                Message::EndOfInput => "<end of input> expected".to_owned(),
                Message::UnderscoreName => "underscore not allowed here".to_owned(),
                Message::UnderscoreBrackets => {
                    "the underscore keyword '_' is not allowed to be followed by brackets"
                        .to_owned()
                }
                Message::AssertName => super::ASSERT_KEYWORD.to_owned(),
                Message::EnumName => super::ENUM_KEYWORD.to_owned(),
                Message::ThisName => super::RECEIVER_THIS.to_owned(),
                Message::InvalidModuleDirective => {
                    "module directive keyword or '}' expected".to_owned()
                }
                Message::ExpectedWord(word) => format!("'{word}' expected"),
                Message::ExtraneousSemicolon => "extraneous semicolon".to_owned(),
                Message::ExpectedModule => "expected 'module'".to_owned(),
                Message::StatementNotExpected(_) => {
                    "statements not expected outside of methods and initializers".to_owned()
                }
                Message::TypeDeclarationExpected => {
                    "class, interface, enum, or record expected".to_owned()
                }
                Message::DefinitionExpected => super::DECLARATION_EXPECTED.to_owned(),
                Message::InvalidPermits => "invalid permits clause (...)".to_owned(),
                Message::GenericEnum => "enums cannot be generic".to_owned(),
                Message::RestrictedTypeName(word) => format!("'{word}' not allowed here (...)"),
                Message::ExpectedBraceOrSemicolon => "'}' or ';' expected".to_owned(),
                Message::ExpectedCommaBraceOrSemicolon => "',', '}', or ';' expected".to_owned(),
                Message::EnumConstantExpected => "enum constant expected here".to_owned(),
                Message::EnumConstantNotExpected => "enum constant not expected here".to_owned(),
                Message::VarargsReceiver => {
                    "varargs notation not allowed on receiver parameter".to_owned()
                }
                Message::ArrayReceiver => {
                    "legacy array notation not allowed on receiver parameter".to_owned()
                }
                Message::WrongReceiver => "wrong receiver parameter name".to_owned(),
                Message::InvalidCompactConstructor(record) => format!(
                    "invalid compact constructor in record {} (...)",
                    Cow::from(Spelling(record.token, self.scanned))
                ),
                Message::IntegerTooLarge => "integer number too large".to_owned(),
                Message::IllegalBinaryDigit => "illegal digit in a binary literal".to_owned(),
                Message::IllegalOctalDigit => "illegal digit in an octal literal".to_owned(),
                Message::FloatTooLarge => "floating-point number too large".to_owned(),
                Message::FloatTooSmall => "floating-point number too small".to_owned(),
                Message::AnnotationMissingElementValue => {
                    "annotation is missing element value".to_owned()
                }
                Message::UnnamedMember => "underscore not allowed here (...)".to_owned(),
                Message::InitializerInInterface => {
                    "initializers not allowed in interfaces".to_owned()
                }
                Message::InstanceInitializerInRecord => {
                    "instance initializers not allowed in records".to_owned()
                }
                Message::RecordInstanceField => "field declaration must be static (...)".to_owned(),
                Message::ExpectedOpenBraceOrSemicolon => "'{' or ';' expected".to_owned(),
                Message::RecordComponentModifiers => RECORD_COMPONENT_MODIFIERS.to_owned(),
                Message::CompactSourcePackage => {
                    "compact source file should not have package declaration".to_owned()
                }
                Message::RepeatedModifier => "repeated modifier".to_owned(),
                Message::IllegalStartOfType => "illegal start of type".to_owned(),
                Message::IllegalStartOfExpression => "illegal start of expression".to_owned(),
                Message::NotAllowedHere(name) => format!("'{name}' is not allowed here"),
                Message::ExpectedGreaterOrComma => "> or ',' expected".to_owned(),
                Message::ExpectedWildcardBound => ">, extends, or super expected".to_owned(),
                Message::ExpectedParenOrBracket => "'(' or '[' expected".to_owned(),
                Message::ExpectedParenOrComma => "')' or ',' expected".to_owned(),
                Message::ArrayDimensionMissing => "array dimension missing".to_owned(),
                Message::DimensionAndInitializer => {
                    "array creation with both dimension expression and initialization is illegal"
                        .to_owned()
                }
                Message::ArrayWithDiamond => "cannot create array with '<>'".to_owned(),
                Message::VarargsNotLast => super::declarations::VARARGS_NOT_LAST.to_owned(),
                Message::InvalidLambdaParameters => {
                    "invalid lambda parameter declaration (...)".to_owned()
                }
                Message::VarArrayElement(_) => {
                    "'var' is not allowed as an element type of an array".to_owned()
                }
                Message::VarCompound => "'var' is not allowed in a compound declaration".to_owned(),
                Message::ExpectedCommaParenOrBracket => "',', ')', or '[' expected".to_owned(),
                Message::VarargsLegacyArray => {
                    "legacy array notation not allowed on variable-arity parameter".to_owned()
                }
                Message::ComponentLegacyArray => {
                    "legacy array notation not allowed on record components".to_owned()
                }
                Message::DotClassExpected => "'.class' expected".to_owned(),
                Message::RecordPatternAnnotations => {
                    "annotations not allowed on record patterns".to_owned()
                }
                Message::NoAnnotationsOnDotClass(_) => {
                    "no annotations are allowed in the type of a class literal".to_owned()
                }
                Message::ArrayWithTypeArguments => {
                    "cannot create array with type arguments".to_owned()
                }
                Message::NotAStatement => "not a statement".to_owned(),
                Message::VariableNotAllowed => "variable declaration not allowed here".to_owned(),
                Message::ClassNotAllowed => {
                    "class, interface or enum declaration not allowed here".to_owned()
                }
                Message::SealedLocalClass => {
                    "sealed or non-sealed local classes are not allowed".to_owned()
                }
                Message::BadForInitializer => "bad initializer for for-loop".to_owned(),
                Message::IllegalStartOfStatement => "illegal start of statement".to_owned(),
                Message::ElseWithoutIf => "'else' without 'if'".to_owned(),
                Message::FinallyWithoutTry => "'finally' without 'try'".to_owned(),
                Message::CatchWithoutTry => "'catch' without 'try'".to_owned(),
                Message::TryWithoutCatch => {
                    "'try' without 'catch', 'finally' or resource declarations".to_owned()
                }
                Message::Orphaned(keyword) => format!("orphaned {keyword}"),
                Message::GuardNotAllowed => {
                    "guards are only allowed for case with a pattern".to_owned()
                }
                Message::UnexpectedCaseStatement => UNEXPECTED_CASE_STATEMENT.to_owned(),
                Message::CaseDefaultOrBrace => "case, default, or '}' expected".to_owned(),
                Message::DefaultLabelNotAllowed => "default label not allowed here".to_owned(),
                Message::InvalidYield => {
                    "invalid use of a restricted identifier 'yield' (...)".to_owned()
                }
                Message::ResourceNeedsVariable => RESOURCE_NEEDS_VARIABLE.to_owned(),
            },
        };
        ParseError::Diagnostic(Diagnostic { offset, message })
    }
}

const UNEXPECTED_CASE_STATEMENT: &str =
    "unexpected statement in case, expected is an expression, a block or a throw statement";

const RESOURCE_NEEDS_VARIABLE: &str = "the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable";

pub(super) const RECORD_COMPONENT_MODIFIERS: &str = "record components cannot have modifiers";

#[derive(Clone, Copy)]
pub(super) struct Is(pub(super) Accept);

impl Grammar for Is {
    type Output = Lexeme;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Lexeme> {
        match input.current() {
            Some(lexeme) if lexeme.token.kind == self.0.kind() => Ok((
                lexeme,
                Input {
                    pos: input.pos + 1,
                    ..input
                },
            )),
            Some(_) | None => Err(Failure {
                reason: Reason::Failed(Proposition {
                    message: Message::Expected(self.0),
                    rule: Rule::PreviousEnd,
                    at: input.pos,
                    severed: input.severed,
                }),
                committed: false,
            }),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Word(pub(super) &'static str);

impl Grammar for Word {
    type Output = Lexeme;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Lexeme, Miss> {
        match input.current() {
            Some(lexeme)
                if lexeme.token.kind == TokenKind::Identifier
                    && Spelling(lexeme.token, input.scan.scanned) == self.0 =>
            {
                Ok((
                    lexeme,
                    Input {
                        pos: input.pos + 1,
                        ..input
                    },
                ))
            }
            Some(_) | None => Err(Miss::Declined),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Expect(pub(super) Word);

impl Grammar for Expect {
    type Output = Lexeme;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Lexeme> {
        self.0.run(input).map_err(|_| Failure {
            reason: Reason::Failed(Proposition {
                message: Message::ExpectedWord(self.0.0),
                rule: Rule::Current,
                at: input.pos,
                severed: input.severed,
            }),
            committed: false,
        })
    }
}

#[cold]
#[inline(never)]
fn unidentified<'a>(this: ThisIdent, input: &Input<'a>) -> Ran<'a, Lexeme> {
    let refused = |message| Fail(message, Rule::Current, PhantomData).run(*input);
    match (input.current().map(|lexeme| lexeme.token.kind), this) {
        (Some(TokenKind::Keyword(Keyword::This)), ThisIdent::Allowed) => Any.run(*input),
        (Some(TokenKind::Keyword(Keyword::This)), ThisIdent::Refused) => refused(Message::ThisName),
        (Some(TokenKind::Keyword(Keyword::Underscore)), _) => refused(Message::UnderscoreName),
        (Some(TokenKind::Keyword(Keyword::Assert)), _) => refused(Message::AssertName),
        (Some(TokenKind::Keyword(Keyword::Enum)), _) => refused(Message::EnumName),
        (Some(_) | None, _) => Fail(
            Message::Expected(Accept::Identifier),
            Rule::PreviousEnd,
            PhantomData,
        )
        .run(*input),
    }
}

#[derive(Clone, Copy)]
pub(super) struct Ident(ThisIdent);

impl Grammar for Ident {
    type Output = Lexeme;
    type Failure = Failure;
    #[inline(always)]
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Lexeme> {
        match input.current() {
            Some(lexeme) if lexeme.token.kind == TokenKind::Identifier => Ok((
                lexeme,
                Input {
                    pos: input.pos + 1,
                    ..input
                },
            )),
            Some(_) | None => unidentified(self.0, &input),
        }
    }
}

pub(super) const LEADING_NAME: Ident = Ident(ThisIdent::Refused);

#[derive(Clone, Copy)]
pub(super) struct Name;

impl Grammar for Name {
    type Output = Lexeme;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Lexeme> {
        Ident(input.scan.this).run(input)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Underscore;

impl Grammar for Underscore {
    type Output = Lexeme;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Lexeme, Miss> {
        let (underscore, rest) = OneOf(&[TokenKind::Keyword(Keyword::Underscore)]).run(input)?;
        match rest.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Punct(Punct::LBracket)) => Err(Miss::Failed(Failure {
                reason: Reason::Failed(Proposition {
                    message: Message::UnderscoreBrackets,
                    rule: Rule::Current,
                    at: input.pos,
                    severed: input.severed,
                }),
                committed: true,
            })),
            Some(_) | None => Ok((underscore, rest)),
        }
    }
}

pub(super) const IDENT_OR_UNDERSCORE: Alt<Underscore, Name> = Alt(Underscore, Name);

#[derive(Clone, Copy)]
pub(super) struct Here;

impl Grammar for Here {
    type Output = (usize, Option<usize>);
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (usize, Option<usize>)> {
        Ok(((input.pos, input.severed), input))
    }
}

#[derive(Clone, Copy)]
pub(super) struct Any;

impl Grammar for Any {
    type Output = Lexeme;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Lexeme> {
        match input.current() {
            Some(lexeme) => Ok((
                lexeme,
                Input {
                    pos: input.pos + 1,
                    ..input
                },
            )),
            None => Err(Failure {
                reason: Reason::Failed(Proposition {
                    message: Message::IllegalStartOfExpression,
                    rule: Rule::Current,
                    at: input.pos,
                    severed: input.severed,
                }),
                committed: false,
            }),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct End;

impl Grammar for End {
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        match input.current() {
            None => Ok(((), input)),
            Some(_) => Err(Failure {
                reason: Reason::Failed(Proposition {
                    message: Message::EndOfInput,
                    rule: Rule::PreviousEnd,
                    at: input.pos,
                    severed: input.severed,
                }),
                committed: false,
            }),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Refuse<T>(
    pub(super) TokenKind,
    pub(super) Message,
    pub(super) Rule,
    pub(super) PhantomData<fn() -> T>,
);

impl<T> Grammar for Refuse<T> {
    type Output = T;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, T, Miss> {
        match input.current() {
            Some(lexeme) if lexeme.token.kind == self.0 => Err(Miss::Failed(Failure {
                reason: Reason::Failed(Proposition {
                    message: self.1,
                    rule: self.2,
                    at: input.pos,
                    severed: input.severed,
                }),
                committed: true,
            })),
            Some(_) | None => Err(Miss::Declined),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Not(pub(super) TokenKind);

impl Grammar for Not {
    type Output = ();
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (), Miss> {
        match input.current() {
            Some(lexeme) if lexeme.token.kind == self.0 => Err(Miss::Declined),
            Some(_) | None => Ok(((), input)),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Seq<A, B>(pub(super) A, pub(super) B);

impl<A: Grammar, B: Grammar<Failure = Failure>> Grammar for Seq<A, B> {
    type Output = (A::Output, B::Output);
    type Failure = A::Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Self::Output, A::Failure> {
        let (first, rest) = self.0.run(input)?;
        let (second, rest) = self.1.run(rest).map_err(|failure| Failure {
            committed: failure.committed || rest.pos > input.pos,
            ..failure
        })?;
        Ok(((first, second), rest))
    }
}

#[derive(Clone, Copy)]
pub(super) struct Alt<A, B>(pub(super) A, pub(super) B);

impl<A: Grammar, B: Grammar<Output = A::Output>> Grammar for Alt<A, B> {
    type Output = A::Output;
    type Failure = B::Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Self::Output, B::Failure> {
        match self.0.run(input).map_err(Fails::settle) {
            Ok(ran) => Ok(ran),
            Err(Some(failure)) => Err(failure.into()),
            Err(None) => self.1.run(input),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Opt<P>(pub(super) P);

impl<P: Grammar> Grammar for Opt<P> {
    type Output = Option<P::Output>;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Self::Output> {
        match self.0.run(input).map_err(Fails::settle) {
            Ok((output, rest)) => Ok((Some(output), rest)),
            Err(Some(failure)) => Err(failure),
            Err(None) => Ok((None, input)),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Many<P>(pub(super) P);

impl<P: Grammar> Grammar for Many<P> {
    type Output = Vec<P::Output>;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Self::Output> {
        self.gather(Vec::new(), input)
    }
}

impl<P: Grammar> Many<P> {
    fn gather<'a>(&self, mut read: Vec<P::Output>, input: Input<'a>) -> Ran<'a, Vec<P::Output>> {
        match self.0.run(input).map_err(Fails::settle) {
            Ok((item, rest)) => {
                read.push(item);
                self.gather(read, rest)
            }
            Err(Some(failure)) => Err(failure),
            Err(None) => Ok((read, input)),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Map<P, F>(pub(super) P, pub(super) F);

impl<P: Grammar, T, F: Fn(P::Output) -> T> Grammar for Map<P, F> {
    type Output = T;
    type Failure = P::Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, T, P::Failure> {
        let (output, rest) = self.0.run(input)?;
        Ok(((self.1)(output), rest))
    }
}

#[derive(Clone, Copy)]
pub(super) struct Check<P, F>(pub(super) P, pub(super) F);

impl<P: Grammar, T, F: Fn(P::Output) -> Result<T, Failure>> Grammar for Check<P, F> {
    type Output = T;
    type Failure = P::Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, T, P::Failure> {
        let (output, rest) = self.0.run(input)?;
        let checked = (self.1)(output).map_err(|failure| Failure {
            committed: true,
            ..failure
        })?;
        Ok((checked, rest))
    }
}

#[derive(Clone, Copy)]
pub(super) struct Ahead<P, Q>(pub(super) P, pub(super) Q);

impl<P: Grammar, Q: Grammar> Grammar for Ahead<P, Q> {
    type Output = P::Output;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, P::Output, Miss> {
        let (output, rest) = self.0.run(input).map_err(|_| Miss::Declined)?;
        self.1
            .run(rest)
            .map(|_| (output, rest))
            .map_err(|_| Miss::Declined)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Peek<P>(pub(super) P);

impl<P: Grammar> Grammar for Peek<P> {
    type Output = ();
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (), Miss> {
        self.0
            .run(input)
            .map(|_| ((), input))
            .map_err(|_| Miss::Declined)
    }
}

#[derive(Clone, Copy)]
pub(super) struct OneOf(pub(super) &'static [TokenKind]);

impl Grammar for OneOf {
    type Output = Lexeme;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Lexeme, Miss> {
        match input.current() {
            Some(lexeme) if self.0.contains(&lexeme.token.kind) => Ok((
                lexeme,
                Input {
                    pos: input.pos + 1,
                    ..input
                },
            )),
            Some(_) | None => Err(Miss::Declined),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Cut<P>(pub(super) P);

impl<P: Grammar<Failure = Failure>> Grammar for Cut<P> {
    type Output = P::Output;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, P::Output> {
        self.0.run(input).map_err(|failure| Failure {
            committed: true,
            ..failure
        })
    }
}

#[derive(Clone, Copy)]
pub(super) struct Fail<T>(
    pub(super) Message,
    pub(super) Rule,
    pub(super) PhantomData<fn() -> T>,
);

impl<T> Grammar for Fail<T> {
    type Output = T;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, T> {
        Err(Failure {
            reason: Reason::Failed(Proposition {
                message: self.0,
                rule: self.1,
                at: input.pos,
                severed: input.severed,
            }),
            committed: false,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Closing {
    Whole(Lexeme),
    Split(Lexeme),
}

#[derive(Clone, Copy)]
pub(super) struct Close;

impl Grammar for Close {
    type Output = Closing;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Closing> {
        let greater = TokenKind::Punct(Punct::Gt);
        let rest = |kind: TokenKind, lexeme: Lexeme| {
            let piece = Lexeme {
                token: Token {
                    kind: greater,
                    start: lexeme.token.start,
                    end: lexeme.token.start + 1,
                },
                at: lexeme.at,
            };
            let rest = Token {
                kind,
                start: lexeme.token.start + 1,
                end: lexeme.token.end,
            };
            let severed = {
                let mut log = input.scan.scanned.severed.borrow_mut();
                log.push(Severed {
                    piece,
                    rest,
                    earlier: input.severed,
                });
                log.len() - 1
            };
            Ok((
                Closing::Split(piece),
                Input {
                    severed: Some(severed),
                    ..input
                },
            ))
        };
        match input.current().map(|lexeme| (lexeme, lexeme.token.kind)) {
            Some((lexeme, TokenKind::Punct(Punct::Gt))) => Ok((
                Closing::Whole(lexeme),
                Input {
                    pos: input.pos + 1,
                    ..input
                },
            )),
            Some((lexeme, TokenKind::Punct(Punct::GtGt))) => rest(greater, lexeme),
            Some((lexeme, TokenKind::Punct(Punct::GtGtGt))) => {
                rest(TokenKind::Punct(Punct::GtGt), lexeme)
            }
            Some((lexeme, TokenKind::Punct(Punct::GtEq))) => {
                rest(TokenKind::Punct(Punct::Assign), lexeme)
            }
            Some((lexeme, TokenKind::Punct(Punct::GtGtEq))) => {
                rest(TokenKind::Punct(Punct::GtEq), lexeme)
            }
            Some((lexeme, TokenKind::Punct(Punct::GtGtGtEq))) => {
                rest(TokenKind::Punct(Punct::GtGtEq), lexeme)
            }
            Some(_) | None => Err(Failure {
                reason: Reason::Failed(Proposition {
                    message: Message::ExpectedGreaterOrComma,
                    rule: Rule::Current,
                    at: input.pos,
                    severed: input.severed,
                }),
                committed: false,
            }),
        }
    }
}

pub(super) const IDENTIFIER: Is = Is(Accept::Identifier);
pub(super) const DOT: Is = Is(Accept::Dot);
pub(super) const SEMICOLON: Is = Is(Accept::Semicolon);
pub(super) const COMMA: Is = Is(Accept::Comma);
pub(super) const LEFT_BRACE: Is = Is(Accept::LeftBrace);
pub(super) const RIGHT_BRACE: Is = Is(Accept::RightBrace);
pub(super) const STAR: Is = Is(Accept::Star);
pub(super) const STATIC: Is = Is(Accept::Static);
pub(super) const AT: Is = Is(Accept::At);
pub(super) const LEFT_BRACKET: Is = Is(Accept::LeftBracket);
pub(super) const RIGHT_BRACKET: Is = Is(Accept::RightBracket);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::modifiers::AnnotationGrammar;
    use crate::parser::{Diagnostic, ParseError};
    use crate::parser::{Parser, Scanned};

    type Case<'c> = (
        &'c str,
        &'c dyn Fn(Input) -> Result<(String, usize), Miss>,
        Result<(&'c str, usize), (usize, &'c str)>,
    );

    #[test]
    fn when_pending_with_each_position_and_split_then_returns_the_rest_split_there() {
        let (scanned, _) = Scanned::new(">>> x").expect("the source lexes");
        let input = Input {
            scan: Parser::from(&scanned).scan,
            pos: 0,
            severed: None,
            overflow: Overflow::Failing,
        };
        let Ok((_, split)) = Close.run(input) else {
            panic!("the closing splits");
        };
        let rest = Token {
            kind: TokenKind::Punct(Punct::GtGt),
            start: 1,
            end: 3,
        };
        let cases = [
            (0, None, None),
            (0, split.severed, Some(rest)),
            (1, split.severed, None),
        ];
        for (pos, severed, expected) in cases {
            let pending = input.scan.pending(pos, severed);

            assert_eq!(pending, expected, "{pos} {severed:?}");
        }
    }

    #[test]
    fn when_run_with_each_combinator_then_returns_its_output_or_javac_s_error() {
        let text =
            |source: &str, lexeme: Lexeme| source[lexeme.token.start..lexeme.token.end].to_owned();
        let repeated = |names: Vec<Lexeme>| match names.as_slice() {
            [_, second, ..] => Err(Failure {
                reason: Reason::Failed(Proposition {
                    message: Message::RepeatedModifier,
                    rule: Rule::Current,
                    at: second.at,
                    severed: None,
                }),
                committed: false,
            }),
            _ => Ok(names.len()),
        };
        let premature = super::super::PREMATURE_EOF;
        let closed = |source: &str, closing: Closing, rest: Input| {
            let close = match closing {
                Closing::Whole(close) | Closing::Split(close) => close.token,
            };
            std::iter::once(&source[close.start..close.end])
                .chain(
                    rest.scan
                        .pending(rest.pos, rest.severed)
                        .map(|split| &source[split.start..split.end]),
                )
                .collect::<Vec<_>>()
                .join("|")
        };
        let cases: [Case; 72] = [
            (
                "_",
                &|i| Underscore.run(i).map(|(o, r)| (text("_", o), r.pos)),
                Ok(("_", 1)),
            ),
            (
                "_ a",
                &|i| Underscore.run(i).map(|(o, r)| (text("_ a", o), r.pos)),
                Ok(("_", 1)),
            ),
            (
                "_ []",
                &|i| Underscore.run(i).map(|(o, r)| (text("_ []", o), r.pos)),
                Err((
                    0,
                    "the underscore keyword '_' is not allowed to be followed by brackets",
                )),
            ),
            (
                "_ []",
                &|i| {
                    Opt(IDENT_OR_UNDERSCORE)
                        .run(i)
                        .map(|(o, r)| (o.map_or_else(String::new, |o| text("_ []", o)), r.pos))
                        .map_err(Into::into)
                },
                Err((
                    0,
                    "the underscore keyword '_' is not allowed to be followed by brackets",
                )),
            ),
            (
                "_",
                &|i| {
                    IDENT_OR_UNDERSCORE
                        .run(i)
                        .map(|(o, r)| (text("_", o), r.pos))
                        .map_err(Into::into)
                },
                Ok(("_", 1)),
            ),
            (
                "a []",
                &|i| {
                    IDENT_OR_UNDERSCORE
                        .run(i)
                        .map(|(o, r)| (text("a []", o), r.pos))
                        .map_err(Into::into)
                },
                Ok(("a", 1)),
            ),
            (
                "a",
                &|i| {
                    Name.run(i)
                        .map(|(o, r)| (text("a", o), r.pos))
                        .map_err(Into::into)
                },
                Ok(("a", 1)),
            ),
            (
                "; a",
                &|i| {
                    Name.run(i)
                        .map(|(o, r)| (text("; a", o), r.pos))
                        .map_err(Into::into)
                },
                Err((0, "<identifier> expected")),
            ),
            (
                "_",
                &|i| {
                    Name.run(i)
                        .map(|(o, r)| (text("_", o), r.pos))
                        .map_err(Into::into)
                },
                Err((0, "underscore not allowed here")),
            ),
            (
                "assert",
                &|i| {
                    Name.run(i)
                        .map(|(o, r)| (text("assert", o), r.pos))
                        .map_err(Into::into)
                },
                Err((0, super::super::ASSERT_KEYWORD)),
            ),
            (
                "enum",
                &|i| {
                    Name.run(i)
                        .map(|(o, r)| (text("enum", o), r.pos))
                        .map_err(Into::into)
                },
                Err((0, super::super::ENUM_KEYWORD)),
            ),
            (
                "this",
                &|i| {
                    Name.run(i)
                        .map(|(o, r)| (text("this", o), r.pos))
                        .map_err(Into::into)
                },
                Err((0, super::super::RECEIVER_THIS)),
            ),
            (
                "this",
                &|i| {
                    Seq(ThisIdent::Allowed, Name)
                        .run(i)
                        .map(|(((), o), r)| (text("this", o), r.pos))
                        .map_err(Into::into)
                },
                Ok(("this", 1)),
            ),
            (
                "this",
                &|i| {
                    Seq(ThisIdent::Allowed, Seq(ThisIdent::Refused, Name))
                        .run(i)
                        .map(|(((), ((), o)), r)| (text("this", o), r.pos))
                        .map_err(Into::into)
                },
                Err((0, super::super::RECEIVER_THIS)),
            ),
            (
                "this",
                &|i| {
                    Seq(ThisIdent::Allowed, LEADING_NAME)
                        .run(i)
                        .map(|(((), o), r)| (text("this", o), r.pos))
                        .map_err(Into::into)
                },
                Err((0, super::super::RECEIVER_THIS)),
            ),
            (
                "a ;",
                &|i| {
                    Seq(Name, SEMICOLON)
                        .run(i)
                        .map(|((a, s), r)| (text("a ;", a) + &text("a ;", s), r.pos))
                        .map_err(Into::into)
                },
                Ok(("a;", 2)),
            ),
            (
                "a b",
                &|i| {
                    Seq(Name, SEMICOLON)
                        .run(i)
                        .map(|(_, r)| (String::new(), r.pos))
                        .map_err(Into::into)
                },
                Err((1, "';' expected")),
            ),
            (
                "a",
                &|i| {
                    Seq(Name, SEMICOLON)
                        .run(i)
                        .map(|(_, r)| (String::new(), r.pos))
                        .map_err(Into::into)
                },
                Err((1, premature)),
            ),
            (
                "; a",
                &|i| {
                    Seq(Name, SEMICOLON)
                        .run(i)
                        .map(|(_, r)| (String::new(), r.pos))
                        .map_err(Into::into)
                },
                Err((0, "<identifier> expected")),
            ),
            (
                "{ ;",
                &|i| {
                    Alt(Map(Seq(LEFT_BRACE, Name), |(_, n)| n), SEMICOLON)
                        .run(i)
                        .map(|(o, r)| (text("{ ;", o), r.pos))
                        .map_err(Into::into)
                },
                Err((1, "<identifier> expected")),
            ),
            (
                "; x",
                &|i| {
                    Alt(Map(Seq(LEFT_BRACE, Name), |(_, n)| n), SEMICOLON)
                        .run(i)
                        .map(|(o, r)| (text("; x", o), r.pos))
                        .map_err(Into::into)
                },
                Ok((";", 1)),
            ),
            (
                "x",
                &|i| {
                    Alt(SEMICOLON, DOT)
                        .run(i)
                        .map(|(o, r)| (text("x", o), r.pos))
                        .map_err(Into::into)
                },
                Err((0, "'.' expected")),
            ),
            (
                "x",
                &|i| {
                    STAR.run(i)
                        .map(|(o, r)| (text("x", o), r.pos))
                        .map_err(Into::into)
                },
                Err((0, "* expected")),
            ),
            (
                "x",
                &|i| {
                    STATIC
                        .run(i)
                        .map(|(o, r)| (text("x", o), r.pos))
                        .map_err(Into::into)
                },
                Err((0, "static expected")),
            ),
            (
                "a",
                &|i| {
                    Opt(Name)
                        .run(i)
                        .map(|(o, r)| (o.map_or("none".to_owned(), |o| text("a", o)), r.pos))
                        .map_err(Into::into)
                },
                Ok(("a", 1)),
            ),
            (
                ";",
                &|i| {
                    Opt(Name)
                        .run(i)
                        .map(|(o, r)| (o.map_or("none".to_owned(), |o| text(";", o)), r.pos))
                        .map_err(Into::into)
                },
                Ok(("none", 0)),
            ),
            (
                ". ;",
                &|i| {
                    Opt(Seq(DOT, Name))
                        .run(i)
                        .map(|(_, r)| (String::new(), r.pos))
                        .map_err(Into::into)
                },
                Err((1, "<identifier> expected")),
            ),
            (
                "a . b . c",
                &|i| {
                    Many(Seq(DOT, Name))
                        .run(Input { pos: 1, ..i })
                        .map(|(o, r)| {
                            (
                                o.iter().map(|(_, n)| text("a . b . c", *n)).collect(),
                                r.pos,
                            )
                        })
                        .map_err(Into::into)
                },
                Ok(("bc", 5)),
            ),
            (
                "a . ;",
                &|i| {
                    Many(Seq(DOT, Name))
                        .run(Input { pos: 1, ..i })
                        .map(|(o, r)| (o.len().to_string(), r.pos))
                        .map_err(Into::into)
                },
                Err((3, "<identifier> expected")),
            ),
            (
                "a . b",
                &|i| {
                    Many(Seq(Ahead(DOT, Not(TokenKind::Punct(Punct::Star))), Name))
                        .run(Input { pos: 1, ..i })
                        .map(|(o, r)| (o.iter().map(|(_, n)| text("a . b", *n)).collect(), r.pos))
                        .map_err(Into::into)
                },
                Ok(("b", 3)),
            ),
            (
                "x",
                &|i| {
                    COMMA
                        .run(i)
                        .map(|(o, r)| (text("x", o), r.pos))
                        .map_err(Into::into)
                },
                Err((0, "',' expected")),
            ),
            (
                "x",
                &|i| {
                    LEFT_BRACE
                        .run(i)
                        .map(|(o, r)| (text("x", o), r.pos))
                        .map_err(Into::into)
                },
                Err((0, "'{' expected")),
            ),
            (
                "x",
                &|i| {
                    RIGHT_BRACE
                        .run(i)
                        .map(|(o, r)| (text("x", o), r.pos))
                        .map_err(Into::into)
                },
                Err((0, "'}' expected")),
            ),
            (
                "a ;",
                &|i| {
                    Ahead(DOT, Not(TokenKind::Punct(Punct::Star)))
                        .run(Input { pos: 1, ..i })
                        .map(|(o, r)| (text("a ;", o), r.pos))
                },
                Err((0, "declined")),
            ),
            (
                "a . *",
                &|i| {
                    Many(Seq(Ahead(DOT, Not(TokenKind::Punct(Punct::Star))), Name))
                        .run(Input { pos: 1, ..i })
                        .map(|(o, r)| (o.len().to_string(), r.pos))
                        .map_err(Into::into)
                },
                Ok(("0", 1)),
            ),
            (
                "*",
                &|i| {
                    Not(TokenKind::Punct(Punct::Star))
                        .run(i)
                        .map(|(_, r)| (String::new(), r.pos))
                },
                Err((0, "declined")),
            ),
            (
                "a",
                &|i| {
                    Not(TokenKind::Punct(Punct::Star))
                        .run(i)
                        .map(|(_, r)| ("not".to_owned(), r.pos))
                },
                Ok(("not", 0)),
            ),
            (
                "module a",
                &|i| {
                    Ahead(Word("module"), IDENTIFIER)
                        .run(i)
                        .map(|(o, r)| (text("module a", o), r.pos))
                },
                Ok(("module", 1)),
            ),
            (
                "module ;",
                &|i| {
                    Ahead(Word("module"), IDENTIFIER)
                        .run(i)
                        .map(|(o, r)| (text("module ;", o), r.pos))
                },
                Err((0, "declined")),
            ),
            (
                "x a",
                &|i| {
                    Ahead(Word("module"), IDENTIFIER)
                        .run(i)
                        .map(|(o, r)| (text("x a", o), r.pos))
                },
                Err((0, "declined")),
            ),
            (
                "module ;",
                &|i| {
                    Alt(Ahead(Word("module"), IDENTIFIER), Name)
                        .run(i)
                        .map(|(o, r)| (text("module ;", o), r.pos))
                        .map_err(Into::into)
                },
                Ok(("module", 1)),
            ),
            (
                "with",
                &|i| Word("with").run(i).map(|(o, r)| (text("with", o), r.pos)),
                Ok(("with", 1)),
            ),
            (
                "x",
                &|i| Word("with").run(i).map(|(o, r)| (text("x", o), r.pos)),
                Err((0, "declined")),
            ),
            (
                "x",
                &|i| {
                    Expect(Word("with"))
                        .run(i)
                        .map(|(o, r)| (text("x", o), r.pos))
                        .map_err(Into::into)
                },
                Err((0, "'with' expected")),
            ),
            (
                "",
                &|i| {
                    Expect(Word("with"))
                        .run(i)
                        .map(|(o, r)| (text("", o), r.pos))
                        .map_err(Into::into)
                },
                Err((0, "'with' expected")),
            ),
            (
                "",
                &|i| {
                    End.run(i)
                        .map(|(_, r)| ("end".to_owned(), r.pos))
                        .map_err(Into::into)
                },
                Ok(("end", 0)),
            ),
            (
                "a } b",
                &|i| {
                    Seq(Name, End)
                        .run(i)
                        .map(|(_, r)| (String::new(), r.pos))
                        .map_err(Into::into)
                },
                Err((1, "<end of input> expected")),
            ),
            (
                "x",
                &|i| {
                    Alt(
                        Refuse(
                            TokenKind::Identifier,
                            Message::InvalidModuleDirective,
                            Rule::Current,
                            PhantomData,
                        ),
                        Name,
                    )
                    .run(i)
                    .map(|(o, r)| (text("x", o), r.pos))
                    .map_err(Into::into)
                },
                Err((0, "module directive keyword or '}' expected")),
            ),
            (
                "}",
                &|i| {
                    Alt(
                        Refuse(
                            TokenKind::Identifier,
                            Message::InvalidModuleDirective,
                            Rule::Current,
                            PhantomData,
                        ),
                        RIGHT_BRACE,
                    )
                    .run(i)
                    .map(|(o, r)| (text("}", o), r.pos))
                    .map_err(Into::into)
                },
                Ok(("}", 1)),
            ),
            (
                "a a",
                &|i| {
                    Check(Many(Name), repeated)
                        .run(i)
                        .map(|(o, r)| (o.to_string(), r.pos))
                        .map_err(Into::into)
                },
                Err((2, "repeated modifier")),
            ),
            (
                "a",
                &|i| {
                    Check(Many(Name), repeated)
                        .run(i)
                        .map(|(o, r)| (o.to_string(), r.pos))
                        .map_err(Into::into)
                },
                Ok(("1", 1)),
            ),
            (
                "a",
                &|i| {
                    Map(Name, |n: Lexeme| n.at + 10)
                        .run(i)
                        .map(|(o, r)| (o.to_string(), r.pos))
                        .map_err(Into::into)
                },
                Ok(("10", 1)),
            ),
            (
                "x",
                &|i| {
                    AT.run(i)
                        .map(|(o, r)| (text("x", o), r.pos))
                        .map_err(Into::into)
                },
                Err((0, "@ expected")),
            ),
            (
                "x",
                &|i| {
                    LEFT_BRACKET
                        .run(i)
                        .map(|(o, r)| (text("x", o), r.pos))
                        .map_err(Into::into)
                },
                Err((0, "'[' expected")),
            ),
            (
                "x",
                &|i| {
                    RIGHT_BRACKET
                        .run(i)
                        .map(|(o, r)| (text("x", o), r.pos))
                        .map_err(Into::into)
                },
                Err((0, "']' expected")),
            ),
            (
                "a",
                &|i| Peek(Name).run(i).map(|(_, r)| ("peeked".to_owned(), r.pos)),
                Ok(("peeked", 0)),
            ),
            (
                ";",
                &|i| Peek(Name).run(i).map(|(_, r)| ("peeked".to_owned(), r.pos)),
                Err((0, "declined")),
            ),
            (
                "@A x",
                &|i| {
                    AnnotationGrammar
                        .run(i)
                        .map(|(o, r)| (format!("{}", o.at.at), r.pos))
                        .map_err(Into::into)
                },
                Ok(("0", 2)),
            ),
            (
                "@;",
                &|i| {
                    AnnotationGrammar
                        .run(i)
                        .map(|(_, r)| (String::new(), r.pos))
                        .map_err(Into::into)
                },
                Err((1, "<identifier> expected")),
            ),
            (
                ">> x",
                &|i| {
                    Close
                        .run(i)
                        .and_then(|(_, r)| SEMICOLON.run(r))
                        .map(|(_, r)| (String::new(), r.pos))
                        .map_err(Into::into)
                },
                Err((1, "';' expected")),
            ),
            (
                "int",
                &|i| {
                    OneOf(&[TokenKind::Keyword(Keyword::Int)])
                        .run(i)
                        .map(|(o, r)| (text("int", o), r.pos))
                },
                Ok(("int", 1)),
            ),
            (
                "x",
                &|i| {
                    OneOf(&[TokenKind::Keyword(Keyword::Int)])
                        .run(i)
                        .map(|(o, r)| (text("x", o), r.pos))
                },
                Err((0, "declined")),
            ),
            (
                "; a",
                &|i| {
                    Alt(Cut(Name), SEMICOLON)
                        .run(i)
                        .map(|(o, r)| (text("; a", o), r.pos))
                        .map_err(Into::into)
                },
                Err((0, "<identifier> expected")),
            ),
            (
                "a",
                &|i| {
                    Cut(Name)
                        .run(i)
                        .map(|(o, r)| (text("a", o), r.pos))
                        .map_err(Into::into)
                },
                Ok(("a", 1)),
            ),
            (
                "x",
                &|i| {
                    Fail::<()>(Message::IllegalStartOfType, Rule::Current, PhantomData)
                        .run(i)
                        .map(|(_, r)| (String::new(), r.pos))
                        .map_err(Into::into)
                },
                Err((0, "illegal start of type")),
            ),
            (
                ">",
                &|i| {
                    Close
                        .run(i)
                        .map(|(o, r)| (closed(">", o, r), r.pos))
                        .map_err(Into::into)
                },
                Ok((">", 1)),
            ),
            (
                ">>",
                &|i| {
                    Close
                        .run(i)
                        .map(|(o, r)| (closed(">>", o, r), r.pos))
                        .map_err(Into::into)
                },
                Ok((">|>", 0)),
            ),
            (
                ">>>",
                &|i| {
                    Close
                        .run(i)
                        .map(|(o, r)| (closed(">>>", o, r), r.pos))
                        .map_err(Into::into)
                },
                Ok((">|>>", 0)),
            ),
            (
                ">=",
                &|i| {
                    Close
                        .run(i)
                        .map(|(o, r)| (closed(">=", o, r), r.pos))
                        .map_err(Into::into)
                },
                Ok((">|=", 0)),
            ),
            (
                ">>=",
                &|i| {
                    Close
                        .run(i)
                        .map(|(o, r)| (closed(">>=", o, r), r.pos))
                        .map_err(Into::into)
                },
                Ok((">|>=", 0)),
            ),
            (
                ">>>=",
                &|i| {
                    Close
                        .run(i)
                        .map(|(o, r)| (closed(">>>=", o, r), r.pos))
                        .map_err(Into::into)
                },
                Ok((">|>>=", 0)),
            ),
            (
                "x",
                &|i| {
                    Close
                        .run(i)
                        .map(|(o, r)| (closed("x", o, r), r.pos))
                        .map_err(Into::into)
                },
                Err((0, "> or ',' expected")),
            ),
        ];
        for (source, run, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let input = Input {
                scan: Parser::from(&scanned).scan,
                pos: 0,
                severed: None,
                overflow: Overflow::Failing,
            };

            let result = run(input).map_err(|miss| match miss {
                Miss::Declined => ParseError::Diagnostic(Diagnostic {
                    offset: 0,
                    message: "declined".to_owned(),
                }),
                Miss::Failed(failure) => input.scan.error(failure),
            });

            assert_eq!(
                result,
                expected
                    .map(|(output, pos)| (output.to_owned(), pos))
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
    fn when_error_with_a_message_at_the_end_of_the_file_then_returns_it_only_if_javac_logs_it_itself()
     {
        let (scanned, _) = Scanned::new("R").expect("the source lexes");
        let scan = Parser::from(&scanned).scan;
        let record = scan.scanned.lexeme(0).expect("the source has a token");
        let cases: [(Message, &str); 42] = [
            (Message::ExpectedWord("with"), "'with' expected"),
            (Message::UnderscoreName, "underscore not allowed here"),
            (
                Message::UnderscoreBrackets,
                "the underscore keyword '_' is not allowed to be followed by brackets",
            ),
            (
                Message::AssertName,
                "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
            ),
            (
                Message::EnumName,
                "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
            ),
            (
                Message::ThisName,
                "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
            ),
            (Message::InvalidPermits, "invalid permits clause (...)"),
            (Message::GenericEnum, "enums cannot be generic"),
            (
                Message::VarargsReceiver,
                "varargs notation not allowed on receiver parameter",
            ),
            (
                Message::ArrayReceiver,
                "legacy array notation not allowed on receiver parameter",
            ),
            (Message::WrongReceiver, "wrong receiver parameter name"),
            (
                Message::InvalidCompactConstructor(record),
                "invalid compact constructor in record R (...)",
            ),
            (Message::IntegerTooLarge, "integer number too large"),
            (
                Message::IllegalBinaryDigit,
                "illegal digit in a binary literal",
            ),
            (
                Message::IllegalOctalDigit,
                "illegal digit in an octal literal",
            ),
            (Message::FloatTooLarge, "floating-point number too large"),
            (Message::FloatTooSmall, "floating-point number too small"),
            (Message::UnnamedMember, "underscore not allowed here (...)"),
            (
                Message::InitializerInInterface,
                "initializers not allowed in interfaces",
            ),
            (
                Message::InstanceInitializerInRecord,
                "instance initializers not allowed in records",
            ),
            (
                Message::RecordComponentModifiers,
                "record components cannot have modifiers",
            ),
            (
                Message::CompactSourcePackage,
                "compact source file should not have package declaration",
            ),
            (Message::RepeatedModifier, "repeated modifier"),
            (
                Message::ModifierNotAllowed("static"),
                "modifier static not allowed here",
            ),
            (
                Message::VarargsNotLast,
                "varargs parameter must be the last parameter",
            ),
            (
                Message::InvalidLambdaParameters,
                "invalid lambda parameter declaration (...)",
            ),
            (
                Message::VarargsLegacyArray,
                "legacy array notation not allowed on variable-arity parameter",
            ),
            (
                Message::ComponentLegacyArray,
                "legacy array notation not allowed on record components",
            ),
            (
                Message::RecordPatternAnnotations,
                "annotations not allowed on record patterns",
            ),
            (
                Message::NoAnnotationsOnDotClass(Route::Logged),
                "no annotations are allowed in the type of a class literal",
            ),
            (Message::NotAStatement, "not a statement"),
            (
                Message::VariableNotAllowed,
                "variable declaration not allowed here",
            ),
            (
                Message::ClassNotAllowed,
                "class, interface or enum declaration not allowed here",
            ),
            (
                Message::SealedLocalClass,
                "sealed or non-sealed local classes are not allowed",
            ),
            (Message::BadForInitializer, "bad initializer for for-loop"),
            (
                Message::TryWithoutCatch,
                "'try' without 'catch', 'finally' or resource declarations",
            ),
            (
                Message::UnexpectedCaseStatement,
                "unexpected statement in case, expected is an expression, a block or a throw statement",
            ),
            (
                Message::InvalidYield,
                "invalid use of a restricted identifier 'yield' (...)",
            ),
            (
                Message::ResourceNeedsVariable,
                "the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable",
            ),
            (
                Message::NoAnnotationsOnDotClass(Route::Reported),
                "reached end of file while parsing",
            ),
            (Message::VarCompound, "reached end of file while parsing"),
            (
                Message::IllegalStartOfType,
                "reached end of file while parsing",
            ),
        ];
        for (message, expected) in cases {
            let error = scan.error(Failure {
                reason: Reason::Failed(Proposition {
                    message,
                    rule: Rule::Current,
                    at: 1,
                    severed: None,
                }),
                committed: true,
            });

            assert_eq!(
                error,
                ParseError::Diagnostic(Diagnostic {
                    offset: 1,
                    message: expected.to_owned(),
                }),
                "{message:?}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_file_that_ends_behind_a_refusal_javac_logs_itself_then_returns_javac_s_error()
     {
        let cases: [(&str, usize, &str); 49] = [
            (
                "class A { void f(A this.t",
                25,
                "wrong receiver parameter name",
            ),
            (
                "class A { void f(A a.b",
                22,
                "wrong receiver parameter name",
            ),
            ("class A { void f(A a.b #", 23, "illegal character: '#'"),
            (
                "class A { void f(A a.b\n/* c */",
                30,
                "wrong receiver parameter name",
            ),
            (
                "class A { void f(A ... this",
                27,
                "varargs notation not allowed on receiver parameter",
            ),
            (
                "class A { void f(A ... a.b",
                26,
                "varargs notation not allowed on receiver parameter",
            ),
            (
                "class A { void f(A this[",
                23,
                "legacy array notation not allowed on receiver parameter",
            ),
            (
                "class A { void f(A this",
                23,
                "reached end of file while parsing",
            ),
            (
                "record R(sealed @A",
                9,
                "record components cannot have modifiers",
            ),
            (
                "record R(final",
                9,
                "record components cannot have modifiers",
            ),
            (
                "record R(final /* c */",
                9,
                "record components cannot have modifiers",
            ),
            ("record R(static #", 16, "illegal character: '#'"),
            (
                "record R(int a, final",
                16,
                "record components cannot have modifiers",
            ),
            ("record R(@A", 11, "reached end of file while parsing"),
            ("module a { provides b.C", 23, "'with' expected"),
            ("module a { provides b.C #", 24, "illegal character: '#'"),
            (
                "module a { provides b.C with",
                28,
                "reached end of file while parsing",
            ),
            (
                "class A { Object o = @A b.class",
                31,
                "no annotations are allowed in the type of a class literal",
            ),
            (
                "class A { Object o = <T>@A b.class",
                34,
                "no annotations are allowed in the type of a class literal",
            ),
            (
                "class A { Object o = @A b.class #",
                32,
                "illegal character: '#'",
            ),
            (
                "class A { Object o = b @A [].class",
                34,
                "reached end of file while parsing",
            ),
            (
                "class A { Object o = b @A [].class;",
                34,
                "no annotations are allowed in the type of a class literal",
            ),
            (
                "class A { void f(static",
                23,
                "modifier static not allowed here",
            ),
            (
                "class A { void f(A... a[",
                23,
                "legacy array notation not allowed on variable-arity parameter",
            ),
            (
                "record R(A a[",
                12,
                "legacy array notation not allowed on record components",
            ),
            (
                "class A { void f(A... a,",
                22,
                "varargs parameter must be the last parameter",
            ),
            ("interface I permits", 12, "invalid permits clause (...)"),
            ("enum E<T>", 7, "enums cannot be generic"),
            (
                "interface I { {",
                14,
                "initializers not allowed in interfaces",
            ),
            (
                "record R() { {",
                13,
                "instance initializers not allowed in records",
            ),
            (
                "record R() { R throws",
                15,
                "invalid compact constructor in record R (...)",
            ),
            (
                "class A { void f() { if (x) int y;",
                32,
                "variable declaration not allowed here",
            ),
            (
                "class A { void f() { if (x) class B { }",
                28,
                "class, interface or enum declaration not allowed here",
            ),
            (
                "class A { void f() { sealed class B",
                21,
                "sealed or non-sealed local classes are not allowed",
            ),
            (
                "class A { void f() { try { }",
                21,
                "'try' without 'catch', 'finally' or resource declarations",
            ),
            (
                "class A { void f() { switch (x) { case 1 -> ;",
                44,
                "unexpected statement in case, expected is an expression, a block or a throw statement",
            ),
            ("class A { void f() { a", 21, "not a statement"),
            (
                "class A { void f() { for (a :",
                26,
                "bad initializer for for-loop",
            ),
            (
                "class A { void f() { try (a()",
                27,
                "the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable",
            ),
            (
                "class A { void f() { x = yield(1)",
                25,
                "invalid use of a restricted identifier 'yield' (...)",
            ),
            (
                "class A { void f() { x = o instanceof final R(int a)",
                38,
                "modifier final not allowed here",
            ),
            (
                "class A { void f() { x = o instanceof a.@A R(int a)",
                40,
                "annotations not allowed on record patterns",
            ),
            (
                "class A { Object o = (int a, b) ->",
                21,
                "invalid lambda parameter declaration (...)",
            ),
            (
                "class A { Object o = (var[] a) ->",
                28,
                "'var' is not allowed as an element type of an array",
            ),
            (
                "class A { int x = 99999999999",
                18,
                "integer number too large",
            ),
            ("class A { int _;", 14, "underscore not allowed here"),
            (
                "package a; int x;",
                0,
                "compact source file should not have package declaration",
            ),
            ("module a { requires static static", 27, "repeated modifier"),
            ("public public", 7, "repeated modifier"),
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
