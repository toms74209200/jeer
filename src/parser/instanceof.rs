use super::ParseError;
use super::declarations::{Finality, PatternModifiers};
use super::grammar::Earlier;
use super::grammar::{
    Accept, Alt, Bridge, Bridged, COMMA, DOT, Failure, Grammar, Here, Input, Is, LEFT_BRACKET,
    Legacy, Lexeme, Many, Map, Message, Name, OneOf, Opt, Peek, Proposition, RIGHT_BRACKET, Ran,
    Reason, Rule, Seq, Woven,
};
use super::names::BracketsTail;
use super::statements::PatternPosition;
use super::types::{
    ANNOTATIONS, Annotated, DIMENSIONS, Dimension, Ending, TYPE_ARGUMENTS, Type, TypeArguments,
    TypeOrVoid, UNRESTRICTED_TYPE_OR_VOID, Unrestricted,
};
use crate::lexer::token::{Keyword, Punct, Token, TokenKind};

pub(super) struct Selected {
    pub(super) annotations: Vec<Woven>,
    pub(super) dot: Lexeme,
    pub(super) type_annotations: Vec<Woven>,
    pub(super) name: Lexeme,
    pub(super) arguments: Option<TypeArguments>,
}

pub(super) struct Bracketed {
    pub(super) first: Dimension,
    pub(super) dimensions: Vec<Dimension>,
}

pub(super) struct TypeRest {
    pub(super) selected: Vec<Selected>,
    pub(super) bracketed: Option<Bracketed>,
}

pub(super) enum TestedType {
    Void(Unrestricted<TypeOrVoid>),
    Type(Unrestricted<Type>, TypeRest),
}

pub(super) struct Tested {
    pub(super) modifiers: Woven,
    pub(super) ty: TestedType,
}

pub(super) struct Components {
    pub(super) open: Lexeme,
    pub(super) listed: Option<(Woven, Vec<(Lexeme, Woven)>)>,
    pub(super) close: Lexeme,
}

pub(super) enum Target {
    Type(Box<Tested>),
    Binding(Box<Tested>, Lexeme),
    Record(Box<Tested>, Components),
}

#[derive(Clone, Copy)]
pub(super) struct TypeRestGrammar;

impl Grammar for TypeRestGrammar {
    type Output = TypeRest;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, TypeRest> {
        self.gather(Vec::new(), input)
    }
}

impl TypeRestGrammar {
    fn gather<'a>(&self, mut selected: Vec<Selected>, input: Input<'a>) -> Ran<'a, TypeRest> {
        let refused = |message: Message, rule: Rule, at: Input<'a>| Failure {
            reason: Reason::Failed(Proposition {
                message,
                rule,
                at: at.pos,
                split: at.split,
            }),
            committed: true,
        };
        let commit = |failure: Failure| Failure {
            committed: true,
            ..failure
        };
        let kind = |at: Input<'a>| at.current().map(|lexeme| lexeme.token.kind);
        let (annotations, after) = ANNOTATIONS.run(input)?;
        match kind(after) {
            Some(TokenKind::Punct(Punct::LBracket)) => {
                let (open, inside) = LEFT_BRACKET.run(after).map_err(commit)?;
                match kind(inside) {
                    Some(TokenKind::Punct(Punct::RBracket)) => {
                        let ((close, (dimensions, ())), rest) = Seq(
                            RIGHT_BRACKET,
                            Seq(DIMENSIONS, BracketsTail(Message::IllegalStartOfType)),
                        )
                        .run(inside)
                        .map_err(commit)?;
                        Ok((
                            TypeRest {
                                selected,
                                bracketed: Some(Bracketed {
                                    first: Dimension {
                                        annotations,
                                        open,
                                        close,
                                    },
                                    dimensions,
                                }),
                            },
                            rest,
                        ))
                    }
                    _ => Err(refused(
                        Message::Expected(Accept::RightBracket),
                        Rule::PreviousEnd,
                        inside,
                    )),
                }
            }
            Some(TokenKind::Punct(Punct::Dot)) => {
                let (dot, named) = DOT.run(after).map_err(commit)?;
                match kind(named) {
                    Some(TokenKind::Punct(Punct::Lt)) => {
                        Err(refused(Message::IllegalStartOfType, Rule::Current, named))
                    }
                    _ => {
                        let ((type_annotations, (name, arguments)), rest) =
                            Seq(ANNOTATIONS, Seq(Name, Opt(TYPE_ARGUMENTS)))
                                .run(named)
                                .map_err(commit)?;
                        selected.push(Selected {
                            annotations,
                            dot,
                            type_annotations,
                            name,
                            arguments,
                        });
                        self.gather(selected, rest)
                    }
                }
            }
            _ => match annotations.is_empty() {
                true => Ok((
                    TypeRest {
                        selected,
                        bracketed: None,
                    },
                    input,
                )),
                false => Err(refused(Message::IllegalStartOfType, Rule::Current, input)),
            },
        }
    }
}

