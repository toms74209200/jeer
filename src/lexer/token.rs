#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Whitespace,
    Newline,
    LineComment,
    BlockComment,
    JavadocComment,
    Identifier,
    Keyword(Keyword),
    True,
    False,
    Null,
    IntegerLiteral,
    FloatingLiteral,
    CharLiteral,
    StringLiteral,
    TextBlock,
    Punct(Punct),
    Eof,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyword {
    Abstract,
    Assert,
    Boolean,
    Break,
    Byte,
    Case,
    Catch,
    Char,
    Class,
    Const,
    Continue,
    Default,
    Do,
    Double,
    Else,
    Enum,
    Extends,
    Final,
    Finally,
    Float,
    For,
    Goto,
    If,
    Implements,
    Import,
    Instanceof,
    Int,
    Interface,
    Long,
    Native,
    New,
    Package,
    Private,
    Protected,
    Public,
    Return,
    Short,
    Static,
    Strictfp,
    Super,
    Switch,
    Synchronized,
    This,
    Throw,
    Throws,
    Transient,
    Try,
    Void,
    Volatile,
    While,
    Underscore,
}

pub enum TokenClass {
    Trivia,
    Significant,
}

impl TokenKind {
    pub fn class(self) -> TokenClass {
        match self {
            TokenKind::Whitespace
            | TokenKind::Newline
            | TokenKind::LineComment
            | TokenKind::BlockComment
            | TokenKind::JavadocComment => TokenClass::Trivia,
            TokenKind::Identifier
            | TokenKind::Keyword(_)
            | TokenKind::True
            | TokenKind::False
            | TokenKind::Null
            | TokenKind::IntegerLiteral
            | TokenKind::FloatingLiteral
            | TokenKind::CharLiteral
            | TokenKind::StringLiteral
            | TokenKind::TextBlock
            | TokenKind::Punct(_)
            | TokenKind::Eof => TokenClass::Significant,
        }
    }
}

