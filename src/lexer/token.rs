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

    pub fn word(text: &str) -> TokenKind {
        match text {
            "abstract" => TokenKind::Keyword(Keyword::Abstract),
            "assert" => TokenKind::Keyword(Keyword::Assert),
            "boolean" => TokenKind::Keyword(Keyword::Boolean),
            "break" => TokenKind::Keyword(Keyword::Break),
            "byte" => TokenKind::Keyword(Keyword::Byte),
            "case" => TokenKind::Keyword(Keyword::Case),
            "catch" => TokenKind::Keyword(Keyword::Catch),
            "char" => TokenKind::Keyword(Keyword::Char),
            "class" => TokenKind::Keyword(Keyword::Class),
            "const" => TokenKind::Keyword(Keyword::Const),
            "continue" => TokenKind::Keyword(Keyword::Continue),
            "default" => TokenKind::Keyword(Keyword::Default),
            "do" => TokenKind::Keyword(Keyword::Do),
            "double" => TokenKind::Keyword(Keyword::Double),
            "else" => TokenKind::Keyword(Keyword::Else),
            "enum" => TokenKind::Keyword(Keyword::Enum),
            "extends" => TokenKind::Keyword(Keyword::Extends),
            "final" => TokenKind::Keyword(Keyword::Final),
            "finally" => TokenKind::Keyword(Keyword::Finally),
            "float" => TokenKind::Keyword(Keyword::Float),
            "for" => TokenKind::Keyword(Keyword::For),
            "goto" => TokenKind::Keyword(Keyword::Goto),
            "if" => TokenKind::Keyword(Keyword::If),
            "implements" => TokenKind::Keyword(Keyword::Implements),
            "import" => TokenKind::Keyword(Keyword::Import),
            "instanceof" => TokenKind::Keyword(Keyword::Instanceof),
            "int" => TokenKind::Keyword(Keyword::Int),
            "interface" => TokenKind::Keyword(Keyword::Interface),
            "long" => TokenKind::Keyword(Keyword::Long),
            "native" => TokenKind::Keyword(Keyword::Native),
            "new" => TokenKind::Keyword(Keyword::New),
            "package" => TokenKind::Keyword(Keyword::Package),
            "private" => TokenKind::Keyword(Keyword::Private),
            "protected" => TokenKind::Keyword(Keyword::Protected),
            "public" => TokenKind::Keyword(Keyword::Public),
            "return" => TokenKind::Keyword(Keyword::Return),
            "short" => TokenKind::Keyword(Keyword::Short),
            "static" => TokenKind::Keyword(Keyword::Static),
            "strictfp" => TokenKind::Keyword(Keyword::Strictfp),
            "super" => TokenKind::Keyword(Keyword::Super),
            "switch" => TokenKind::Keyword(Keyword::Switch),
            "synchronized" => TokenKind::Keyword(Keyword::Synchronized),
            "this" => TokenKind::Keyword(Keyword::This),
            "throw" => TokenKind::Keyword(Keyword::Throw),
            "throws" => TokenKind::Keyword(Keyword::Throws),
            "transient" => TokenKind::Keyword(Keyword::Transient),
            "try" => TokenKind::Keyword(Keyword::Try),
            "void" => TokenKind::Keyword(Keyword::Void),
            "volatile" => TokenKind::Keyword(Keyword::Volatile),
            "while" => TokenKind::Keyword(Keyword::While),
            "_" => TokenKind::Keyword(Keyword::Underscore),
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            "null" => TokenKind::Null,
            _ => TokenKind::Identifier,
        }
    }
}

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