const BINDING: Alt<OneOf, Name> = Alt(OneOf(&[TokenKind::Keyword(Keyword::Underscore)]), Name);

const PATTERN: Legacy = Legacy(|parser| parser.pattern(PatternPosition::Component));

const LEFT_PAREN: Is = Is(Accept::LeftParen);

const RIGHT_PAREN: Is = Is(Accept::RightParen);

type Listed = Option<(Woven, Vec<(Lexeme, Woven)>)>;

#[derive(Clone, Copy)]
pub(super) struct TypeTestTarget;

impl Grammar for TypeTestTarget {
    type Output = Target;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Target> {
        let commit = |failure: Failure| Failure {
            committed: true,
            ..failure
        };
        let ((modifiers_at, (modifiers, ((at, split), ty))), rest) = Seq(
            Here,
            Seq(
                Bridge(|parser| parser.pattern_modifiers()),
                Seq(Here, UNRESTRICTED_TYPE_OR_VOID),
            ),
        )
        .run(input)?;
        let (ty, rest) = match ty.ending() {
            Ending::Void(void) => (TestedType::Void(void), rest),
            Ending::Closed(ty) => (
                TestedType::Type(
                    ty,
                    TypeRest {
                        selected: Vec::new(),
                        bracketed: None,
                    },
                ),
                rest,
            ),
            Ending::Open(ty) => {
                let (type_rest, rest) = TypeRestGrammar.run(rest).map_err(commit)?;
                (TestedType::Type(ty, type_rest), rest)
            }
        };
        let Bridged {
            value: (modified, element),
            start,
            end,
        } = modifiers;
        let tested = Box::new(Tested {
            modifiers: Woven {
                element,
                start,
                end,
            },
            ty,
        });
        let failed = |message: Message, rule: Rule, (at, split): (usize, Option<Token>)| Failure {
            reason: Reason::Failed(Proposition {
                message,
                rule,
                at,
                split,
            }),
            committed: true,
        };
        match rest.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Identifier | TokenKind::Keyword(Keyword::Underscore)) => {
                let (name, rest) = BINDING.run(rest).map_err(commit)?;
                Ok((Target::Binding(tested, name), rest))
            }
            Some(TokenKind::Punct(Punct::LParen)) => {
                let ((open, (listed, close)), rest): ((Lexeme, (Listed, Lexeme)), _) = Seq(
                    LEFT_PAREN,
                    Seq(
                        Alt(
                            Map(Peek(Is(Accept::RightParen)), |()| None),
                            Map(Seq(PATTERN, Many(Seq(COMMA, PATTERN))), Some),
                        ),
                        RIGHT_PAREN,
                    ),
                )
                .run(rest)
                .map_err(commit)?;
                let annotated = match &tested.ty {
                    TestedType::Void(_) => Vec::new(),
                    TestedType::Type(ty, rest) => rest
                        .bracketed
                        .iter()
                        .flat_map(|bracketed| {
                            std::iter::once(&bracketed.first)
                                .chain(&bracketed.dimensions)
                                .flat_map(|dimension| &dimension.annotations)
                                .map(|annotation| annotation.start)
                        })
                        .chain(rest.selected.iter().rev().flat_map(|selected| {
                            selected
                                .type_annotations
                                .iter()
                                .map(|annotation| annotation.start)
                        }))
                        .chain(ty.annotations())
                        .chain(rest.selected.iter().flat_map(|selected| {
                            selected
                                .arguments
                                .iter()
                                .flat_map(|arguments| arguments.annotations())
                        }))
                        .collect(),
                };
                match (modified, annotated.into_iter().next()) {
                    (PatternModifiers::Annotated(offset, _), _) => Err(Failure {
                        reason: Reason::Reported(ParseError {
                            offset,
                            message: "annotations not allowed on record patterns".to_owned(),
                        }),
                        committed: true,
                    }),
                    (PatternModifiers::Final, _) => Err(failed(
                        Message::ModifierNotAllowed("final"),
                        Rule::Current,
                        modifiers_at,
                    )),
                    (PatternModifiers::None, Some(raw)) => Err(failed(
                        Message::RecordPatternAnnotations,
                        Rule::Earlier(Earlier::Token(raw)),
                        (at, split),
                    )),
                    (PatternModifiers::None, None) => Ok((
                        Target::Record(
                            tested,
                            Components {
                                open,
                                listed,
                                close,
                            },
                        ),
                        rest,
                    )),
                }
            }
            _ => match modified {
                PatternModifiers::Final | PatternModifiers::Annotated(_, Finality::Final) => {
                    Err(failed(
                        Message::ModifierNotAllowed("final"),
                        Rule::Current,
                        (at, split),
                    ))
                }
                PatternModifiers::None | PatternModifiers::Annotated(_, Finality::NotFinal) => {
                    Ok((Target::Type(tested), rest))
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::parser::syntax::Element;
    use crate::parser::{Parser, Scanned};

    type Case<'c> = (&'c str, Result<&'c str, (usize, &'c str)>);