pub const WORDS: [(&str, TokenKind); 54] = [
    ("abstract", TokenKind::Keyword(Keyword::Abstract)),
    ("assert", TokenKind::Keyword(Keyword::Assert)),
    ("boolean", TokenKind::Keyword(Keyword::Boolean)),
    ("break", TokenKind::Keyword(Keyword::Break)),
    ("byte", TokenKind::Keyword(Keyword::Byte)),
    ("case", TokenKind::Keyword(Keyword::Case)),
    ("catch", TokenKind::Keyword(Keyword::Catch)),
    ("char", TokenKind::Keyword(Keyword::Char)),
    ("class", TokenKind::Keyword(Keyword::Class)),
    ("const", TokenKind::Keyword(Keyword::Const)),
    ("continue", TokenKind::Keyword(Keyword::Continue)),
    ("default", TokenKind::Keyword(Keyword::Default)),
    ("do", TokenKind::Keyword(Keyword::Do)),
    ("double", TokenKind::Keyword(Keyword::Double)),
    ("else", TokenKind::Keyword(Keyword::Else)),
    ("enum", TokenKind::Keyword(Keyword::Enum)),
    ("extends", TokenKind::Keyword(Keyword::Extends)),
    ("final", TokenKind::Keyword(Keyword::Final)),
    ("finally", TokenKind::Keyword(Keyword::Finally)),
    ("float", TokenKind::Keyword(Keyword::Float)),
    ("for", TokenKind::Keyword(Keyword::For)),
    ("goto", TokenKind::Keyword(Keyword::Goto)),
    ("if", TokenKind::Keyword(Keyword::If)),
    ("implements", TokenKind::Keyword(Keyword::Implements)),
    ("import", TokenKind::Keyword(Keyword::Import)),
    ("instanceof", TokenKind::Keyword(Keyword::Instanceof)),
    ("int", TokenKind::Keyword(Keyword::Int)),
    ("interface", TokenKind::Keyword(Keyword::Interface)),
    ("long", TokenKind::Keyword(Keyword::Long)),
    ("native", TokenKind::Keyword(Keyword::Native)),
    ("new", TokenKind::Keyword(Keyword::New)),
    ("package", TokenKind::Keyword(Keyword::Package)),
    ("private", TokenKind::Keyword(Keyword::Private)),
    ("protected", TokenKind::Keyword(Keyword::Protected)),
    ("public", TokenKind::Keyword(Keyword::Public)),
    ("return", TokenKind::Keyword(Keyword::Return)),
    ("short", TokenKind::Keyword(Keyword::Short)),
    ("static", TokenKind::Keyword(Keyword::Static)),
    ("strictfp", TokenKind::Keyword(Keyword::Strictfp)),
    ("super", TokenKind::Keyword(Keyword::Super)),
    ("switch", TokenKind::Keyword(Keyword::Switch)),
    ("synchronized", TokenKind::Keyword(Keyword::Synchronized)),
    ("this", TokenKind::Keyword(Keyword::This)),
    ("throw", TokenKind::Keyword(Keyword::Throw)),
    ("throws", TokenKind::Keyword(Keyword::Throws)),
    ("transient", TokenKind::Keyword(Keyword::Transient)),
    ("try", TokenKind::Keyword(Keyword::Try)),
    ("void", TokenKind::Keyword(Keyword::Void)),
    ("volatile", TokenKind::Keyword(Keyword::Volatile)),
    ("while", TokenKind::Keyword(Keyword::While)),
    ("_", TokenKind::Keyword(Keyword::Underscore)),
    ("true", TokenKind::True),
    ("false", TokenKind::False),
    ("null", TokenKind::Null),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Punct {
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Semicolon,
    Comma,
    Dot,
    Ellipsis,
    At,
    ColonColon,
    Assign,
    Gt,
    Lt,
    Bang,
    Tilde,
    Question,
    Colon,
    Arrow,
    EqEq,
    GtEq,
    LtEq,
    BangEq,
    AmpAmp,
    PipePipe,
    PlusPlus,
    MinusMinus,
    Plus,
    Minus,
    Star,
    Slash,
    Amp,
    Pipe,
    Caret,
    Percent,
    LtLt,
    GtGt,
    GtGtGt,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    AmpEq,
    PipeEq,
    CaretEq,
    PercentEq,
    LtLtEq,
    GtGtEq,
    GtGtGtEq,
}

pub const PUNCTS: [(&str, Punct); 50] = [
    (">>>=", Punct::GtGtGtEq),
    ("<<=", Punct::LtLtEq),
    (">>=", Punct::GtGtEq),
    (">>>", Punct::GtGtGt),
    ("...", Punct::Ellipsis),
    ("->", Punct::Arrow),
    ("::", Punct::ColonColon),
    ("==", Punct::EqEq),
    (">=", Punct::GtEq),
    ("<=", Punct::LtEq),
    ("!=", Punct::BangEq),
    ("&&", Punct::AmpAmp),
    ("||", Punct::PipePipe),
    ("++", Punct::PlusPlus),
    ("--", Punct::MinusMinus),
    ("+=", Punct::PlusEq),
    ("-=", Punct::MinusEq),
    ("*=", Punct::StarEq),
    ("/=", Punct::SlashEq),
    ("&=", Punct::AmpEq),
    ("|=", Punct::PipeEq),
    ("^=", Punct::CaretEq),
    ("%=", Punct::PercentEq),
    ("<<", Punct::LtLt),
    (">>", Punct::GtGt),
    ("(", Punct::LParen),
    (")", Punct::RParen),
    ("{", Punct::LBrace),
    ("}", Punct::RBrace),
    ("[", Punct::LBracket),
    ("]", Punct::RBracket),
    (";", Punct::Semicolon),
    (",", Punct::Comma),
    (".", Punct::Dot),
    ("@", Punct::At),
    ("=", Punct::Assign),
    (">", Punct::Gt),
    ("<", Punct::Lt),
    ("!", Punct::Bang),
    ("~", Punct::Tilde),
    ("?", Punct::Question),
    (":", Punct::Colon),
    ("+", Punct::Plus),
    ("-", Punct::Minus),
    ("*", Punct::Star),
    ("/", Punct::Slash),
    ("&", Punct::Amp),
    ("|", Punct::Pipe),
    ("^", Punct::Caret),
    ("%", Punct::Percent),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LexErrorKind {
    UnterminatedComment,
    UnterminatedString,
    UnterminatedChar,
    UnterminatedTextBlock,
    EmptyChar,
    IllegalEscape,
    IllegalUnicodeEscape,
    IllegalTextBlockOpen,
    IllegalCharacter(char),
    IllegalUnderscore,
    MalformedNumber,
}

impl std::fmt::Display for LexErrorKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message: std::borrow::Cow<str> = match self {
            LexErrorKind::IllegalCharacter(illegal) => {
                let spelled: String = match illegal {
                    ' '..='~' => illegal.to_string(),
                    _ => illegal
                        .encode_utf16(&mut [0; 2])
                        .iter()
                        .map(|unit| format!("\\u{unit:04x}"))
                        .collect(),
                };
                format!("illegal character: '{spelled}'").into()
            }
            LexErrorKind::UnterminatedComment => "unclosed comment".into(),
            LexErrorKind::UnterminatedString => "unclosed string literal".into(),
            LexErrorKind::UnterminatedChar => "unclosed character literal".into(),
            LexErrorKind::UnterminatedTextBlock => "unclosed text block".into(),
            LexErrorKind::EmptyChar => "empty character literal".into(),
            LexErrorKind::IllegalEscape => "illegal escape character".into(),
            LexErrorKind::IllegalUnicodeEscape => "illegal unicode escape".into(),
            LexErrorKind::IllegalTextBlockOpen => {
                "illegal text block open delimiter sequence, missing line terminator".into()
            }
            LexErrorKind::IllegalUnderscore => "illegal underscore".into(),
            LexErrorKind::MalformedNumber => "malformed number".into(),
        };
        f.write_str(&message)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LexError {
    pub kind: LexErrorKind,
    pub offset: usize,
}
