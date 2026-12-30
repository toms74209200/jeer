mod annotations;
mod arrays;
pub(super) mod declarations;
pub(super) mod declared;
mod ends;
mod expressions;
mod lambdas;
mod operators;
mod patterns;
mod primaries;
mod selectors;
mod statements;
pub(super) mod types;

use super::builder::{Builder, Op, Unformatted, rejected};
use super::doc::{BreakMode, Indent};
use super::escapes;
use crate::lexer::token::{Token, TokenKind};

pub(super) const TEXT_BLOCK_DELIMITER: &str = "\"\"\"";

const ZERO: Indent = Indent::Const(0);
const PLUS_TWO: Indent = Indent::Const(2);
const PLUS_FOUR: Indent = Indent::Const(4);
const MINUS_TWO: Indent = Indent::Const(-2);
const MINUS_FOUR: Indent = Indent::Const(-4);

const OPEN_ZERO: Op<'static> = Op::Open(ZERO);
const OPEN_PLUS_TWO: Op<'static> = Op::Open(PLUS_TWO);
const OPEN_PLUS_FOUR: Op<'static> = Op::Open(PLUS_FOUR);
const CLOSE: Op<'static> = Op::Close;
const SPACE: Op<'static> = Op::Space;
const BREAK: Op<'static> = Op::Break {
    mode: BreakMode::Unified,
    flat: "",
    plus_indent: ZERO,
    tag: None,
};
const SPACE_BREAK: Op<'static> = Op::Break {
    mode: BreakMode::Unified,
    flat: " ",
    plus_indent: ZERO,
    tag: None,
};
const FILL: Op<'static> = Op::Break {
    mode: BreakMode::Fill,
    flat: "",
    plus_indent: ZERO,
    tag: None,
};
const FILL_SPACE: Op<'static> = Op::Break {
    mode: BreakMode::Fill,
    flat: " ",
    plus_indent: ZERO,
    tag: None,
};
const FORCED: Op<'static> = Op::Break {
    mode: BreakMode::Forced,
    flat: "",
    plus_indent: ZERO,
    tag: None,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Enclosing {
    Declaration,
    Expression,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    Vertical,
    Horizontal,
}

pub struct Visitor<'a> {
    pub builder: Builder<'a>,
    pub source: &'a str,
    pub decoded: &'a crate::lexer::unicode_escapes::Translated,
    pub hug_points: std::collections::HashMap<usize, super::doc::HugPoint>,
    pub not_huggable: std::collections::HashSet<usize>,
    pub type_annotations: std::collections::HashSet<String>,
    pub markdown_positions: std::collections::HashMap<usize, Result<Marked, Thrown>>,
    pub enclosing: Enclosing,
    pub utf16: &'a super::utf16::Utf16<'a>,
}

pub enum Thrown {
    Unclosed(String),
    WithoutSlashes(String),
    Unverified,
    PastEnd,
    Unconsumed(String),
}

impl From<&Thrown> for Unformatted {
    fn from(thrown: &Thrown) -> Self {
        let message = match thrown {
            Thrown::Unclosed(line) => format!("Missing */: {line} (...)"),
            Thrown::WithoutSlashes(line) => format!("Line does not contain ///: {line} (...)"),
            Thrown::Unverified => "com.google.common.base.VerifyException (...)".to_owned(),
            Thrown::PastEnd => "start (...)".to_owned(),
            Thrown::Unconsumed(line) => format!("Did not consume markdown token: {line} (...)"),
        };
        Unformatted::RejectedAt(crate::pipeline::Located {
            line_column: None,
            message,
        })
    }
}

pub enum Marked {
    LineComment,
    Javadoc {
        text: String,
        positions: super::javadoc::markdown::Positions,
    },
    Unsupported,
}

impl<'a> Visitor<'a> {
    fn mark(&mut self) -> Result<(), Unformatted> {
        match self.enclosing {
            Enclosing::Declaration => self.builder.add(Op::Mark),
            Enclosing::Expression => Ok(()),
        }
    }

    fn in_expression(
        &mut self,
        visit: impl FnOnce(&mut Self) -> Result<(), Unformatted>,
    ) -> Result<(), Unformatted> {
        let enclosing = std::mem::replace(&mut self.enclosing, Enclosing::Expression);
        let visited = visit(self);
        self.enclosing = enclosing;
        visited
    }