    #[test]
    fn when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 43] = [
            (
                "a instanceof B[].x",
                Ok(
                    "(InstanceOf (Name) (Modifiers) (ClassType (ArrayType (ClassType) (Dimension))))",
                ),
            ),
            (
                "a instanceof B[].x y",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers) (ClassType (ArrayType (ClassType) (Dimension)))))",
                ),
            ),
            (
                "a instanceof B[].x<T>",
                Ok(
                    "(InstanceOf (Name) (Modifiers) (ClassType (ArrayType (ClassType) (Dimension)) (TypeArguments (ClassType))))",
                ),
            ),
            (
                "a instanceof B[].x[]",
                Ok(
                    "(InstanceOf (Name) (Modifiers) (ArrayType (ClassType (ArrayType (ClassType) (Dimension))) (Dimension)))",
                ),
            ),
            (
                "a instanceof B[].x[] @A [];",
                Ok(
                    "(InstanceOf (Name) (Modifiers) (ArrayType (ClassType (ArrayType (ClassType) (Dimension))) (Dimension) (Dimension (Annotation (QualifiedName)))))",
                ),
            ),
            ("a instanceof B[].x @A", Err((19, "illegal start of type"))),
            ("a instanceof B[].x[ b", Err((19, "']' expected"))),
            ("a instanceof B[].<T>x", Err((17, "illegal start of type"))),
            ("a instanceof B[].;", Err((17, "<identifier> expected"))),
            ("a instanceof B[] @A .x", Err((17, "illegal start of type"))),
            (
                "a instanceof R()",
                Ok("(InstanceOf (Name) (RecordPattern (Modifiers) (ClassType)))"),
            ),
            (
                "a instanceof R(int x, String y)",
                Ok(
                    "(InstanceOf (Name) (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (PrimitiveType)) (TypePattern (Modifiers) (ClassType))))",
                ),
            ),
            (
                "a instanceof @A R(int x)",
                Err((13, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof final R(int x)",
                Err((13, "modifier final not allowed here")),
            ),
            (
                "a instanceof final B b",
                Ok("(InstanceOf (Name) (TypePattern (Modifiers) (ClassType)))"),
            ),
            (
                "a instanceof B _",
                Ok("(InstanceOf (Name) (TypePattern (Modifiers) (ClassType)))"),
            ),
            ("a instanceof var x", Err((13, "'var' is not allowed here"))),
            (
                "a instanceof void",
                Ok("(InstanceOf (Name) (Modifiers) (VoidType))"),
            ),
            (
                "a instanceof B<T>[].x",
                Ok(
                    "(InstanceOf (Name) (Modifiers) (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension)))",
                ),
            ),
            (
                "a instanceof B[].x<T>.y z",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers) (ClassType (ClassType (ArrayType (ClassType) (Dimension)) (TypeArguments (ClassType))))))",
                ),
            ),
            (
                "a instanceof B[].@A x z",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers) (ClassType (ArrayType (ClassType) (Dimension)) (Annotation (QualifiedName)))))",
                ),
            ),
            (
                "a instanceof B[].x @A() .y",
                Ok(
                    "(InstanceOf (Name) (Modifiers) (ClassType (ClassType (ArrayType (ClassType) (Dimension))) (Annotation (QualifiedName) (AnnotationArguments))))",
                ),
            ),
            (
                "a instanceof int.x",
                Ok("(InstanceOf (Name) (Modifiers) (ClassType (PrimitiveType)))"),
            ),
            (
                "a instanceof Outer.@A R()",
                Err((19, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof B @A [] ()",
                Err((15, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof R<@A T>()",
                Err((15, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof B[].@A x()",
                Err((17, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof final @A R()",
                Err((19, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof B[].x @A [] ()",
                Err((19, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof R<@A ?>()",
                Err((15, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof R<@A void>()",
                Err((15, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof B.@A C.@D E()",
                Err((20, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof B<@A T> @D [] ()",
                Err((21, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof B<@A T>.@D E()",
                Err((21, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof B[].@A x @D [] ()",
                Err((22, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof B<@A T, @D U>()",
                Err((15, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof B[].x<@A T>()",
                Err((19, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof B[].@A x.@D y()",
                Err((22, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof B @A [].@D x()",
                Err((21, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof B @A [].x<@D T>()",
                Err((15, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof B.@A C @D [] ()",
                Err((20, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof B<@A T>.C<@D U>()",
                Err((15, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof int()",
                Ok("(InstanceOf (Name) (RecordPattern (Modifiers) (PrimitiveType)))"),
            ),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect(source);
            let mut parser = Parser::from(&scanned);

            let result = parser
                .expression()
                .map(|element| match element {
                    Element::Node(node) => node.to_string(),
                    Element::Token(_) => String::new(),
                })
                .map_err(|error| (error.offset, error.message));

            assert_eq!(
                result,
                expected
                    .map(str::to_owned)
                    .map_err(|(offset, message)| (offset, message.to_owned())),
                "{source}"
            );
        }
    }
}
