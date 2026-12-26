pub mod identifier;
mod identifier_table;
pub mod literal;
pub mod scan;
pub mod token;
pub mod unicode_escapes;

use token::{LexError, LexErrorKind, Token};
use unicode_escapes::{Malformed, Translated};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lexed {
    pub tokens: Vec<Token>,
    pub text: Translated,
}

pub fn scan(source: &str) -> Result<Lexed, LexError> {
    match unicode_escapes::translate(source) {
        Ok(text) => match tokens(&text) {
            Ok(tokens) => Ok(Lexed { tokens, text }),
            Err((error, _)) => Err(error),
        },
        Err(Malformed { before, offset }) => Err(match tokens(&before) {
            Err((error, read)) if read < before.text.len() => error,
            Ok(_) | Err(_) => LexError {
                kind: LexErrorKind::IllegalUnicodeEscape,
                offset,
            },
        }),
    }
}

fn tokens(text: &Translated) -> Result<Vec<Token>, (LexError, usize)> {
    let mut tokens = Vec::with_capacity(text.text.len() / 4);
    let mut index = 0;
    while let Some(first) = text.text[index..].chars().next() {
        let (kind, end) = scan::next_token(&text.text, index, first).map_err(
            |scan::Fault { kind, at, read }| {
                let offset = text.offset(at);
                (LexError { kind, offset }, read)
            },
        )?;
        tokens.push(Token {
            kind,
            start: text.offset(index),
            end: text.offset(end),
        });
        index = end;
    }
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::token::{Keyword, LexErrorKind, Punct, TokenKind};
    use super::*;

    #[test]
    fn when_scan_with_one_token_then_returns_its_kind_over_the_whole_source() {
        let cases = [
            (" \t\u{c}", TokenKind::Whitespace),
            ("\n", TokenKind::Newline),
            ("\r\n", TokenKind::Newline),
            ("\r", TokenKind::Newline),
            ("// line", TokenKind::LineComment),
            ("/* block */", TokenKind::BlockComment),
            ("/**/", TokenKind::BlockComment),
            ("/** doc */", TokenKind::JavadocComment),
            ("/***/", TokenKind::JavadocComment),
            ("/* a * b / c */", TokenKind::BlockComment),
            ("/* é **/", TokenKind::BlockComment),
            ("// é", TokenKind::LineComment),
            ("\"é\\n😀\"", TokenKind::StringLiteral),
            ("\"\"\"\n é \"\"\"", TokenKind::TextBlock),
            ("é𝑥名é1", TokenKind::Identifier),
            ("'\\u00e9'", TokenKind::CharLiteral),
            ("'\\uD800'", TokenKind::CharLiteral),
            ("\\u002f\\u002a é \\u002a\\u002f", TokenKind::BlockComment),
            ("\\u0022\\u005c\\u0022\\u0022", TokenKind::StringLiteral),
            ("cl\\u0061ss", TokenKind::Keyword(Keyword::Class)),
            ("\\u003e\\u003e=", TokenKind::Punct(Punct::GtGtEq)),
            ("name$_1", TokenKind::Identifier),
            ("var", TokenKind::Identifier),
            ("record", TokenKind::Identifier),
            ("yield", TokenKind::Identifier),
            ("_x", TokenKind::Identifier),
            ("名前", TokenKind::Identifier),
            ("αβγ", TokenKind::Identifier),
            ("€uro", TokenKind::Identifier),
            ("e\u{301}", TokenKind::Identifier),
            ("a\u{200b}b", TokenKind::Identifier),
            ("x\u{7f}", TokenKind::Identifier),
            ("𝑥", TokenKind::Identifier),
            ("class", TokenKind::Keyword(Keyword::Class)),
            ("_", TokenKind::Keyword(Keyword::Underscore)),
            ("true", TokenKind::True),
            ("false", TokenKind::False),
            ("null", TokenKind::Null),
            ("0", TokenKind::IntegerLiteral),
            ("1_000L", TokenKind::IntegerLiteral),
            ("0x1F_ffl", TokenKind::IntegerLiteral),
            ("0b10_1", TokenKind::IntegerLiteral),
            ("0_7", TokenKind::IntegerLiteral),
            ("1.5", TokenKind::FloatingLiteral),
            ("1.", TokenKind::FloatingLiteral),
            (".5e-3", TokenKind::FloatingLiteral),
            ("1e+10d", TokenKind::FloatingLiteral),
            ("3f", TokenKind::FloatingLiteral),
            ("0x1.8p1", TokenKind::FloatingLiteral),
            ("0x.8P-2f", TokenKind::FloatingLiteral),
            ("'a'", TokenKind::CharLiteral),
            ("'\\n'", TokenKind::CharLiteral),
            ("'\\377'", TokenKind::CharLiteral),
            ("'\\7'", TokenKind::CharLiteral),
            ("'\\47'", TokenKind::CharLiteral),
            ("'é'", TokenKind::CharLiteral),
            ("'\\u0041'", TokenKind::CharLiteral),
            ("\"s \\\" \\t \\0 \\12 \\s\"", TokenKind::StringLiteral),
            (
                "\"\"\"\n  text \"\" \\\"\"\" \\\n  \"\"\"",
                TokenKind::TextBlock,
            ),
            ("\"\"\"  \r\n  text\r\n\"\"\"", TokenKind::TextBlock),
            ("\"\"\"\r  a \\\r\"\"\"", TokenKind::TextBlock),
            ("\"\"\"\r\n  a \\\r\n\"\"\"", TokenKind::TextBlock),
            (">>>=", TokenKind::Punct(Punct::GtGtGtEq)),
            ("->", TokenKind::Punct(Punct::Arrow)),
            ("::", TokenKind::Punct(Punct::ColonColon)),
            ("...", TokenKind::Punct(Punct::Ellipsis)),
            ("@", TokenKind::Punct(Punct::At)),
            ("/", TokenKind::Punct(Punct::Slash)),
            ("/=", TokenKind::Punct(Punct::SlashEq)),
            ("\u{1a}", TokenKind::Whitespace),
        ];
        for (source, kind) in cases {
            let tokens = scan(source).map(|lexed| lexed.tokens);

            assert_eq!(
                tokens,
                Ok(vec![Token {
                    kind,
                    start: 0,
                    end: source.len()
                }]),
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_scan_with_each_keyword_or_punct_then_returns_its_kind() {
        let cases = [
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
            ("(", TokenKind::Punct(Punct::LParen)),
            (")", TokenKind::Punct(Punct::RParen)),
            ("{", TokenKind::Punct(Punct::LBrace)),
            ("}", TokenKind::Punct(Punct::RBrace)),
            ("[", TokenKind::Punct(Punct::LBracket)),
            ("]", TokenKind::Punct(Punct::RBracket)),
            (";", TokenKind::Punct(Punct::Semicolon)),
            (",", TokenKind::Punct(Punct::Comma)),
            (".", TokenKind::Punct(Punct::Dot)),
            ("...", TokenKind::Punct(Punct::Ellipsis)),
            ("@", TokenKind::Punct(Punct::At)),
            ("::", TokenKind::Punct(Punct::ColonColon)),
            ("=", TokenKind::Punct(Punct::Assign)),
            (">", TokenKind::Punct(Punct::Gt)),
            ("<", TokenKind::Punct(Punct::Lt)),
            ("!", TokenKind::Punct(Punct::Bang)),
            ("~", TokenKind::Punct(Punct::Tilde)),
            ("?", TokenKind::Punct(Punct::Question)),
            (":", TokenKind::Punct(Punct::Colon)),
            ("->", TokenKind::Punct(Punct::Arrow)),
            ("==", TokenKind::Punct(Punct::EqEq)),
            (">=", TokenKind::Punct(Punct::GtEq)),
            ("<=", TokenKind::Punct(Punct::LtEq)),
            ("!=", TokenKind::Punct(Punct::BangEq)),
            ("&&", TokenKind::Punct(Punct::AmpAmp)),
            ("||", TokenKind::Punct(Punct::PipePipe)),
            ("++", TokenKind::Punct(Punct::PlusPlus)),
            ("--", TokenKind::Punct(Punct::MinusMinus)),
            ("+", TokenKind::Punct(Punct::Plus)),
            ("-", TokenKind::Punct(Punct::Minus)),
            ("*", TokenKind::Punct(Punct::Star)),
            ("/", TokenKind::Punct(Punct::Slash)),
            ("&", TokenKind::Punct(Punct::Amp)),
            ("|", TokenKind::Punct(Punct::Pipe)),
            ("^", TokenKind::Punct(Punct::Caret)),
            ("%", TokenKind::Punct(Punct::Percent)),
            ("<<", TokenKind::Punct(Punct::LtLt)),
            (">>", TokenKind::Punct(Punct::GtGt)),
            (">>>", TokenKind::Punct(Punct::GtGtGt)),
            ("+=", TokenKind::Punct(Punct::PlusEq)),
            ("-=", TokenKind::Punct(Punct::MinusEq)),
            ("*=", TokenKind::Punct(Punct::StarEq)),
            ("/=", TokenKind::Punct(Punct::SlashEq)),
            ("&=", TokenKind::Punct(Punct::AmpEq)),
            ("|=", TokenKind::Punct(Punct::PipeEq)),
            ("^=", TokenKind::Punct(Punct::CaretEq)),
            ("%=", TokenKind::Punct(Punct::PercentEq)),
            ("<<=", TokenKind::Punct(Punct::LtLtEq)),
            (">>=", TokenKind::Punct(Punct::GtGtEq)),
            (">>>=", TokenKind::Punct(Punct::GtGtGtEq)),
        ];
        for (source, kind) in cases {
            let tokens = scan(source).map(|lexed| lexed.tokens);

            assert_eq!(
                tokens,
                Ok(vec![Token {
                    kind,
                    start: 0,
                    end: source.len()
                }]),
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_scan_with_any_source_then_returns_tokens_that_tile_it() {
        let sources = [
            "package a.b;\n\nimport java.util.*;\r\n",
            "class A<T extends List<List<String>>> { int x = a >> 2 >>> b; }",
            "/** doc */ @Override public void f() { return; } // end",
            "var s = \"\"\"\n    hi\n    \"\"\";\nchar c = '\\'';",
            "x->x::y; a ? b : c; i++ + --j; a.b.c(1.0f, 0x1p3, 'q');",
            "\\u0063lass \\u0041 {}",
            "switch (o) { case Integer i when i > 0 -> yield i; default -> {} }",
        ];
        for source in sources {
            let tokens = scan(source).map(|lexed| lexed.tokens).unwrap_or_default();

            let joined: String = tokens.iter().map(|t| &source[t.start..t.end]).collect();
            let contiguous = tokens.windows(2).all(|w| w[0].end == w[1].start);
            assert_eq!((joined.as_str(), contiguous), (source, true), "{source:?}");
        }
    }

    #[test]
    fn when_scan_with_an_empty_source_then_returns_no_token() {
        let source = "";

        let tokens = scan(source).map(|lexed| lexed.tokens);

        assert_eq!(tokens, Ok(Vec::new()));
    }

    #[test]
    fn when_scan_with_non_ascii_text_then_returns_tokens_at_byte_offsets() {
        let source = "é='ü';//é\n";

        let tokens = scan(source)
            .map(|lexed| lexed.tokens)
            .unwrap_or_default()
            .iter()
            .map(|t| (t.kind, t.start, t.end))
            .collect::<Vec<_>>();

        assert_eq!(
            tokens,
            [
                (TokenKind::Identifier, 0, 2),
                (TokenKind::Punct(Punct::Assign), 2, 3),
                (TokenKind::CharLiteral, 3, 7),
                (TokenKind::Punct(Punct::Semicolon), 7, 8),
                (TokenKind::LineComment, 8, 12),
                (TokenKind::Newline, 12, 13),
            ]
        );
    }

    #[test]
    fn when_scan_with_shift_like_brackets_then_returns_greedy_puncts() {
        let source = "a>>=b>>c>=d";

        let kinds: Vec<TokenKind> = scan(source)
            .map(|lexed| lexed.tokens)
            .unwrap_or_default()
            .iter()
            .map(|t| t.kind)
            .collect();

        assert_eq!(
            kinds,
            [
                TokenKind::Identifier,
                TokenKind::Punct(Punct::GtGtEq),
                TokenKind::Identifier,
                TokenKind::Punct(Punct::GtGt),
                TokenKind::Identifier,
                TokenKind::Punct(Punct::GtEq),
                TokenKind::Identifier,
            ]
        );
    }

    #[test]
    fn when_scan_with_unicode_escapes_then_returns_tokens_over_the_escaped_source() {
        let source = "\\u0069nt x\\u003b";

        let tokens = scan(source).map(|lexed| lexed.tokens);

        assert_eq!(
            tokens,
            Ok(vec![
                Token {
                    kind: TokenKind::Keyword(Keyword::Int),
                    start: 0,
                    end: 8
                },
                Token {
                    kind: TokenKind::Whitespace,
                    start: 8,
                    end: 9
                },
                Token {
                    kind: TokenKind::Identifier,
                    start: 9,
                    end: 10
                },
                Token {
                    kind: TokenKind::Punct(Punct::Semicolon),
                    start: 10,
                    end: 16
                },
            ])
        );
    }

    #[test]
    fn when_scan_with_a_lexical_error_then_returns_its_kind_and_offset() {
        let cases = [
            ("a /* open", LexErrorKind::UnterminatedComment, 2),
            ("/*/", LexErrorKind::UnterminatedComment, 0),
            ("/* a *", LexErrorKind::UnterminatedComment, 0),
            ("é /* a * /", LexErrorKind::UnterminatedComment, 3),
            ("x\\u000a\"", LexErrorKind::UnterminatedString, 7),
            ("x = \"open", LexErrorKind::UnterminatedString, 4),
            ("\"line\nbreak\"", LexErrorKind::UnterminatedString, 0),
            ("\"line\rbreak\"", LexErrorKind::UnterminatedString, 0),
            ("é 'éé'", LexErrorKind::UnterminatedChar, 3),
            ("'a", LexErrorKind::UnterminatedChar, 0),
            ("'ab'", LexErrorKind::UnterminatedChar, 0),
            ("'", LexErrorKind::UnterminatedChar, 0),
            ("''", LexErrorKind::EmptyChar, 0),
            ("x '\n'", LexErrorKind::LineEndInChar, 2),
            ("'\r'", LexErrorKind::LineEndInChar, 0),
            ("x '😀'", LexErrorKind::SurrogatePairInChar, 2),
            ("'\\uD83D\\uDE00'", LexErrorKind::SurrogatePairInChar, 0),
            ("x = \"é\\q\"", LexErrorKind::IllegalEscape, 8),
            ("\"\\", LexErrorKind::IllegalEscape, 2),
            ("\"\\8\"", LexErrorKind::IllegalEscape, 2),
            ("'\\q'", LexErrorKind::IllegalEscape, 2),
            ("'\\\n'", LexErrorKind::IllegalEscape, 2),
            ("\"\\\n\"", LexErrorKind::IllegalEscape, 2),
            ("\"\\u005cq\"", LexErrorKind::IllegalEscape, 7),
            ("\"\"\"\n \\x\"\"\"", LexErrorKind::IllegalEscape, 6),
            ("\"\"\"\nopen", LexErrorKind::UnterminatedTextBlock, 0),
            ("x \"\"\"\nopen", LexErrorKind::UnterminatedTextBlock, 2),
            ("x \"\"\"", LexErrorKind::IllegalTextBlockOpen, 5),
            ("\"\"\" x\"\"\"", LexErrorKind::IllegalTextBlockOpen, 4),
            (
                "\"\"\" \t\u{c}\u{a0}\n\"\"\"",
                LexErrorKind::IllegalTextBlockOpen,
                6,
            ),
            ("1_", LexErrorKind::IllegalUnderscore, 1),
            ("1_000_ + 2", LexErrorKind::IllegalUnderscore, 5),
            ("1__0__", LexErrorKind::IllegalUnderscore, 5),
            ("0_", LexErrorKind::IllegalUnderscore, 1),
            ("0__;", LexErrorKind::IllegalUnderscore, 1),
            ("0_x1", LexErrorKind::IllegalUnderscore, 1),
            ("0_.5", LexErrorKind::IllegalUnderscore, 1),
            ("0__1__", LexErrorKind::IllegalUnderscore, 5),
            ("00_", LexErrorKind::IllegalUnderscore, 2),
            ("1\\u005f;", LexErrorKind::IllegalUnderscore, 1),
            ("0x_1", LexErrorKind::IllegalUnderscore, 2),
            ("0x__", LexErrorKind::IllegalUnderscore, 2),
            ("0b_1", LexErrorKind::IllegalUnderscore, 2),
            ("0b1_", LexErrorKind::IllegalUnderscore, 3),
            ("0x1_", LexErrorKind::IllegalUnderscore, 3),
            ("1_.0", LexErrorKind::IllegalUnderscore, 1),
            ("1._0", LexErrorKind::IllegalUnderscore, 2),
            ("1.0_f", LexErrorKind::IllegalUnderscore, 3),
            ("1_L", LexErrorKind::IllegalUnderscore, 1),
            ("1e_5", LexErrorKind::IllegalUnderscore, 2),
            ("1e+_5", LexErrorKind::IllegalUnderscore, 3),
            ("1e5_", LexErrorKind::IllegalUnderscore, 3),
            (".5_", LexErrorKind::IllegalUnderscore, 2),
            ("0x_1p1", LexErrorKind::IllegalUnderscore, 2),
            ("0x1_.8p1", LexErrorKind::IllegalUnderscore, 3),
            ("0x1._8p1", LexErrorKind::IllegalUnderscore, 4),
            ("0x1.8_p1", LexErrorKind::IllegalUnderscore, 5),
            ("0x1p_1", LexErrorKind::IllegalUnderscore, 4),
            ("0x1p1_", LexErrorKind::IllegalUnderscore, 5),
            ("x 1e", LexErrorKind::MalformedFloat, 2),
            ("1e+", LexErrorKind::MalformedFloat, 0),
            ("1e-x", LexErrorKind::MalformedFloat, 0),
            ("1.e", LexErrorKind::MalformedFloat, 0),
            (".5E", LexErrorKind::MalformedFloat, 0),
            ("0_1e", LexErrorKind::MalformedFloat, 0),
            ("x 0x1.8", LexErrorKind::MalformedFloat, 2),
            ("0x1.", LexErrorKind::MalformedFloat, 0),
            ("0x.8", LexErrorKind::MalformedFloat, 0),
            ("0x1p", LexErrorKind::MalformedFloat, 0),
            ("0x1P+", LexErrorKind::MalformedFloat, 0),
            ("0x1.8f", LexErrorKind::MalformedFloat, 0),
            ("x 0x", LexErrorKind::HexWithoutDigits, 2),
            ("0X;", LexErrorKind::HexWithoutDigits, 0),
            ("0xL", LexErrorKind::HexWithoutDigits, 0),
            ("0xp1", LexErrorKind::HexWithoutDigits, 0),
            ("0x.", LexErrorKind::HexWithoutDigits, 0),
            ("0x.p1", LexErrorKind::HexWithoutDigits, 0),
            ("x 0b", LexErrorKind::BinaryWithoutDigits, 2),
            ("0B;", LexErrorKind::BinaryWithoutDigits, 0),
            ("0bL", LexErrorKind::BinaryWithoutDigits, 0),
            ("a # b", LexErrorKind::IllegalCharacter('#'), 2),
            ("•", LexErrorKind::IllegalCharacter('•'), 0),
            ("a → b", LexErrorKind::IllegalCharacter('→'), 2),
            ("\u{301}a", LexErrorKind::IllegalCharacter('\u{301}'), 0),
            ("\u{3000}", LexErrorKind::IllegalCharacter('\u{3000}'), 0),
            ("é\\u0041 \\u0023", LexErrorKind::IllegalCharacter('#'), 9),
            ("\\u12", LexErrorKind::IllegalUnicodeEscape, 4),
            ("\\u0041 \\u00", LexErrorKind::IllegalUnicodeEscape, 11),
            ("'a\\u12'", LexErrorKind::IllegalUnicodeEscape, 6),
        ];
        for (source, kind, offset) in cases {
            let error = scan(source).map(|lexed| lexed.tokens).err();

            assert_eq!(error, Some(LexError { kind, offset }), "{source:?}");
        }
    }

    #[test]
    fn when_scan_with_two_lexical_errors_then_returns_the_one_the_reader_comes_to_first() {
        let cases = [
            ("#\\u12", LexErrorKind::IllegalCharacter('#'), 0),
            ("1_ \\u12", LexErrorKind::IllegalUnderscore, 1),
            ("\\u0041 1_ \\u12", LexErrorKind::IllegalUnderscore, 8),
            ("1_\\u12", LexErrorKind::IllegalUnicodeEscape, 6),
            ("0_\\u12", LexErrorKind::IllegalUnicodeEscape, 6),
            ("0_x\\u12", LexErrorKind::IllegalUnderscore, 1),
            ("1e\\u12", LexErrorKind::IllegalUnicodeEscape, 6),
            ("0x\\u12", LexErrorKind::IllegalUnicodeEscape, 6),
            ("0x.\\u12", LexErrorKind::IllegalUnicodeEscape, 7),
            ("0x1.\\u12", LexErrorKind::IllegalUnicodeEscape, 8),
            ("0xg\\u12", LexErrorKind::HexWithoutDigits, 0),
            ("0x.g\\u12", LexErrorKind::HexWithoutDigits, 0),
            ("0x1.g\\u12", LexErrorKind::MalformedFloat, 0),
            ("0b\\u12", LexErrorKind::IllegalUnicodeEscape, 6),
            ("0bx\\u12", LexErrorKind::BinaryWithoutDigits, 0),
            ("1ex\\u12", LexErrorKind::MalformedFloat, 0),
            ("0x_\\u12", LexErrorKind::IllegalUnderscore, 2),
            ("''\\u12", LexErrorKind::IllegalUnicodeEscape, 6),
            ("'' \\u12", LexErrorKind::EmptyChar, 0),
            ("'\n\\u12", LexErrorKind::LineEndInChar, 0),
            ("'😀\\u12", LexErrorKind::SurrogatePairInChar, 0),
            ("'ab\\u12'", LexErrorKind::UnterminatedChar, 0),
            ("\"a\n\\u12", LexErrorKind::UnterminatedString, 0),
            ("\"a\\u12\n", LexErrorKind::IllegalUnicodeEscape, 6),
            ("\"\\q\\u12\"", LexErrorKind::IllegalEscape, 2),
            ("\"a\\u12\\q\"", LexErrorKind::IllegalUnicodeEscape, 6),
            ("\"\"\" x\\u12", LexErrorKind::IllegalTextBlockOpen, 4),
            ("\"\"\" \\u12", LexErrorKind::IllegalUnicodeEscape, 8),
            ("\"\"\"\n\\u12", LexErrorKind::IllegalUnicodeEscape, 8),
            ("/* \\u12", LexErrorKind::IllegalUnicodeEscape, 7),
            ("1_ + 0x", LexErrorKind::IllegalUnderscore, 1),
            ("0x + 1_", LexErrorKind::HexWithoutDigits, 0),
        ];
        for (source, kind, offset) in cases {
            let error = scan(source).map(|lexed| lexed.tokens).err();

            assert_eq!(error, Some(LexError { kind, offset }), "{source:?}");
        }
    }

    #[test]
    fn when_scan_with_a_number_then_returns_its_kind_up_to_its_suffix() {
        let cases = [
            ("0_7;", TokenKind::IntegerLiteral, 3),
            ("0_0;", TokenKind::IntegerLiteral, 3),
            ("0_9;", TokenKind::IntegerLiteral, 3),
            ("0__1_2L;", TokenKind::IntegerLiteral, 7),
            ("0b1_0l;", TokenKind::IntegerLiteral, 6),
            ("0b12;", TokenKind::IntegerLiteral, 4),
            ("0b9L;", TokenKind::IntegerLiteral, 4),
            ("0b1f;", TokenKind::IntegerLiteral, 3),
            ("0b1.0;", TokenKind::IntegerLiteral, 3),
            ("0b1e1;", TokenKind::IntegerLiteral, 3),
            ("0xAfL;", TokenKind::IntegerLiteral, 5),
            ("0x1_f;", TokenKind::IntegerLiteral, 5),
            ("08;", TokenKind::IntegerLiteral, 2),
            ("1lL;", TokenKind::IntegerLiteral, 2),
            ("0_1.5;", TokenKind::FloatingLiteral, 5),
            ("08.5;", TokenKind::FloatingLiteral, 4),
            ("1f_;", TokenKind::FloatingLiteral, 2),
            ("1F;", TokenKind::FloatingLiteral, 2),
            ("1d;", TokenKind::FloatingLiteral, 2),
            ("1D;", TokenKind::FloatingLiteral, 2),
            ("0x1.fp1;", TokenKind::FloatingLiteral, 7),
            ("1.D;", TokenKind::FloatingLiteral, 3),
            ("1.0L;", TokenKind::FloatingLiteral, 3),
            (".5e-1_0F;", TokenKind::FloatingLiteral, 8),
            ("1E5d;", TokenKind::FloatingLiteral, 4),
            ("0x1p1L;", TokenKind::FloatingLiteral, 5),
            ("0x.8p+1f;", TokenKind::FloatingLiteral, 8),
            ("0x1.P0D;", TokenKind::FloatingLiteral, 7),
        ];
        for (source, kind, end) in cases {
            let first = scan(source).map(|lexed| lexed.tokens.first().copied());

            assert_eq!(
                first,
                Ok(Some(Token {
                    kind,
                    start: 0,
                    end
                })),
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_display_with_each_error_kind_then_returns_javac_like_message() {
        let cases = [
            (LexErrorKind::UnterminatedComment, "unclosed comment"),
            (LexErrorKind::UnterminatedString, "unclosed string literal"),
            (LexErrorKind::UnterminatedChar, "unclosed character literal"),
            (LexErrorKind::UnterminatedTextBlock, "unclosed text block"),
            (LexErrorKind::EmptyChar, "empty character literal"),
            (LexErrorKind::IllegalEscape, "illegal escape character"),
            (LexErrorKind::IllegalUnicodeEscape, "illegal unicode escape"),
            (
                LexErrorKind::IllegalTextBlockOpen,
                "illegal text block open delimiter sequence, missing line terminator",
            ),
            (
                LexErrorKind::IllegalCharacter('#'),
                "illegal character: '#'",
            ),
            (
                LexErrorKind::IllegalCharacter('!'),
                "illegal character: '!'",
            ),
            (
                LexErrorKind::IllegalCharacter('~'),
                "illegal character: '~'",
            ),
            (
                LexErrorKind::IllegalCharacter('\u{7f}'),
                "illegal character: '\\u007f'",
            ),
            (
                LexErrorKind::IllegalCharacter('\u{1}'),
                "illegal character: '\\u0001'",
            ),
            (
                LexErrorKind::IllegalCharacter('\u{2192}'),
                "illegal character: '\\u2192'",
            ),
            (
                LexErrorKind::IllegalCharacter('\u{1f600}'),
                "illegal character: '\\ud83d\\ude00'",
            ),
            (LexErrorKind::IllegalUnderscore, "illegal underscore"),
            (
                LexErrorKind::LineEndInChar,
                "illegal line end in character literal",
            ),
            (
                LexErrorKind::SurrogatePairInChar,
                "character literal contains more than one UTF-16 code unit",
            ),
            (
                LexErrorKind::MalformedFloat,
                "malformed floating-point literal",
            ),
            (
                LexErrorKind::HexWithoutDigits,
                "hexadecimal numbers must contain at least one hexadecimal digit",
            ),
            (
                LexErrorKind::BinaryWithoutDigits,
                "binary numbers must contain at least one binary digit",
            ),
        ];
        for (kind, message) in cases {
            let shown = kind.to_string();

            assert_eq!(shown, message);
        }
    }
}
