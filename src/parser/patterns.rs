use std::marker::PhantomData;

use super::grammar::{
    Accept, Alt, Any, COMMA, Cut, Fail, Failure, Grammar, Here, IDENT_OR_UNDERSCORE, Input, Is,
    Lexeme, Many, Map, Message, Peek, Proposition, Ran, Reason, Rule, Seq,
};
use super::instanceof::TypeRest;
use super::modifiers::{Modifiers, PatternModifiers, PatternModifiersGrammar};
use super::operators::Mode;
use super::types::{
    Annotated, ArgumentType, Base, BaseKind, ClassType, NameKind, PushedSelection, Refusing,
    Restriction, Selection, Type, TypeName, TypeOrVoid,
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
            let read_type = ArgumentType::from(selection);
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
                    let annotated = match &read_type.ty {
                        TypeOrVoid::Type(Type {
                            base:
                                Base {
                                    kind:
                                        BaseKind::Class(ClassType {
                                            name:
                                                TypeName {
                                                    kind: NameKind::Var,
                                                    ..
                                                },
                                            ..
                                        }),
                                    ..
                                },
                            ..
                        }) => None,
                        TypeOrVoid::Void { .. } | TypeOrVoid::Type(_) => read_type.annotated(),
                    };
                    match (classified, annotated) {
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
                        (PatternModifiers::None, Some(annotated)) => Err(failed(
                            Message::RecordPatternAnnotations,
                            Rule::Earlier(annotated),
                        )),
                        (PatternModifiers::None, None) => Ok((
                            Pattern::Record {
                                modifiers: read,
                                ty: read_type.ty,
                                rest: read_type.rest,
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
                            ty: read_type.ty,
                            rest: read_type.rest,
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

#[cfg(test)]
mod tests {
    use crate::parser::{Diagnostic, ParseError};

    #[test]
    fn when_parse_with_annotations_in_the_type_of_a_pattern_then_returns_it_accepted_or_the_place_javac_reports()
     {
        let cases = [
            (
                "class A { boolean b = o instanceof R(@X var(int x)); }",
                Err(37),
            ),
            (
                "class A { boolean b = o instanceof R(a.@X var(int x)); }",
                Err(39),
            ),
            (
                "class A { boolean b = o instanceof R(int.@X F(int x)); }",
                Err(41),
            ),
            (
                "class A { boolean b = o instanceof R(D[].@X F(int x)); }",
                Err(41),
            ),
            (
                "class A { boolean b = o instanceof R(int.F<@X E>(int x)); }",
                Err(43),
            ),
            (
                "class A { boolean b = o instanceof R(int.F<E @X []>(int x)); }",
                Err(45),
            ),
            (
                "class A { boolean b = o instanceof R(int.F @X [](int x)); }",
                Err(43),
            ),
            (
                "class A { boolean b = o instanceof R(int.F[] @X [](int x)); }",
                Err(48),
            ),
            (
                "class A { boolean b = o instanceof R(int @X [].F(int x)); }",
                Err(44),
            ),
            (
                "class A { boolean b = o instanceof R(S(int.@X F(int x))); }",
                Err(43),
            ),
            (
                "class A { void f() { switch (o) { case int.@X F(int x) -> { } } } }",
                Err(43),
            ),
            (
                "class A { void f() { switch (o) { case D[].@X F(int x) -> { } } } }",
                Err(43),
            ),
            (
                "class A { boolean b = o instanceof int.@X F(int x); }",
                Err(39),
            ),
            (
                "class A { boolean b = o instanceof D[].@X F(int x); }",
                Err(39),
            ),
            (
                "class A { boolean b = o instanceof R(D @X [](int x)); }",
                Err(39),
            ),
            (
                "class A { boolean b = o instanceof R(D[] @X [](int x)); }",
                Err(44),
            ),
            (
                "class A { boolean b = o instanceof R(D @X [] @Y [](int x)); }",
                Err(39),
            ),
            (
                "class A { boolean b = o instanceof R(D @X [] [](int x)); }",
                Err(39),
            ),
            (
                "class A { boolean b = o instanceof R(D[][] @X [](int x)); }",
                Err(46),
            ),
            (
                "class A { boolean b = o instanceof D[] @X [](int x); }",
                Err(42),
            ),
            (
                "class A { boolean b = o instanceof R(D.@X E(int x)); }",
                Err(39),
            ),
            (
                "class A { boolean b = o instanceof R(D.@X E.@Y F(int x)); }",
                Err(44),
            ),
            (
                "class A { boolean b = o instanceof R(int.@X F.@Y G(int x)); }",
                Err(46),
            ),
            (
                "class A { boolean b = o instanceof R(int.@X F<@Y E>(int x)); }",
                Err(41),
            ),
            (
                "class A { boolean b = o instanceof R(D<@X E>.@Y F(int x)); }",
                Err(45),
            ),
            (
                "class A { boolean b = o instanceof R(int.@X F c); }",
                Ok("accepted"),
            ),
            (
                "class A { boolean b = o instanceof R(int.F(int x)); }",
                Ok("accepted"),
            ),
            (
                "class A { boolean b = o instanceof R(int.F<@X D @Y [].G>(int x)); }",
                Err(43),
            ),
            (
                "class A { boolean b = o instanceof R(int.F<@X D @Y []>(int x)); }",
                Err(48),
            ),
            (
                "class A { boolean b = o instanceof R(int.F<@X int @Y [].G>(int x)); }",
                Err(43),
            ),
            (
                "class A { boolean b = o instanceof R(int.F<@X int.G<@Y E>>(int x)); }",
                Err(43),
            ),
            (
                "class A { boolean b = o instanceof R(D<int.G<@Y E>.@Z H>(int x)); }",
                Err(51),
            ),
            (
                "class A { boolean b = o instanceof R(D<E> @X [](int x)); }",
                Err(42),
            ),
            (
                "class A { boolean b = o instanceof R(D<E>[] @X [](int x)); }",
                Err(47),
            ),
            (
                "class A { boolean b = o instanceof R(int @X @Y [](int x)); }",
                Err(47),
            ),
            (
                "class A { boolean b = o instanceof R(D[] @X [].F[] @Y [](int x)); }",
                Err(54),
            ),
            (
                "class A { boolean b = o instanceof R(D[] @X [].F @Y [](int x)); }",
                Err(49),
            ),
            (
                "class A { boolean b = o instanceof R(D<E>.@X F.G<@Y H>(int x)); }",
                Err(42),
            ),
            (
                "class A { boolean b = o instanceof R(D<@X ? extends @Y E>(int x)); }",
                Err(39),
            ),
            (
                "class A { boolean b = o instanceof R(D<? extends @X int @Y []>(int x)); }",
                Err(59),
            ),
            (
                "class A { boolean b = o instanceof R(D<E[] @X [], @Y F>(int x)); }",
                Err(46),
            ),
            (
                "class A { boolean b = o instanceof R(D<@X void>(int x)); }",
                Err(39),
            ),
            (
                "class A { boolean b = o instanceof R(D<@X int>(int x)); }",
                Err(39),
            ),
            (
                "class A { boolean b = o instanceof R(D<E>.F<@X G>(int x)); }",
                Err(44),
            ),
            (
                "class A { boolean b = o instanceof R(D<E, @X F>(int x)); }",
                Err(42),
            ),
            (
                "class A { boolean b = o instanceof R(int.F(int.@Y G(int x))); }",
                Err(47),
            ),
            (
                "class A { boolean b = o instanceof R(int.@X F(int x), int.@Y G(int x)); }",
                Err(41),
            ),
            (
                "class A { boolean b = o instanceof D[]<@X T>(int x); }",
                Err(39),
            ),
            (
                "class A { boolean b = o instanceof D[]<@X T>.F<@Y E>(int x); }",
                Err(39),
            ),
            (
                "class A { boolean b = o instanceof D[] @X []<@Y T>.F(int x); }",
                Err(42),
            ),
            (
                "class A { boolean b = o instanceof D[]<T> @X [](int x); }",
                Err(42),
            ),
            (
                "class A { boolean b = o instanceof B<T> @X [] @Y []::m(); }",
                Err(49),
            ),
            (
                "class A { boolean b = o instanceof R(var @X [](int x)); }",
                Ok("accepted"),
            ),
            (
                "class A { boolean b = o instanceof R(var @X []()); }",
                Ok("accepted"),
            ),
            (
                "class A { boolean b = o instanceof R(var<@X D>(int x)); }",
                Ok("accepted"),
            ),
            (
                "class A { boolean b = o instanceof R(var.@X D(int x)); }",
                Ok("accepted"),
            ),
            (
                "class A { boolean b = o instanceof R(var[] @X [](int x)); }",
                Ok("accepted"),
            ),
            (
                "class A { boolean b = o instanceof R(S(var @X [](int x))); }",
                Ok("accepted"),
            ),
            (
                "class A { void f() { switch (o) { case var @X [](int x) -> { } } } }",
                Ok("accepted"),
            ),
            (
                "class A { boolean b = o instanceof R(var[](int x)); }",
                Ok("accepted"),
            ),
            (
                "class A { boolean b = o instanceof var @X [](int x); }",
                Err(39),
            ),
            (
                "class A { boolean b = o instanceof R(var[].@Y E(int x)); }",
                Ok("accepted"),
            ),
            (
                "class A { boolean b = o instanceof R(var[].E<@Y F>(int x)); }",
                Ok("accepted"),
            ),
            (
                "class A { boolean b = o instanceof R(var @X [](int.@Y F(int x))); }",
                Err(51),
            ),
            (
                "class A { boolean b = o instanceof R(int.F<var @X []>(int x)); }",
                Err(47),
            ),
        ];
        for (source, expected) in cases {
            let result = crate::parser::parse(source).map(|_| "accepted");

            assert_eq!(
                result,
                expected.map_err(|offset| ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: "annotations not allowed on record patterns".to_owned(),
                })),
                "{source}"
            );
        }
    }
}
