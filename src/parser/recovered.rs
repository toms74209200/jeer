use super::grammar::{
    DOT, Fails, Failure, Grammar, Input, LEFT_BRACKET, Lexeme, Many, Miss, Opt, Ran,
};
use super::instanceof::Referenced;
use super::operators::{Mode, POSTFIX};
use super::selectors::{Call, CallGrammar, Dotted, Explicit, Rest, RestSelector, Select};
use super::types::EXPRESSION_ARGUMENTS;
use crate::lexer::token::{Keyword, Punct, TokenKind};

#[derive(Clone)]
pub(super) enum Named {
    Erroneous,
    Spelled(Lexeme),
}

#[derive(Clone)]
pub(super) enum Applied {
    Field,
    Called(Option<Explicit>, Call),
    Uncalled(Explicit),
}

#[derive(Clone)]
pub(super) enum Recovered {
    Select(Named, Applied),
    Super(Option<Explicit>),
    Index,
}

#[derive(Clone)]
pub(super) enum Selector {
    Parsed(Rest),
    Recovered(Recovered),
}

#[derive(Clone)]
pub(super) struct Tail {
    pub(super) selectors: Vec<Selector>,
    pub(super) postfixes: Vec<Lexeme>,
}

impl From<&Referenced> for Tail {
    fn from(referenced: &Referenced) -> Self {
        Tail {
            selectors: referenced
                .rest
                .iter()
                .cloned()
                .map(Selector::Parsed)
                .collect(),
            postfixes: referenced.postfixes.clone(),
        }
    }
}

impl Tail {
    pub(super) fn innermost(&self) -> Tail {
        match self.postfixes.is_empty() {
            true => Tail {
                selectors: self.selectors[..self.selectors.len()
                    - self
                        .selectors
                        .iter()
                        .rev()
                        .take_while(|selector| {
                            matches!(
                                selector,
                                Selector::Parsed(Rest::Dotted(_, Dotted::Select(Select::Field(_))))
                                    | Selector::Recovered(Recovered::Select(_, Applied::Field))
                            )
                        })
                        .count()]
                    .to_vec(),
                postfixes: Vec::new(),
            },
            false => self.clone(),
        }
    }
}

enum Loop {
    Continues,
    Breaks,
}

#[derive(Clone, Copy)]
struct RecoveredSelector;

impl Grammar for RecoveredSelector {
    type Output = (Recovered, Loop);
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (Recovered, Loop), Miss> {
        let kind = |at: Input<'a>| at.current().map(|lexeme| lexeme.token.kind);
        let next = |at: Input<'a>| Input {
            pos: at.pos + 1,
            split: None,
            ..at
        };
        let applied = |named: Named, arguments: Option<Explicit>, at: Input<'a>| match kind(at) {
            Some(TokenKind::Punct(Punct::LParen)) => {
                let (call, rest) = CallGrammar.run(at)?;
                Ok((
                    (
                        Recovered::Select(named, Applied::Called(arguments, call)),
                        Loop::Continues,
                    ),
                    rest,
                ))
            }
            _ => Ok((
                (
                    Recovered::Select(
                        named,
                        match arguments {
                            Some(arguments) => Applied::Uncalled(arguments),
                            None => Applied::Field,
                        },
                    ),
                    Loop::Continues,
                ),
                at,
            )),
        };
        match kind(input) {
            Some(TokenKind::Punct(Punct::Dot)) => {
                let (_, dotted) = DOT.run(input)?;
                let (arguments, named) = Opt(EXPRESSION_ARGUMENTS).run(dotted)?;
                match (
                    named.current().map(|lexeme| (lexeme, lexeme.token.kind)),
                    arguments,
                ) {
                    (Some((_, TokenKind::Keyword(Keyword::Super))), arguments) => {
                        match kind(next(named)) {
                            Some(TokenKind::Punct(Punct::LParen)) => Err(Miss::Declined),
                            _ => Ok(((Recovered::Super(arguments), Loop::Continues), next(named))),
                        }
                    }
                    (Some((_, TokenKind::Keyword(Keyword::New))), _)
                    | (Some((_, TokenKind::Identifier)), None) => Err(Miss::Declined),
                    (Some((lexeme, TokenKind::Identifier)), Some(arguments)) => {
                        match kind(next(named)) {
                            Some(TokenKind::Punct(Punct::LParen)) => Err(Miss::Declined),
                            _ => applied(Named::Spelled(lexeme), Some(arguments), next(named)),
                        }
                    }
                    (
                        Some((lexeme, TokenKind::Keyword(Keyword::Underscore | Keyword::Class))),
                        arguments,
                    ) => applied(Named::Spelled(lexeme), arguments, next(named)),
                    (
                        Some((
                            _,
                            TokenKind::Keyword(Keyword::This | Keyword::Assert | Keyword::Enum),
                        )),
                        arguments,
                    ) => applied(Named::Erroneous, arguments, next(named)),
                    (Some((_, TokenKind::Punct(Punct::At))), _) => Ok((
                        (
                            Recovered::Select(Named::Erroneous, Applied::Field),
                            Loop::Breaks,
                        ),
                        named,
                    )),
                    (Some(_) | None, arguments) => applied(Named::Erroneous, arguments, named),
                }
            }
            Some(TokenKind::Punct(Punct::LBracket)) => {
                let (_, inside) = LEFT_BRACKET.run(input)?;
                match kind(inside) {
                    Some(TokenKind::Punct(Punct::RBracket)) => {
                        Ok(((Recovered::Index, Loop::Continues), next(inside)))
                    }
                    _ => Err(Miss::Declined),
                }
            }
            _ => Err(Miss::Declined),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Recovering;

impl Grammar for Recovering {
    type Output = Tail;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Tail> {
        let (selectors, rest) = self.gather(Vec::new(), input)?;
        let (postfixes, rest) = Many(POSTFIX).run(rest)?;
        Ok((
            Tail {
                selectors,
                postfixes,
            },
            rest,
        ))
    }
}

impl Recovering {
    fn gather<'a>(&self, mut selectors: Vec<Selector>, input: Input<'a>) -> Ran<'a, Vec<Selector>> {
        match RecoveredSelector.run(input) {
            Ok(((recovered, Loop::Continues), rest)) => {
                selectors.push(Selector::Recovered(recovered));
                self.gather(selectors, rest)
            }
            Ok(((recovered, Loop::Breaks), rest)) => {
                selectors.push(Selector::Recovered(recovered));
                Ok((selectors, rest))
            }
            Err(_) => match RestSelector(Mode::Lambdas)
                .run(input)
                .map_err(Fails::settle)
            {
                Ok((parsed, rest)) => {
                    selectors.push(Selector::Parsed(parsed));
                    self.gather(selectors, rest)
                }
                Err(Some(failure)) => Err(failure),
                Err(None) => Ok((selectors, input)),
            },
        }
    }
}
