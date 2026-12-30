use std::marker::PhantomData;

use super::grammar::{
    Accept, Alt, Any, COMMA, Cut, Fail, Failure, Grammar, Here, IDENT_OR_UNDERSCORE, Input, Is,
    Lexeme, Many, Map, Message, Peek, Proposition, Ran, Reason, Rule, Seq,
};
use super::instanceof::TypeRest;
use super::modifiers::{Modifiers, PatternModifiers, PatternModifiersGrammar};
use super::operators::Mode;
use super::types::{
    Annotated, ArgumentType, PushedSelection, Refusing, Restriction, Selection, TypeOrVoid,
};
use super::{Diagnostic, ParseError};
use crate::lexer::token::{Keyword, Punct, TokenKind};

#[derive(Clone, Copy)]
pub(crate) enum PatternPosition {
    Top,
    Component,
}

#[derive(Clone)]
pub(crate) struct Components {
    pub(crate) open: Lexeme,
    pub(crate) listed: Option<(Pattern, Vec<(Lexeme, Pattern)>)>,
    pub(crate) close: Lexeme,
}

#[derive(Clone)]
pub(crate) enum Pattern {
    Any {
        underscore: Lexeme,
    },
    Binding {
        modifiers: Modifiers,
        ty: TypeOrVoid,
        rest: TypeRest,
        name: Lexeme,
    },
    Record {
        modifiers: Modifiers,
        ty: TypeOrVoid,
        rest: TypeRest,
        components: Box<Components>,
    },
}

pub(super) type Modified = (Spot, (PatternModifiers, Modifiers));

type Spot = (usize, Option<usize>);

pub(super) const RECORD_ANNOTATIONS: &str = "annotations not allowed on record patterns";

const PATTERN_TYPE: Refusing<PushedSelection> =
    Refusing(PushedSelection(Mode::NoLambda), Message::IllegalStartOfType);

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
    let (classified, read) = modified;
    let failed = |message: Message, rule: Rule| Failure {
        reason: Reason::Failed(Proposition {
            message,
            rule,
            at: pattern_at,
            severed: pattern_split,
        }),
        committed: true,
    };
    match input.current().map(|lexeme| lexeme.token.kind) {
        Some(TokenKind::Keyword(Keyword::Underscore)) => {
            Map(Any, |underscore| Pattern::Any { underscore }).run(input)
        }
        _ => {
            let (selection, after) = PATTERN_TYPE.run(input)?;
            let restriction = match &selection {
                Selection::Plain(ty) => ty.restriction(),
                Selection::Selects(..) => Restriction::Unrestricted,
            };
            let ArgumentType { ty, rest: selected } = selection.into();
            match (restriction, position) {
                (Restriction::Unrestricted, _)
                | (Restriction::Var(..), PatternPosition::Component) => {}
                (Restriction::Var(_, name), PatternPosition::Top)
                | (Restriction::Restricted(name), _) => {
                    return Cut(Fail(
                        Message::NotAllowedHere(name.word),
                        Rule::Earlier(name.at),
                        PhantomData,
                    ))
                    .run(after);
                }
            }
            match after.current().map(|lexeme| lexeme.token.kind) {
                Some(TokenKind::Punct(Punct::LParen)) => {
                    let (components, rest) = ComponentsGrammar.run(after)?;
                    match (classified, ty.annotations().into_iter().next()) {
                        (PatternModifiers::Annotated(offset, _), _) => Err(Failure {
                            reason: Reason::Reported(ParseError::Diagnostic(Diagnostic {
                                offset,
                                message: RECORD_ANNOTATIONS.to_owned(),
                            })),
                            committed: true,
                        }),
                        (PatternModifiers::Final, _) => {
                            Err(failed(Message::ModifierNotAllowed("final"), Rule::Current))
                        }
                        (PatternModifiers::None, Some(annotation)) => Err(failed(
                            Message::RecordPatternAnnotations,
                            Rule::Earlier(annotation.at.at),
                        )),
                        (PatternModifiers::None, None) => Ok((
                            Pattern::Record {
                                modifiers: read,
                                ty,
                                rest: selected,
                                components: Box::new(components),
                            },
                            rest,
                        )),
                    }
                }
                _ => {
                    let (name, rest) = IDENT_OR_UNDERSCORE.run(after)?;
                    Ok((
                        Pattern::Binding {
                            modifiers: read,
                            ty,
                            rest: selected,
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
        let (modified, rest) = Seq(Here, PatternModifiersGrammar).run(input)?;
        patterned(modified, self.0, rest)
    }
}
