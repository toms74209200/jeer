use super::width::{Extent, extent};
use crate::lexer::token::{Keyword, Token as LexToken, TokenKind};
use crate::lexer::unicode_escapes;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tok<'s> {
    pub text: &'s str,
    pub position: usize,
    pub column: usize,
    pub kind: TokKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokKind {
    Token(usize, Option<Keyword>),
    Space,
    Newline,
    Comment(CommentKind, usize),
    UnreadComment(CommentKind),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token<'s> {
    pub before: Vec<Tok<'s>>,
    pub tok: Tok<'s>,
    pub index: usize,
    pub after: Vec<Tok<'s>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input<'s> {
    pub toks: Vec<Tok<'s>>,
    pub tokens: Vec<Token<'s>>,
    pub eof: Token<'s>,
    pub line_ranges: Vec<Option<(usize, usize)>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentKind {
    Line,
    MarkdownDoc,
    Block,
    Doc,
}

impl Tok<'_> {
    pub fn index(&self) -> Option<usize> {
        match self.kind {
            TokKind::Token(index, _) | TokKind::Comment(_, index) => Some(index),
            TokKind::Space | TokKind::Newline | TokKind::UnreadComment(_) => None,
        }
    }

    pub fn comment(&self) -> Option<CommentKind> {
        match self.kind {
            TokKind::Comment(kind, _) | TokKind::UnreadComment(kind) => Some(kind),
            TokKind::Token(..) | TokKind::Space | TokKind::Newline => None,
        }
    }
}

impl<'s> Token<'s> {
    pub fn first(&self) -> (usize, &Tok<'s>) {
        match self
            .before
            .iter()
            .find_map(|tok| tok.index().map(|index| (index, tok)))
        {
            Some(first) => first,
            None => (self.index, &self.tok),
        }
    }

    pub fn last(&self) -> (usize, &Tok<'s>) {
        match self
            .after
            .iter()
            .rev()
            .find_map(|tok| tok.index().map(|index| (index, tok)))
        {
            Some(last) => last,
            None => (self.index, &self.tok),
        }
    }
}

impl<'s> Input<'s> {
    pub fn pieces(&self, token: &LexToken) -> (&Token<'s>, &[Token<'s>]) {
        let from = self
            .tokens
            .partition_point(|piece| piece.tok.position < token.start);
        let to = self
            .tokens
            .partition_point(|piece| piece.tok.position < token.end);
        let first = self.tokens.get(from).unwrap_or(&self.eof);
        (first, &self.tokens[(from + 1).min(to)..to])
    }

    pub fn covering(&self, position: usize) -> Option<&Token<'s>> {
        let (started, later) = self.tokens.split_at(
            self.tokens
                .partition_point(|token| token.tok.position <= position),
        );
        started
            .last()
            .filter(|token| {
                let (_, last) = token.last();
                last.position + last.text.len() > position
            })
            .or(later
                .first()
                .filter(|token| token.first().1.position <= position))
    }
}

#[derive(Clone, Copy)]
enum Piece {
    Token,
    Space,
    Newline,
    Comment(CommentKind),
    Unread(CommentKind),
}

#[derive(Clone, Copy)]
enum Pieces {
    Whole(Piece),
    Joined(usize),
    Characters,
}

fn comment_kind(text: &str) -> Option<CommentKind> {
    let doc = |slashes: &str, not_doc: &str| {
        text.starts_with(slashes)
            && !text.starts_with(not_doc)
            && text.encode_utf16().nth(4).is_some()
    };
    match (text.starts_with("//"), text.starts_with("/*")) {
        (true, _) if doc("///", "////") => Some(CommentKind::MarkdownDoc),
        (true, _) => Some(CommentKind::Line),
        (_, true) if doc("/**", "/***") => Some(CommentKind::Doc),
        (_, true) => Some(CommentKind::Block),
        (false, false) => None,
    }
}