    fn token(
        &mut self,
        token: &Token,
        comments_indent: Indent,
        trailing: Option<Indent>,
    ) -> Result<(), Unformatted> {
        let text = &self.source[token.start..token.end];
        match token.kind {
            TokenKind::Punct(_) => {
                let decoded = escapes::decoded(text, token.start, self.decoded);
                for (at, c) in decoded.char_indices() {
                    self.builder.add(Op::Token {
                        text: &decoded[at..at + c.len_utf8()],
                        comments_indent: comments_indent.clone(),
                        trailing: trailing.clone(),
                    })?;
                }
                Ok(())
            }
            TokenKind::Identifier | TokenKind::Keyword(_) => self.builder.add(Op::Token {
                text: &escapes::name(text, token.start, self.decoded),
                comments_indent,
                trailing,
            }),
            TokenKind::TextBlock if text.starts_with(TEXT_BLOCK_DELIMITER) => {
                let java = |c: char| {
                    (c.is_whitespace()
                        && !matches!(c, '\u{85}' | '\u{a0}' | '\u{2007}' | '\u{202f}'))
                        || ('\u{1c}'..='\u{1f}').contains(&c)
                };
                let initial: Vec<&str> = text.lines().collect();
                let body = &initial[1..];
                let blank = |line: &&str| line.chars().all(java);
                let leading = |line: &&str| line.chars().take_while(|c| java(*c)).count();
                let outdent = body
                    .iter()
                    .filter(|line| !blank(line))
                    .map(leading)
                    .fold(usize::MAX, usize::min);
                let stripped: Vec<String> = body
                    .iter()
                    .map(|line| match blank(line) {
                        true => String::new(),
                        false => line
                            .chars()
                            .skip(outdent)
                            .collect::<String>()
                            .trim_end_matches(java)
                            .to_owned(),
                    })
                    .collect();
                let Some((last, inner)) = stripped.split_last() else {
                    return Err(rejected(
                        self.builder.input_position,
                        "java.util.NoSuchElementException (...)".to_owned(),
                    ));
                };
                let source_last = initial[initial.len() - 1].trim_end_matches(java);
                if source_last.chars().count() == last.chars().count() {
                    self.builder.add(Op::Break {
                        mode: BreakMode::Unified,
                        flat: "",
                        plus_indent: Indent::Const(i32::MIN),
                        tag: None,
                    })?;
                }
                let without =
                    last[..last.len() - TEXT_BLOCK_DELIMITER.len()].trim_end_matches(java);
                let lines = std::iter::once(initial[0].trim_end_matches(java).to_owned())
                    .chain(inner.iter().cloned())
                    .chain((!without.is_empty()).then(|| format!("{without}\\")))
                    .chain(std::iter::once(TEXT_BLOCK_DELIMITER.to_owned()))
                    .collect();
                self.builder.add(Op::Lines { text, lines })
            }
            TokenKind::True
            | TokenKind::False
            | TokenKind::Null
            | TokenKind::IntegerLiteral
            | TokenKind::FloatingLiteral
            | TokenKind::CharLiteral
            | TokenKind::StringLiteral
            | TokenKind::TextBlock => self.builder.add(Op::Token {
                text,
                comments_indent,
                trailing,
            }),
            TokenKind::Whitespace
            | TokenKind::Newline
            | TokenKind::LineComment
            | TokenKind::BlockComment
            | TokenKind::JavadocComment
            | TokenKind::Eof => Err(Unformatted::Deferred),
        }
    }

    fn actual_units(&self, (first, last): (&Token, &Token)) -> std::str::EncodeUtf16<'a> {
        let input = self.builder.input;
        let comment =
            |tok: &&super::input::Tok| matches!(tok.kind, super::input::TokKind::Comment(..));
        let from = input
            .pieces(first)
            .0
            .before
            .iter()
            .filter(comment)
            .map(|tok| tok.position)
            .fold(first.start, usize::min);
        let (head, rest) = input.pieces(last);
        let to = rest
            .last()
            .unwrap_or(head)
            .after
            .iter()
            .filter(comment)
            .map(|tok| tok.position + tok.text.len())
            .fold(last.end, usize::max);
        self.source[from..to].encode_utf16()
    }
}
