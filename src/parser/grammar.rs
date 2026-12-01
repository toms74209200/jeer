use super::ParseError;
use std::marker::PhantomData;

use crate::lexer::token::{Keyword, Punct, Token, TokenKind};

#[derive(Debug, Clone, Copy)]
pub(super) struct Input<'a> {
    pub(super) lexemes: &'a [Lexeme],
    pub(super) source: &'a str,
    pub(super) pos: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Lexeme {
    pub(super) token: Token,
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
pub(super) enum Message {
    Expected(Accept),
    EndOfInput,
    UnderscoreName,
    AssertName,
    EnumName,
    ThisName,
    InvalidModuleDirective,
    ExpectedWord(&'static str),
    RepeatedModifier,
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
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rule {
    PreviousEnd,
    Current,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Failure {
    pub(super) message: Message,
    pub(super) rule: Rule,
    pub(super) at: usize,
    pub(super) committed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    pub(super) fn error(&self, failure: Failure) -> ParseError {
        let found = self.lexemes.get(failure.at).copied();
        let offset = match (failure.rule, failure.at.checked_sub(1)) {
            (Rule::Current, _) => found.map_or(self.source.len(), |lexeme| lexeme.token.start),
            (Rule::PreviousEnd, Some(previous)) => self.lexemes[previous].token.end,
            (Rule::PreviousEnd, None) => 0,
        };
        let message = match (found, failure.message) {
            (None, _) => super::PREMATURE_EOF.to_owned(),
            (Some(_), Message::Expected(accept)) => format!("{} expected", accept.javac_name()),
            (Some(_), Message::EndOfInput) => "<end of input> expected".to_owned(),
            (Some(_), Message::UnderscoreName) => "underscore not allowed here".to_owned(),
            (Some(_), Message::AssertName) => super::ASSERT_KEYWORD.to_owned(),
            (Some(_), Message::EnumName) => super::ENUM_KEYWORD.to_owned(),
            (Some(_), Message::ThisName) => super::statements::RECEIVER_THIS.to_owned(),
            (Some(_), Message::InvalidModuleDirective) => {
                "module directive keyword or '}' expected".to_owned()
            }
            (Some(_), Message::ExpectedWord(word)) => format!("'{word}' expected"),
            (Some(_), Message::RepeatedModifier) => "repeated modifier".to_owned(),
        };
        ParseError { offset, message }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Is(pub(super) Accept);

impl Grammar for Is {
    type Output = Lexeme;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Lexeme> {
        match input.lexemes.get(input.pos).copied() {
            Some(lexeme) if lexeme.token.kind == self.0.kind() => Ok((
                lexeme,
                Input {
                    pos: input.pos + 1,
                    ..input
                },
            )),
            Some(_) | None => Err(Failure {
                message: Message::Expected(self.0),
                rule: Rule::PreviousEnd,
                at: input.pos,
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
        let spelled = |lexeme: &Lexeme| &input.source[lexeme.token.start..lexeme.token.end];
        match input.lexemes.get(input.pos).copied() {
            Some(lexeme)
                if lexeme.token.kind == TokenKind::Identifier && spelled(&lexeme) == self.0 =>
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
            message: Message::ExpectedWord(self.0.0),
            rule: Rule::Current,
            at: input.pos,
            committed: false,
        })
    }
}

#[derive(Clone, Copy)]
pub(super) struct Name;

impl Grammar for Name {
    type Output = Lexeme;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Lexeme> {
        let refused = |message: Message, rule: Rule| Failure {
            message,
            rule,
            at: input.pos,
            committed: false,
        };
        match input
            .lexemes
            .get(input.pos)
            .copied()
            .map(|lexeme| (lexeme, lexeme.token.kind))
        {
            Some((lexeme, TokenKind::Identifier)) => Ok((
                lexeme,
                Input {
                    pos: input.pos + 1,
                    ..input
                },
            )),
            Some((_, TokenKind::Keyword(Keyword::Underscore))) => {
                Err(refused(Message::UnderscoreName, Rule::Current))
            }
            Some((_, TokenKind::Keyword(Keyword::Assert))) => {
                Err(refused(Message::AssertName, Rule::Current))
            }
            Some((_, TokenKind::Keyword(Keyword::Enum))) => {
                Err(refused(Message::EnumName, Rule::Current))
            }
            Some((_, TokenKind::Keyword(Keyword::This))) => {
                Err(refused(Message::ThisName, Rule::Current))
            }
            Some(_) | None => Err(refused(
                Message::Expected(Accept::Identifier),
                Rule::PreviousEnd,
            )),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct End;

impl Grammar for End {
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        match input.lexemes.get(input.pos).copied() {
            None => Ok(((), input)),
            Some(_) => Err(Failure {
                message: Message::EndOfInput,
                rule: Rule::PreviousEnd,
                at: input.pos,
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
        match input.lexemes.get(input.pos).copied() {
            Some(lexeme) if lexeme.token.kind == self.0 => Err(Miss::Failed(Failure {
                message: self.1,
                rule: self.2,
                at: input.pos,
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
        match input.lexemes.get(input.pos).copied() {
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
        match self.0.run(input).map_err(Fails::settle) {
            Ok((first, rest)) => {
                let (more, rest) = self.run(rest)?;
                Ok((std::iter::once(first).chain(more).collect(), rest))
            }
            Err(Some(failure)) => Err(failure),
            Err(None) => Ok((Vec::new(), input)),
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

pub(super) const IDENTIFIER: Is = Is(Accept::Identifier);
pub(super) const DOT: Is = Is(Accept::Dot);
pub(super) const SEMICOLON: Is = Is(Accept::Semicolon);
pub(super) const COMMA: Is = Is(Accept::Comma);
pub(super) const LEFT_BRACE: Is = Is(Accept::LeftBrace);
pub(super) const RIGHT_BRACE: Is = Is(Accept::RightBrace);
pub(super) const STAR: Is = Is(Accept::Star);
pub(super) const STATIC: Is = Is(Accept::Static);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer;
    use crate::lexer::token::TokenClass;

    type Case<'c> = (
        &'c str,
        &'c dyn Fn(Input) -> Result<(String, usize), Miss>,
        Result<(&'c str, usize), (usize, &'c str)>,
    );

    #[test]
    fn when_run_with_each_combinator_then_returns_its_output_or_javac_s_error() {
        let text =
            |source: &str, lexeme: Lexeme| source[lexeme.token.start..lexeme.token.end].to_owned();
        let repeated = |names: Vec<Lexeme>| match names.as_slice() {
            [_, second, ..] => Err(Failure {
                message: Message::RepeatedModifier,
                rule: Rule::Current,
                at: second.at,
                committed: false,
            }),
            _ => Ok(names.len()),
        };
        let premature = super::super::PREMATURE_EOF;
        let cases: [Case; 43] = [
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
                Err((0, super::super::statements::RECEIVER_THIS)),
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
                Err((0, premature)),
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
        ];
        for (source, run, expected) in cases {
            let lexed = lexer::scan(source).expect("the source lexes");
            let lexemes: Vec<Lexeme> = lexed
                .tokens
                .iter()
                .filter(|token| matches!(token.kind.class(), TokenClass::Significant))
                .enumerate()
                .map(|(at, &token)| Lexeme { token, at })
                .collect();
            let input = Input {
                lexemes: &lexemes,
                source,
                pos: 0,
            };

            let result = run(input).map_err(|miss| match miss {
                Miss::Declined => (0, "declined".to_owned()),
                Miss::Failed(failure) => {
                    let error = input.error(failure);
                    (error.offset, error.message)
                }
            });

            assert_eq!(
                result,
                expected
                    .map(|(output, pos)| (output.to_owned(), pos))
                    .map_err(|(offset, message)| (offset, message.to_owned())),
                "{source}"
            );
        }
    }
}