fn markdown_lines(text: &str, tokens: &[LexToken]) -> Vec<LexToken> {
    let markdown = |token: &LexToken| {
        let comment = &text[token.start..token.end];
        token.kind == TokenKind::LineComment
            && (comment.starts_with("///")
                || (comment.bytes().take(3).any(|byte| byte == b'\\')
                    && unicode_escapes::translate(comment).is_ok_and(|translated| {
                        translated.decoded(0, comment.len()).starts_with("///")
                    })))
    };
    let mut merged: Vec<LexToken> = Vec::new();
    for token in tokens {
        let keep = match (token.kind, merged.as_slice()) {
            (TokenKind::LineComment, [.., comment, newline, space])
                if markdown(comment)
                    && newline.kind == TokenKind::Newline
                    && space.kind == TokenKind::Whitespace =>
            {
                Some(merged.len() - 2)
            }
            (TokenKind::LineComment, [.., comment, newline])
                if markdown(comment) && newline.kind == TokenKind::Newline =>
            {
                Some(merged.len() - 1)
            }
            (_, _) => None,
        };
        match keep.filter(|_| markdown(token)) {
            Some(keep) => {
                merged.truncate(keep);
                merged
                    .last_mut()
                    .into_iter()
                    .for_each(|comment| comment.end = token.end);
            }
            None => merged.push(*token),
        }
    }
    merged
}

pub fn toks<'s>(text: &'s str, tokens: &[LexToken]) -> (Vec<Tok<'s>>, Tok<'s>, usize) {
    let tokens = &markdown_lines(text, tokens);
    let mut toks: Vec<Tok> = Vec::with_capacity(tokens.len());
    let mut numbered = 0;
    let mut column = 0;
    for (index, token) in tokens.iter().enumerate() {
        let original = &text[token.start..token.end];
        let escaped = original.starts_with('\\');
        let pieces = match (escaped, token.kind) {
            (_, TokenKind::StringLiteral | TokenKind::TextBlock) => Pieces::Whole(Piece::Token),
            (_, TokenKind::Whitespace | TokenKind::Newline) => {
                let earlier = tokens[..index].last().map(|earlier| earlier.kind);
                let gap = match earlier {
                    Some(TokenKind::Whitespace | TokenKind::Newline | TokenKind::Eof) => {
                        toks.last().map(|tok| (tok.kind, tok.position))
                    }
                    Some(_) | None => None,
                };
                match (gap, escaped, token.kind) {
                    (Some((TokKind::Token(..), _)), _, _) | (None, true, _) => Pieces::Characters,
                    (_, false, TokenKind::Newline) => Pieces::Whole(Piece::Newline),
                    (Some((TokKind::Space, start)), _, _) => {
                        toks.pop();
                        Pieces::Joined(start)
                    }
                    (_, _, _) => {
                        Pieces::Whole(comment_kind(original).map_or(Piece::Space, Piece::Unread))
                    }
                }
            }
            (true, _) | (false, TokenKind::Punct(_) | TokenKind::Eof) => Pieces::Characters,
            (
                false,
                TokenKind::LineComment | TokenKind::BlockComment | TokenKind::JavadocComment,
            ) => match comment_kind(original) {
                Some(kind) => Pieces::Whole(Piece::Comment(kind)),
                None => Pieces::Characters,
            },
            (false, TokenKind::CharLiteral) => Pieces::Whole(Piece::Token),
            (
                false,
                TokenKind::Identifier
                | TokenKind::Keyword(_)
                | TokenKind::True
                | TokenKind::False
                | TokenKind::Null
                | TokenKind::IntegerLiteral
                | TokenKind::FloatingLiteral,
            ) => match original.chars().next() {
                Some(first) if u32::from(first) <= 0xFFFF => Pieces::Whole(Piece::Token),
                Some(_) | None => Pieces::Characters,
            },
        };
        let keyword = match (pieces, token.kind) {
            (Pieces::Whole(_), TokenKind::Keyword(keyword)) => Some(keyword),
            (_, _) => None,
        };
        let width = extent(original);
        let mut push = |piece_text: &'s str, position: usize, piece: Piece| {
            let kind = match piece {
                Piece::Token => TokKind::Token(numbered, keyword),
                Piece::Comment(comment) => TokKind::Comment(comment, numbered),
                Piece::Unread(comment) => TokKind::UnreadComment(comment),
                Piece::Space => TokKind::Space,
                Piece::Newline => TokKind::Newline,
            };
            if let Piece::Token | Piece::Comment(_) = piece {
                numbered += 1;
            }
            toks.push(Tok {
                text: piece_text,
                position,
                column,
                kind,
            });
            column = match width {
                Extent::Lines { last, .. } => last,
                Extent::Line(width) => column + width,
            };
        };
        match pieces {
            Pieces::Whole(piece) => push(original, token.start, piece),
            Pieces::Joined(start) => push(&text[start..token.end], start, Piece::Space),
            Pieces::Characters => {
                for (offset, c) in original.char_indices() {
                    let unit = match c.len_utf16() {
                        1 => &original[offset..offset + c.len_utf8()],
                        _ => "?",
                    };
                    (0..c.len_utf16()).for_each(|_| push(unit, token.start + offset, Piece::Token));
                }
            }
        }
    }
    let eof = Tok {
        text: "",
        position: text.len(),
        column,
        kind: TokKind::Token(numbered, None),
    };
    (toks, eof, numbered)
}

