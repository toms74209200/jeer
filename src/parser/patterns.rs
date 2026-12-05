use super::ParseError;
use super::grammar::{
    Accept, Alt, Any, COMMA, Earlier, Failure, Grammar, Here, Input, Is, Lexeme, Many, Map,
    Message, Name, OneOf, Peek, Proposition, Ran, Reason, Rule, Seq,
};
use super::modifiers::{Modifiers, PatternModifiers, PatternModifiersGrammar};
use super::types::{Annotated, Restriction, TYPE_OR_VOID, TypeOrVoid};
use crate::lexer::token::{Keyword, Punct, Token, TokenKind};

#[derive(Clone, Copy)]
pub(super) enum PatternPosition {
    Top,
    Component,
}

pub(super) struct Components {
    pub(super) open: Lexeme,
    pub(super) listed: Option<(Pattern, Vec<(Lexeme, Pattern)>)>,
    pub(super) close: Lexeme,
}

pub(super) enum Pattern {
    Any {
        underscore: Lexeme,
    },
    Binding {
        modifiers: Modifiers,
        ty: TypeOrVoid,
        name: Lexeme,
    },
    Record {
        modifiers: Modifiers,
        ty: TypeOrVoid,
        components: Box<Components>,
    },
}

pub(super) type Modified = (Spot, (PatternModifiers, Modifiers));

type Spot = (usize, Option<Token>);

pub(super) const MODIFIERS: PatternModifiersGrammar = PatternModifiersGrammar;

pub(super) const BINDING: Alt<OneOf, Name> =
    Alt(OneOf(&[TokenKind::Keyword(Keyword::Underscore)]), Name);

pub(super) const RECORD_ANNOTATIONS: &str = "annotations not allowed on record patterns";

#[derive(Clone, Copy)]
pub(super) struct ComponentsGrammar;

impl Grammar for ComponentsGrammar {
    type Output = Components;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Components> {
        Map(
            Seq(
                Is(Accept::LeftParen),
                Seq(
                    Alt(
                        Map(Peek(Is(Accept::RightParen)), |()| None),
                        Map(
                            Seq(
                                PatternGrammar(PatternPosition::Component),
                                Many(Seq(COMMA, PatternGrammar(PatternPosition::Component))),
                            ),
                            Some,
                        ),
                    ),
                    Is(Accept::RightParen),
                ),
            ),
            |(open, (listed, close))| Components {
                open,
                listed,
                close,
            },
        )
        .run(input)
    }
}

pub(super) fn patterned<'a>(
    ((pattern_at, pattern_split), modified): Modified,
    position: PatternPosition,
    input: Input<'a>,
) -> Ran<'a, Pattern> {
    let (modifiers, woven) = modified;
    let failed = |message: Message, rule: Rule| Failure {
        reason: Reason::Failed(Proposition {
            message,
            rule,
            at: pattern_at,
            split: pattern_split,
        }),
        committed: true,
    };
    match (input.current().map(|lexeme| lexeme.token.kind), modifiers) {
        (Some(TokenKind::Keyword(Keyword::Underscore)), PatternModifiers::None) => {
            Map(Any, |underscore| Pattern::Any { underscore }).run(input)
        }
        (Some(TokenKind::Keyword(Keyword::Underscore)), _) => Err(Failure {
            reason: Reason::Failed(Proposition {
                message: Message::UnderscoreName,
                rule: Rule::Current,
                at: input.pos,
                split: input.split,
            }),
            committed: true,
        }),
        (_, modifiers) => {
            let (ty, after) = TYPE_OR_VOID.run(input)?;
            match (ty.restriction(), position) {
                (Restriction::Unrestricted, _)
                | (Restriction::Var(..), PatternPosition::Component) => {}
                (Restriction::Var(_, failure), PatternPosition::Top)
                | (Restriction::Restricted(failure), _) => return Err(failure),
            }
            match after.current().map(|lexeme| lexeme.token.kind) {
                Some(TokenKind::Punct(Punct::LParen)) => {
                    let (components, rest) = ComponentsGrammar.run(after)?;
                    match (modifiers, ty.annotations().into_iter().next()) {
                        (PatternModifiers::Annotated(offset, _), _) => Err(Failure {
                            reason: Reason::Reported(ParseError {
                                offset,
                                message: RECORD_ANNOTATIONS.to_owned(),
                            }),
                            committed: true,
                        }),
                        (PatternModifiers::Final, _) => {
                            Err(failed(Message::ModifierNotAllowed("final"), Rule::Current))
                        }
                        (PatternModifiers::None, Some(annotation)) => Err(failed(
                            Message::RecordPatternAnnotations,
                            Rule::Earlier(Earlier::Lexeme(annotation.at.at)),
                        )),
                        (PatternModifiers::None, None) => Ok((
                            Pattern::Record {
                                modifiers: woven,
                                ty,
                                components: Box::new(components),
                            },
                            rest,
                        )),
                    }
                }
                _ => {
                    let (name, rest) = BINDING.run(after)?;
                    Ok((
                        Pattern::Binding {
                            modifiers: woven,
                            ty,
                            name,
                        },
                        rest,
                    ))
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct PatternGrammar(pub(super) PatternPosition);

impl Grammar for PatternGrammar {
    type Output = Pattern;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Pattern> {
        let (modified, rest) = Seq(Here, MODIFIERS).run(input)?;
        patterned(modified, self.0, rest)
    }
}