impl Punct {
    pub fn leading(bytes: &[u8]) -> Option<(Punct, usize)> {
        match bytes {
            [b'>', b'>', b'>', b'=', ..] => Some((Punct::GtGtGtEq, 4)),
            [b'<', b'<', b'=', ..] => Some((Punct::LtLtEq, 3)),
            [b'>', b'>', b'=', ..] => Some((Punct::GtGtEq, 3)),
            [b'>', b'>', b'>', ..] => Some((Punct::GtGtGt, 3)),
            [b'.', b'.', b'.', ..] => Some((Punct::Ellipsis, 3)),
            [b'-', b'>', ..] => Some((Punct::Arrow, 2)),
            [b':', b':', ..] => Some((Punct::ColonColon, 2)),
            [b'=', b'=', ..] => Some((Punct::EqEq, 2)),
            [b'>', b'=', ..] => Some((Punct::GtEq, 2)),
            [b'<', b'=', ..] => Some((Punct::LtEq, 2)),
            [b'!', b'=', ..] => Some((Punct::BangEq, 2)),
            [b'&', b'&', ..] => Some((Punct::AmpAmp, 2)),
            [b'|', b'|', ..] => Some((Punct::PipePipe, 2)),
            [b'+', b'+', ..] => Some((Punct::PlusPlus, 2)),
            [b'-', b'-', ..] => Some((Punct::MinusMinus, 2)),
            [b'+', b'=', ..] => Some((Punct::PlusEq, 2)),
            [b'-', b'=', ..] => Some((Punct::MinusEq, 2)),
            [b'*', b'=', ..] => Some((Punct::StarEq, 2)),
            [b'/', b'=', ..] => Some((Punct::SlashEq, 2)),
            [b'&', b'=', ..] => Some((Punct::AmpEq, 2)),
            [b'|', b'=', ..] => Some((Punct::PipeEq, 2)),
            [b'^', b'=', ..] => Some((Punct::CaretEq, 2)),
            [b'%', b'=', ..] => Some((Punct::PercentEq, 2)),
            [b'<', b'<', ..] => Some((Punct::LtLt, 2)),
            [b'>', b'>', ..] => Some((Punct::GtGt, 2)),
            [b'(', ..] => Some((Punct::LParen, 1)),
            [b')', ..] => Some((Punct::RParen, 1)),
            [b'{', ..] => Some((Punct::LBrace, 1)),
            [b'}', ..] => Some((Punct::RBrace, 1)),
            [b'[', ..] => Some((Punct::LBracket, 1)),
            [b']', ..] => Some((Punct::RBracket, 1)),
            [b';', ..] => Some((Punct::Semicolon, 1)),
            [b',', ..] => Some((Punct::Comma, 1)),
            [b'.', ..] => Some((Punct::Dot, 1)),
            [b'@', ..] => Some((Punct::At, 1)),
            [b'=', ..] => Some((Punct::Assign, 1)),
            [b'>', ..] => Some((Punct::Gt, 1)),
            [b'<', ..] => Some((Punct::Lt, 1)),
            [b'!', ..] => Some((Punct::Bang, 1)),
            [b'~', ..] => Some((Punct::Tilde, 1)),
            [b'?', ..] => Some((Punct::Question, 1)),
            [b':', ..] => Some((Punct::Colon, 1)),
            [b'+', ..] => Some((Punct::Plus, 1)),
            [b'-', ..] => Some((Punct::Minus, 1)),
            [b'*', ..] => Some((Punct::Star, 1)),
            [b'/', ..] => Some((Punct::Slash, 1)),
            [b'&', ..] => Some((Punct::Amp, 1)),
            [b'|', ..] => Some((Punct::Pipe, 1)),
            [b'^', ..] => Some((Punct::Caret, 1)),
            [b'%', ..] => Some((Punct::Percent, 1)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LexErrorKind {
    UnterminatedComment,
    UnterminatedString,
    UnterminatedChar,
    UnterminatedTextBlock,
    EmptyChar,
    LineEndInChar,
    SurrogatePairInChar,
    IllegalEscape,
    IllegalUnicodeEscape,
    IllegalTextBlockOpen,
    IllegalCharacter(char),
    IllegalUnderscore,
    MalformedFloat,
    HexWithoutDigits,
    BinaryWithoutDigits,
}

impl std::fmt::Display for LexErrorKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message: std::borrow::Cow<str> = match self {
            LexErrorKind::IllegalCharacter(illegal) => {
                let spelled: String = match illegal {
                    '!'..='~' => illegal.to_string(),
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
            LexErrorKind::LineEndInChar => "illegal line end in character literal".into(),
            LexErrorKind::SurrogatePairInChar => {
                "character literal contains more than one UTF-16 code unit".into()
            }
            LexErrorKind::IllegalEscape => "illegal escape character".into(),
            LexErrorKind::IllegalUnicodeEscape => "illegal unicode escape".into(),
            LexErrorKind::IllegalTextBlockOpen => {
                "illegal text block open delimiter sequence, missing line terminator".into()
            }
            LexErrorKind::IllegalUnderscore => "illegal underscore".into(),
            LexErrorKind::MalformedFloat => "malformed floating-point literal".into(),
            LexErrorKind::HexWithoutDigits => {
                "hexadecimal numbers must contain at least one hexadecimal digit".into()
            }
            LexErrorKind::BinaryWithoutDigits => {
                "binary numbers must contain at least one binary digit".into()
            }
        };
        f.write_str(&message)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LexError {
    pub kind: LexErrorKind,
    pub offset: usize,
}