pub fn build<'s>(text: &'s str, tokens: &[LexToken]) -> Input<'s> {
    let param_comment = |text: &str| {
        text.strip_prefix("/*")
            .and_then(|t| t.strip_suffix("*/"))
            .and_then(|inner| {
                inner
                    .trim_end_matches([' ', '\t', '\n', '\u{b}', '\u{c}', '\r'])
                    .strip_suffix('=')
            })
            .is_some_and(|before| {
                !before.is_empty()
                    && before.chars().all(|c| {
                        c.is_ascii_alphanumeric()
                            || matches!(c, '_' | '-' | ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
                    })
            })
    };
    let (toks, eof, eof_index) = toks(text, tokens);

    let line_count = match (text.is_empty(), text.ends_with('\n')) {
        (true, _) => 0,
        (false, true) => text.matches('\n').count(),
        (false, false) => text.matches('\n').count() + 1,
    };
    let mut line_ranges: Vec<Option<(usize, usize)>> = vec![None; line_count];
    let mut line = 0;
    for tok in toks.iter().chain([&eof]) {
        let first = line;
        line += tok.text.bytes().filter(|&byte| byte == b'\n').count();
        if let Some(index) = tok.index() {
            if line_ranges.len() <= line {
                line_ranges.resize(line + 1, None);
            }
            for slot in line_ranges.iter_mut().take(line + 1).skip(first) {
                *slot = Some(match *slot {
                    Some((low, high)) => (low.min(index), high.max(index + 1)),
                    None => (index, index + 1),
                });
            }
        }
    }

    let numbered_tok = |tok: &Tok| match tok.kind {
        TokKind::Token(index, _) => Some(index),
        TokKind::Space | TokKind::Newline | TokKind::Comment(..) | TokKind::UnreadComment(_) => {
            None
        }
    };
    let mut built = Vec::new();
    let mut before: Vec<Tok> = Vec::new();
    let mut k = 0;
    'outermost: while k < toks.len() {
        while let Some(tok) = toks.get(k).filter(|tok| numbered_tok(tok).is_none()) {
            let param = param_comment(tok.text);
            before.push(*tok);
            k += 1;
            if param {
                while toks.get(k).is_some_and(|tok| tok.kind == TokKind::Newline) {
                    k += 1;
                }
            }
        }
        let Some((tok, index)) = toks
            .get(k)
            .and_then(|tok| numbered_tok(tok).map(|index| (*tok, index)))
        else {
            break;
        };
        k += 1;
        let mut after = Vec::new();
        while let Some(next) = toks.get(k).filter(|tok| numbered_tok(tok).is_none()) {
            let stops = matches!(
                (next.kind, tok.text),
                (
                    TokKind::Comment(CommentKind::Block | CommentKind::Doc, _),
                    "(" | "<" | "."
                ) | (
                    TokKind::Comment(CommentKind::Doc | CommentKind::MarkdownDoc, _),
                    ";"
                )
            );
            if stops {
                break;
            }
            if param_comment(next.text) {
                built.push(Token {
                    before: std::mem::take(&mut before),
                    tok,
                    index,
                    after: std::mem::take(&mut after),
                });
                before.push(*next);
                k += 1;
                while toks.get(k).is_some_and(|tok| tok.kind == TokKind::Newline) {
                    k += 1;
                }
                continue 'outermost;
            }
            after.push(*next);
            k += 1;
            if let Extent::Lines { .. } = extent(next.text) {
                break;
            }
        }
        built.push(Token {
            before: std::mem::take(&mut before),
            tok,
            index,
            after,
        });
    }
    Input {
        toks,
        tokens: built,
        eof: Token {
            before,
            tok: eof,
            index: eof_index,
            after: Vec::new(),
        },
        line_ranges,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer;

    type Expected<'s> = (&'s [&'s str], &'s str, &'s [&'s str]);

    #[test]
    fn when_build_with_comments_and_split_tokens_then_returns_tokens_as_java_input_does() {
        let cases: [(&str, &[Expected]); 10] = [
            (
                "a /* c */ b",
                &[
                    (&[], "a", &[" ", "/* c */", " "]),
                    (&[], "b", &[]),
                    (&[], "", &[]),
                ],
            ),
            (
                "f(/* c */x)",
                &[
                    (&[], "f", &[]),
                    (&[], "(", &[]),
                    (&["/* c */"], "x", &[]),
                    (&[], ")", &[]),
                    (&[], "", &[]),
                ],
            ),
            (
                "a;/** d */\nb",
                &[
                    (&[], "a", &[]),
                    (&[], ";", &[]),
                    (&["/** d */", "\n"], "b", &[]),
                    (&[], "", &[]),
                ],
            ),
            (
                "f(/* x= */\n1)",
                &[
                    (&[], "f", &[]),
                    (&[], "(", &[]),
                    (&["/* x= */"], "1", &[]),
                    (&[], ")", &[]),
                    (&[], "", &[]),
                ],
            ),
            (
                "a /* y= */\nb",
                &[
                    (&[], "a", &[" "]),
                    (&["/* y= */"], "b", &[]),
                    (&[], "", &[]),
                ],
            ),
            (
                "a // c\nb",
                &[
                    (&[], "a", &[" ", "// c", "\n"]),
                    (&[], "b", &[]),
                    (&[], "", &[]),
                ],
            ),
            (
                "\\u0061b",
                &[
                    (&[], "\\", &[]),
                    (&[], "u", &[]),
                    (&[], "0", &[]),
                    (&[], "0", &[]),
                    (&[], "6", &[]),
                    (&[], "1", &[]),
                    (&[], "b", &[]),
                    (&[], "", &[]),
                ],
            ),
            (
                "a>>=b",
                &[
                    (&[], "a", &[]),
                    (&[], ">", &[]),
                    (&[], ">", &[]),
                    (&[], "=", &[]),
                    (&[], "b", &[]),
                    (&[], "", &[]),
                ],
            ),
            (
                "\u{1d465}",
                &[(&[], "?", &[]), (&[], "?", &[]), (&[], "", &[])],
            ),
            (
                "\u{1d465}\u{e9}",
                &[
                    (&[], "?", &[]),
                    (&[], "?", &[]),
                    (&[], "\u{e9}", &[]),
                    (&[], "", &[]),
                ],
            ),
        ];
        for (source, expected) in cases {
            let tokens = lexer::scan(source)
                .map(|lexed| lexed.tokens)
                .unwrap_or_default();

            let input = build(source, &tokens);

            let texts = |toks: &[Tok]| -> Vec<String> {
                toks.iter().map(|tok| tok.text.to_owned()).collect()
            };
            let actual: Vec<(Vec<String>, String, Vec<String>)> = input
                .tokens
                .iter()
                .chain([&input.eof])
                .map(|token| {
                    (
                        texts(&token.before),
                        token.tok.text.to_owned(),
                        texts(&token.after),
                    )
                })
                .collect();
            let expected: Vec<(Vec<String>, String, Vec<String>)> = expected
                .iter()
                .map(|(before, tok, after)| {
                    (
                        before.iter().map(|s| (*s).to_owned()).collect(),
                        (*tok).to_owned(),
                        after.iter().map(|s| (*s).to_owned()).collect(),
                    )
                })
                .collect();
            assert_eq!(actual, expected, "{source:?}");
        }
    }

    #[test]
    fn when_toks_with_text_between_tokens_then_returns_its_lines_or_its_characters_as_java_input_does()
     {
        let token = |index| TokKind::Token(index, None);
        let unread = |kind| TokKind::UnreadComment(kind);
        let space = TokKind::Space;
        let newline = TokKind::Newline;
        let cases = [
            (
                "a \\u0020 \\u000a b",
                vec![
                    ("a", token(0)),
                    (" \\u0020 \\u000a ", space),
                    ("b", token(1)),
                ],
            ),
            (
                "a\n\n\\u000a \n b",
                vec![
                    ("a", token(0)),
                    ("\n", newline),
                    ("\n", newline),
                    ("\\u000a ", space),
                    ("\n", newline),
                    (" ", space),
                    ("b", token(1)),
                ],
            ),
            (
                "a \r\n\r\r\n",
                vec![
                    ("a", token(0)),
                    (" ", space),
                    ("\r\n", newline),
                    ("\r", newline),
                    ("\r\n", newline),
                ],
            ),
            (
                "1\u{1a} ;\n//",
                vec![
                    ("1", token(0)),
                    ("\u{1a}", token(1)),
                    (" ", token(2)),
                    (";", token(3)),
                    ("\n", token(4)),
                    ("/", token(5)),
                    ("/", token(6)),
                ],
            ),
            (
                "// c\n\u{1a}\n//\n// d\n///\n/// d\n////d",
                vec![
                    ("// c", TokKind::Comment(CommentKind::Line, 0)),
                    ("\n", newline),
                    ("\u{1a}", space),
                    ("\n", newline),
                    ("//", unread(CommentKind::Line)),
                    ("\n", newline),
                    ("// d", unread(CommentKind::Line)),
                    ("\n", newline),
                    ("///", unread(CommentKind::Line)),
                    ("\n", newline),
                    ("/// d", unread(CommentKind::MarkdownDoc)),
                    ("\n", newline),
                    ("////d", unread(CommentKind::Line)),
                ],
            ),
            (
                "a \u{1a}\n/*\n/**/\n/**\u{e9}\n/***/\n/** d\n /** d\n/",
                vec![
                    ("a", token(0)),
                    (" \u{1a}", space),
                    ("\n", newline),
                    ("/*", unread(CommentKind::Block)),
                    ("\n", newline),
                    ("/**/", unread(CommentKind::Block)),
                    ("\n", newline),
                    ("/**\u{e9}", unread(CommentKind::Block)),
                    ("\n", newline),
                    ("/***/", unread(CommentKind::Block)),
                    ("\n", newline),
                    ("/** d", unread(CommentKind::Doc)),
                    ("\n", newline),
                    (" /** d", space),
                    ("\n", newline),
                    ("/", space),
                ],
            ),
            (
                "/// a\n/\\u002f/ b\n//\\u002fc",
                vec![(
                    "/// a\n/\\u002f/ b\n//\\u002fc",
                    TokKind::Comment(CommentKind::MarkdownDoc, 0),
                )],
            ),
            (
                "/// a\n//\\u002e",
                vec![
                    ("/// a", TokKind::Comment(CommentKind::MarkdownDoc, 0)),
                    ("\n", newline),
                    ("//\\u002e", TokKind::Comment(CommentKind::Line, 1)),
                ],
            ),
        ];
        for (source, expected) in cases {
            let tokens = lexer::scan(source)
                .map(|lexed| lexed.tokens)
                .unwrap_or_default();

            let (toks, _, _) = toks(source, &tokens);

            let actual: Vec<(&str, TokKind)> =
                toks.iter().map(|tok| (tok.text, tok.kind)).collect();
            assert_eq!(actual, expected, "{source:?}");
        }
    }

    #[test]
    fn when_toks_with_whitespace_between_tokens_then_returns_the_column_of_the_later_one() {
        let cases = [
            ("ab  c", Some(4)),
            ("ab\n   c", Some(3)),
            ("ab\n\n c", Some(1)),
            ("ab \\u000a c", Some(10)),
            ("ab\n \\u000a c", Some(8)),
        ];
        for (source, expected) in cases {
            let tokens = lexer::scan(source)
                .map(|lexed| lexed.tokens)
                .unwrap_or_default();

            let (toks, _, _) = toks(source, &tokens);

            assert_eq!(toks.last().map(|tok| tok.column), expected, "{source:?}");
        }
    }

    #[test]
    fn when_pieces_with_a_lexer_token_then_returns_the_input_tokens_it_is_split_into() {
        let cases: [(&str, usize, usize, &[&str]); 5] = [
            ("a /* c */ b // d", 10, 11, &["b"]),
            ("a == b", 2, 4, &["=", "="]),
            ("\\u0061 b", 0, 6, &["\\", "u", "0", "0", "6", "1"]),
            ("a ->", 2, 4, &["-", ">"]),
            ("a /* c */", 9, 9, &[""]),
        ];
        for (source, start, end, expected) in cases {
            let tokens = lexer::scan(source)
                .map(|lexed| lexed.tokens)
                .unwrap_or_default();
            let input = build(source, &tokens);
            let token = LexToken {
                kind: TokenKind::Identifier,
                start,
                end,
            };

            let (first, rest) = input.pieces(&token);

            let pieces: Vec<&str> = std::iter::once(first)
                .chain(rest)
                .map(|piece| piece.tok.text)
                .collect();
            assert_eq!(pieces, expected, "{source:?}");
        }
    }

    #[test]
    fn when_covering_with_a_position_then_returns_the_token_whose_text_or_comments_are_there() {
        let cases = [
            ("a comma at the position", "{1,}", 2, Some(",")),
            ("a comment after the element", "{1 /* c */ ,}", 2, Some("1")),
            ("a comment of the comma", "{1/* x= */ ,}", 2, Some(",")),
            ("a space before the comma", "{1 ,}", 2, None),
            (
                "a space before the comment of the comma",
                "{1 /* x= */ ,}",
                2,
                None,
            ),
            (
                "a newline before the comment of the comma",
                "{1\n/* c */ ,}",
                2,
                None,
            ),
            (
                "a space after the comment of the element",
                "{1 /* c */ ,}",
                10,
                None,
            ),
            ("a position after the last token", "{1,}", 4, None),
        ];
        for (name, source, position, expected) in cases {
            let tokens = lexer::scan(source)
                .map(|lexed| lexed.tokens)
                .unwrap_or_default();
            let input = build(source, &tokens);

            let covering = input.covering(position).map(|token| token.tok.text);

            assert_eq!(covering, expected, "{name}");
        }
    }

    #[test]
    fn when_build_with_lines_then_returns_the_token_range_of_each_line() {
        let cases = [
            (
                "a\n\nb\n",
                vec![Some((0, 1)), None, Some((1, 2)), Some((2, 3))],
            ),
            ("/* a\nb */ c", vec![Some((0, 1)), Some((0, 3))]),
            ("", vec![Some((0, 1))]),
        ];
        for (source, expected) in cases {
            let tokens = lexer::scan(source)
                .map(|lexed| lexed.tokens)
                .unwrap_or_default();

            let input = build(source, &tokens);

            assert_eq!(input.line_ranges, expected, "{source:?}");
        }
    }

    #[test]
    fn when_first_and_last_with_comments_around_a_token_then_returns_its_outermost_numbered_toks() {
        let cases = [
            ("a b", (0, "a"), (0, "a")),
            ("/* c */ a // d\nb", (0, "/* c */"), (2, "// d")),
            ("a /* c */ b", (0, "a"), (1, "/* c */")),
        ];
        for (source, first, last) in cases {
            let tokens = lexer::scan(source)
                .map(|lexed| lexed.tokens)
                .unwrap_or_default();
            let input = build(source, &tokens);

            let ends = input.tokens.first().map(|token| {
                let (first_index, first_tok) = token.first();
                let (last_index, last_tok) = token.last();
                ((first_index, first_tok.text), (last_index, last_tok.text))
            });

            assert_eq!(ends, Some((first, last)), "{source:?}");
        }
    }
}
