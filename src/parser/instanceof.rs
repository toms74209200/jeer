use std::marker::PhantomData;

use super::continued::{Continued, ContinuedGrammar, Operated, OperatedGrammar};
use super::grammar::{
    Accept, Cut, DOT, Fail, Failure, Grammar, Here, IDENT_OR_UNDERSCORE, Input, LEFT_BRACKET,
    Lexeme, Many, Map, Message, Name, Opt, Proposition, PushBack, RIGHT_BRACKET, Ran, Reason, Rule,
    Seq,
};
use super::literals::LoggingOverflow;
use super::modifiers::{
    Annotation, Finality, Modifiers, PatternModifiers, PatternModifiersGrammar,
};
use super::operators::{Mode, POSTFIX};
use super::patterns::{Components, ComponentsGrammar, RECORD_ANNOTATIONS};
use super::pretty::{Continuing, Tailed, Tree};
use super::recovered::{Recovering, Tail};
use super::selectors::{Rest, RestSelectors};
use super::types::{
    ANNOTATIONS, Annotated, BaseKind, BracketsOpt, Dimension, Ending, Refusing, Restriction,
    TYPE_ARGUMENTS, TYPE_OR_VOID, Type, TypeArguments, TypeOrVoid, UNTYPED, Unbracketed,
    Unrestricted,
};
use super::{Diagnostic, ParseError, Scan};
use crate::lexer::token::{Keyword, Punct, TokenKind};

#[derive(Clone)]
pub(crate) struct Selected {
    pub(crate) annotations: Vec<Annotation>,
    pub(crate) dot: Lexeme,
    pub(crate) type_annotations: Vec<Annotation>,
    pub(crate) name: Lexeme,
    pub(crate) arguments: Option<TypeArguments>,
}

#[derive(Clone)]
pub(crate) struct Bracketed {
    pub(crate) first: Dimension,
    pub(crate) dimensions: Vec<Dimension>,
}

#[derive(Clone, Default)]
pub(crate) struct TypeRest {
    pub(crate) selected: Vec<Selected>,
    pub(crate) bracketed: Option<Bracketed>,
}

#[derive(Clone)]
pub(crate) struct Referenced {
    pub(crate) rest: Vec<Rest>,
    pub(crate) postfixes: Vec<Lexeme>,
    pub(crate) continued: Option<Box<Operated>>,
}

enum Tailing {
    None,
    Parsed(Referenced),
    Recovered(Crashed),
}

enum Crashed {
    Innermost(Tail),
    Continued(Tail, Continued),
}

#[derive(Clone)]
pub(crate) enum TestedType {
    Void(Unrestricted<TypeOrVoid>),
    Type {
        ty: Unrestricted<Type>,
        arguments: Option<Box<TypeArguments>>,
        rest: TypeRest,
        referenced: Option<Referenced>,
    },
}

#[derive(Clone)]
pub(crate) struct Tested {
    pub(crate) modifiers: Modifiers,
    pub(crate) ty: TestedType,
}

#[derive(Clone)]
pub(crate) enum Target {
    Type(Box<Tested>),
    Binding(Box<Tested>, Lexeme),
    Record(Box<Tested>, Box<Components>),
}

#[derive(Clone, Copy)]
pub(super) struct TypeRestGrammar;

impl Grammar for TypeRestGrammar {
    type Output = (TypeRest, Option<Unbracketed>);
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (TypeRest, Option<Unbracketed>)> {
        self.gather(Vec::new(), input)
    }
}

impl TypeRestGrammar {
    fn gather<'a>(
        &self,
        mut selected: Vec<Selected>,
        input: Input<'a>,
    ) -> Ran<'a, (TypeRest, Option<Unbracketed>)> {
        let refused = |message: Message, rule: Rule, at: Input<'a>| Failure {
            reason: Reason::Failed(Proposition {
                message,
                rule,
                at: at.pos,
                severed: at.severed,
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
                        let ((close, (dimensions, unbracketed)), rest) =
                            Seq(RIGHT_BRACKET, BracketsOpt)
                                .run(inside)
                                .map_err(commit)?;
                        if let (Some(unbracketed), PushBack::Refused) =
                            (&unbracketed, rest.scan.pushback)
                        {
                            return Err(refused(
                                Message::IllegalStartOfType,
                                Rule::Earlier(unbracketed.first.at.at),
                                rest,
                            ));
                        }
                        Ok((
                            (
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
                                unbracketed,
                            ),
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
                let ((dot, (_, (type_annotations, (name, arguments)))), rest) = Seq(
                    DOT,
                    Seq(UNTYPED, Seq(ANNOTATIONS, Seq(Name, Opt(TYPE_ARGUMENTS)))),
                )
                .run(after)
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
            _ if let (Some(first), PushBack::Refused) =
                (annotations.first(), after.scan.pushback) =>
            {
                Err(refused(
                    Message::IllegalStartOfType,
                    Rule::Earlier(first.at.at),
                    after,
                ))
            }
            _ => Ok((
                (
                    TypeRest {
                        selected,
                        bracketed: None,
                    },
                    Unbracketed::read(annotations),
                ),
                after,
            )),
        }
    }
}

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
        let ((modifiers_at, (modifiers, ((at, split), ty))), rest) =
            Seq(Here, Seq(PatternModifiersGrammar, Seq(Here, TYPE_OR_VOID))).run(input)?;
        let ty = match (
            rest.current().map(|lexeme| lexeme.token.kind),
            ty.restriction(),
        ) {
            (Some(TokenKind::Punct(Punct::Dot)), _) | (_, Restriction::Unrestricted) => {
                Unrestricted(ty)
            }
            (_, Restriction::Var(_, name) | Restriction::Restricted(name)) => {
                return Cut(Fail(
                    Message::NotAllowedHere(name.word),
                    Rule::Earlier(name.at),
                    PhantomData,
                ))
                .run(rest);
            }
        };
        let mode = rest.scan.mode;
        let rest = Input {
            scan: Scan {
                mode: Mode::Lambdas,
                ..rest.scan
            },
            ..rest
        };
        let (modified, modifiers) = modifiers;
        let follows = |at: Input<'a>| {
            matches!(
                at.current().map(|lexeme| lexeme.token.kind),
                Some(
                    TokenKind::Identifier
                        | TokenKind::Keyword(Keyword::Underscore)
                        | TokenKind::Punct(Punct::LParen)
                )
            )
        };
        let reference = |first: Dimension, rest: Input<'a>| match rest
            .current()
            .map(|lexeme| lexeme.token.kind)
        {
            Some(TokenKind::Punct(Punct::ColonColon)) => {
                let referenced = Dimension {
                    annotations: Vec::new(),
                    ..first
                };
                match &modified {
                    PatternModifiers::Annotated(_, Finality::NotFinal) => {
                        match LoggingOverflow(Seq(RestSelectors, Many(POSTFIX))).run(rest) {
                            Ok((((rest_selectors, postfixes), logged), rest)) => {
                                let parsed = Referenced {
                                    rest: rest_selectors,
                                    postfixes,
                                    continued: None,
                                };
                                let tailed = match Opt(ContinuedGrammar).run(rest) {
                                    Ok((Some(continued), after)) if !follows(after) => Ok((
                                        (
                                            referenced,
                                            Tailing::Recovered(Crashed::Continued(
                                                Tail::from(&parsed),
                                                continued,
                                            )),
                                        ),
                                        after,
                                    )),
                                    Ok(_) => Opt(OperatedGrammar).run(rest).map_err(commit).map(
                                        |(operated, rest)| {
                                            (
                                                (
                                                    referenced,
                                                    Tailing::Parsed(Referenced {
                                                        continued: operated.map(Box::new),
                                                        ..parsed
                                                    }),
                                                ),
                                                rest,
                                            )
                                        },
                                    ),
                                    Err(failure) => Err(failure),
                                };
                                match (tailed, logged) {
                                    (Ok(((_, Tailing::Parsed(_)), after)), Some(logged))
                                        if follows(after) =>
                                    {
                                        Err(Failure {
                                            reason: Reason::Failed(logged),
                                            committed: true,
                                        })
                                    }
                                    (Err(_), Some(logged)) => Err(Failure {
                                        reason: Reason::Failed(logged),
                                        committed: true,
                                    }),
                                    (tailed, _) => tailed,
                                }
                            }
                            Err(failure) => {
                                match LoggingOverflow(Seq(Recovering, Opt(ContinuedGrammar)))
                                    .run(rest)
                                {
                                    Ok((((tail, continued), _), rest)) if !follows(rest) => {
                                        let crashed = match continued {
                                            None => Crashed::Innermost(tail),
                                            Some(continued) => Crashed::Continued(tail, continued),
                                        };
                                        Ok(((referenced, Tailing::Recovered(crashed)), rest))
                                    }
                                    Ok(_) | Err(_) => Err(failure),
                                }
                            }
                        }
                    }
                    PatternModifiers::None
                    | PatternModifiers::Final
                    | PatternModifiers::Annotated(_, Finality::Final) => {
                        let ((selectors, postfixes), rest) =
                            Seq(RestSelectors, Many(POSTFIX)).run(rest)?;
                        let (operated, rest) = Opt(OperatedGrammar).run(rest).map_err(commit)?;
                        Ok((
                            (
                                referenced,
                                Tailing::Parsed(Referenced {
                                    rest: selectors,
                                    postfixes,
                                    continued: operated.map(Box::new),
                                }),
                            ),
                            rest,
                        ))
                    }
                }
            }
            _ => Ok(((first, Tailing::None), rest)),
        };
        let failed = |message: Message, rule: Rule, (at, split): (usize, Option<usize>)| Failure {
            reason: Reason::Failed(Proposition {
                message,
                rule,
                at,
                severed: split,
            }),
            committed: true,
        };
        let crash = |ty: &TestedType, crashed: Option<&Crashed>, rest: Input<'a>| {
            let printed = String::from(Tree(ty, &rest.scan.scanned.text));
            let printed = match crashed {
                None => printed,
                Some(Crashed::Innermost(tail)) => {
                    String::from(Tailed(printed, &tail.innermost(), &rest.scan.scanned.text))
                }
                Some(Crashed::Continued(tail, continued)) => String::from(Continuing(
                    String::from(Tailed(printed, tail, &rest.scan.scanned.text)),
                    continued,
                    &rest.scan.scanned.text,
                )),
            };
            Failure {
                reason: Reason::Reported(ParseError::Unplaced(format!(
                    "Unexpected type tree: {} (...)",
                    printed
                        .split_once('\n')
                        .map_or(printed.as_str(), |(line, _)| line)
                ))),
                committed: true,
            }
        };
        let (ty, rest) = match ty.ending() {
            Ending::Void(void) => (TestedType::Void(void), rest),
            Ending::Closed {
                base: Unrestricted(base),
                first,
                dimensions,
            } => {
                let ((first, tailing), rest) = reference(first, rest)?;
                let tested = |referenced| TestedType::Type {
                    ty: Unrestricted(Type {
                        base,
                        dimensions: std::iter::once(first).chain(dimensions).collect(),
                    }),
                    arguments: None,
                    rest: TypeRest {
                        selected: Vec::new(),
                        bracketed: None,
                    },
                    referenced,
                };
                match tailing {
                    Tailing::None => (tested(None), rest),
                    Tailing::Parsed(referenced) => (tested(Some(referenced)), rest),
                    Tailing::Recovered(crashed) => {
                        return Err(crash(&tested(None), Some(&crashed), rest));
                    }
                }
            }
            Ending::Open(ty) => {
                let (arguments, rest) = match (&ty.0.base.kind, ty.0.dimensions.is_empty()) {
                    (BaseKind::Class(_), false) => Opt(Map(TYPE_ARGUMENTS, Box::new))
                        .run(rest)
                        .map_err(commit)?,
                    (_, _) => (None, rest),
                };
                let (
                    TypeRest {
                        selected,
                        bracketed,
                    },
                    rest,
                ) = Refusing(TypeRestGrammar, Message::IllegalStartOfType)
                    .run(rest)
                    .map_err(commit)?;
                let ((bracketed, tailing), rest) = match bracketed {
                    Some(Bracketed { first, dimensions }) => {
                        let ((first, tailing), rest) = reference(first, rest)?;
                        ((Some(Bracketed { first, dimensions }), tailing), rest)
                    }
                    None => ((None, Tailing::None), rest),
                };
                let tested = |referenced| TestedType::Type {
                    ty,
                    arguments,
                    rest: TypeRest {
                        selected,
                        bracketed,
                    },
                    referenced,
                };
                match tailing {
                    Tailing::None => (tested(None), rest),
                    Tailing::Parsed(referenced) => (tested(Some(referenced)), rest),
                    Tailing::Recovered(crashed) => {
                        return Err(crash(&tested(None), Some(&crashed), rest));
                    }
                }
            }
        };
        let rest = Input {
            scan: Scan { mode, ..rest.scan },
            ..rest
        };
        let tested = Box::new(Tested { modifiers, ty });
        match rest.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Identifier | TokenKind::Keyword(Keyword::Underscore)) => {
                let (name, rest) = IDENT_OR_UNDERSCORE.run(rest).map_err(commit)?;
                Ok((Target::Binding(tested, name), rest))
            }
            Some(TokenKind::Punct(Punct::LParen)) => {
                let (components, rest) = ComponentsGrammar.run(rest).map_err(commit)?;
                let annotated = match &tested.ty {
                    TestedType::Void(_) => Vec::new(),
                    TestedType::Type {
                        ty,
                        arguments,
                        rest,
                        referenced: _,
                    } => rest
                        .bracketed
                        .iter()
                        .flat_map(|bracketed| {
                            std::iter::once(&bracketed.first)
                                .chain(&bracketed.dimensions)
                                .flat_map(|dimension| &dimension.annotations)
                        })
                        .chain(
                            rest.selected
                                .iter()
                                .rev()
                                .flat_map(|selected| selected.type_annotations.iter()),
                        )
                        .chain(ty.annotations())
                        .chain(
                            arguments
                                .iter()
                                .flat_map(|arguments| arguments.annotations()),
                        )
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
                        reason: Reason::Reported(ParseError::Diagnostic(Diagnostic {
                            offset,
                            message: RECORD_ANNOTATIONS.to_owned(),
                        })),
                        committed: true,
                    }),
                    (PatternModifiers::Final, _) => Err(failed(
                        Message::ModifierNotAllowed("final"),
                        Rule::Current,
                        modifiers_at,
                    )),
                    (PatternModifiers::None, Some(annotation)) => Err(failed(
                        Message::RecordPatternAnnotations,
                        Rule::Earlier(annotation.at.at),
                        (at, split),
                    )),
                    (PatternModifiers::None, None) => {
                        Ok((Target::Record(tested, Box::new(components)), rest))
                    }
                }
            }
            _ => match (modified, &tested.ty) {
                (
                    PatternModifiers::Annotated(..),
                    TestedType::Type {
                        referenced:
                            Some(Referenced {
                                continued: Some(_), ..
                            }),
                        ..
                    },
                ) => Err(crash(&tested.ty, None, rest)),
                (
                    PatternModifiers::Annotated(..),
                    TestedType::Type {
                        ty,
                        arguments,
                        rest: type_rest,
                        referenced: Some(referenced),
                    },
                ) => Err(crash(
                    &TestedType::Type {
                        ty: ty.clone(),
                        arguments: arguments.clone(),
                        rest: type_rest.clone(),
                        referenced: None,
                    },
                    Some(&Crashed::Innermost(Tail::from(referenced))),
                    rest,
                )),
                (PatternModifiers::Final | PatternModifiers::Annotated(_, Finality::Final), _) => {
                    Err(failed(
                        Message::ModifierNotAllowed("final"),
                        Rule::Current,
                        (at, split),
                    ))
                }
                (
                    PatternModifiers::None | PatternModifiers::Annotated(_, Finality::NotFinal),
                    _,
                ) => Ok((Target::Type(tested), rest)),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Grammar, Input, Tail, Target, TestedType, TypeTestTarget};
    use crate::lexer::token::TokenKind;
    use crate::parser::literals::Overflow;
    use crate::parser::operators::Expression;
    use crate::parser::pretty;
    use crate::parser::projection::Tree;
    use crate::parser::{Diagnostic, ParseError};
    use crate::parser::{Parser, Scanned};

    #[test]
    fn when_innermost_with_each_reference_then_returns_it_without_trailing_field_selects_unless_postfixed()
     {
        let cases = [
            ("B<T>[]::m", "B<T>[]::m"),
            ("B<T>[]::m.x.y", "B<T>[]::m"),
            ("B<T>[]::m[0].x", "B<T>[]::m[0]"),
            ("B<T>[]::m.x()", "B<T>[]::m.x()"),
            ("B<T>[]::m.x.y()", "B<T>[]::m.x.y()"),
            ("B<T>[]::m.x++", "B<T>[]::m.x++"),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let input = Input {
                scan: Parser::from(&scanned).scan,
                pos: 0,
                severed: None,
                overflow: Overflow::Failing,
            };
            let Ok((Target::Type(tested), _)) = TypeTestTarget.run(input) else {
                panic!("the type test target reads: {source}");
            };
            let TestedType::Type {
                ty,
                arguments,
                rest,
                referenced: Some(referenced),
            } = tested.ty
            else {
                panic!("the type test target is a reference: {source}");
            };

            let printed = String::from(pretty::Tailed(
                String::from(pretty::Tree(
                    &TestedType::Type {
                        ty,
                        arguments,
                        rest,
                        referenced: None,
                    },
                    &scanned.text,
                )),
                &Tail::from(&referenced).innermost(),
                &scanned.text,
            ));

            assert_eq!(printed, expected, "{source}");
        }
    }

    #[test]
    fn when_tree_with_each_type_continued_by_operators_then_returns_it_as_javac_s_pretty_prints_it()
    {
        let cases = [
            (
                "@A B<T>[]::m + c instanceof F ? e : f = g h",
                "B<T>[]::m + c instanceof F ? e : f = g",
            ),
            ("@A B<T>[]::m += c = d h", "B<T>[]::m += (c = d)"),
            ("@A B<T>[]::m ? e : f = g h", "B<T>[]::m ? e : f = g"),
            ("@A B<T>[]::m = c += d h", "B<T>[]::m = c += d"),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let input = Input {
                scan: Parser::from(&scanned).scan,
                pos: 0,
                severed: None,
                overflow: Overflow::Failing,
            };
            let Ok((Target::Binding(tested, _), _)) = TypeTestTarget.run(input) else {
                panic!("the type test target is a binding: {source}");
            };

            let printed = String::from(pretty::Tree(&tested.ty, &scanned.text));

            assert_eq!(printed, expected, "{source}");
        }
    }

    type Case<'c> = (&'c str, Result<&'c str, (usize, &'c str)>);

    #[test]
    fn when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 118] = [
            (
                "a instanceof @A B<T>[]::m c",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers (Annotation (QualifiedName))) (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension)))))",
                ),
            ),
            (
                "a instanceof @A B<T>[]::m()",
                Err((13, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof R<int.@A x>(var y)",
                Err((19, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof R<int.x @A []>(var y)",
                Err((21, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof R<int.x<@A b>>(var y)",
                Err((21, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof B<T>[]::m",
                Ok(
                    "(InstanceOf (Name) (Modifiers) (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))))",
                ),
            ),
            (
                "a instanceof B[].x[]::m",
                Ok(
                    "(InstanceOf (Name) (Modifiers) (MethodReference (ArrayType (ClassType (ArrayType (ClassType) (Dimension))) (Dimension))))",
                ),
            ),
            (
                "a instanceof B<T>[]::m.n[0]::o",
                Ok(
                    "(InstanceOf (Name) (Modifiers) (MethodReference (ArrayAccess (FieldAccess (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension)))) (Literal))))",
                ),
            ),
            (
                "a instanceof B<T>[]::m++",
                Ok(
                    "(InstanceOf (Name) (Modifiers) (Postfix (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension)))))",
                ),
            ),
            (
                "a instanceof B<T>[]::m c",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers) (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension)))))",
                ),
            ),
            (
                "a instanceof B<T>[]::m()",
                Ok(
                    "(InstanceOf (Name) (RecordPattern (Modifiers) (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension)))))",
                ),
            ),
            (
                "a instanceof B<T>[] @A []::m",
                Ok(
                    "(InstanceOf (Name) (Modifiers) (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension) (Dimension (Annotation (QualifiedName))))))",
                ),
            ),
            (
                "a instanceof B<T> @A []::m",
                Ok(
                    "(InstanceOf (Name) (Modifiers) (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))))",
                ),
            ),
            (
                "a instanceof B<T>.C @A []::m",
                Ok(
                    "(InstanceOf (Name) (Modifiers) (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))))",
                ),
            ),
            (
                "a instanceof B<T> @A [] @C []::m",
                Ok(
                    "(InstanceOf (Name) (Modifiers) (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension) (Dimension (Annotation (QualifiedName))))))",
                ),
            ),
            (
                "a instanceof B<T> @A []::m()",
                Ok(
                    "(InstanceOf (Name) (RecordPattern (Modifiers) (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension)))))",
                ),
            ),
            (
                "a instanceof B[].x @A []::m",
                Ok(
                    "(InstanceOf (Name) (Modifiers) (MethodReference (ArrayType (ClassType (ArrayType (ClassType) (Dimension))) (Dimension))))",
                ),
            ),
            (
                "a instanceof B[].x @A []::m()",
                Ok(
                    "(InstanceOf (Name) (RecordPattern (Modifiers) (MethodReference (ArrayType (ClassType (ArrayType (ClassType) (Dimension))) (Dimension)))))",
                ),
            ),
            (
                "a instanceof @A final B[]",
                Err((22, "modifier final not allowed here")),
            ),
            (
                "a instanceof @A B<T>[]::m + m(2147483648 c)",
                Err((30, "integer number too large")),
            ),
            (
                "a instanceof @A B<T>[]::m + m(018 c)",
                Err((32, "illegal digit in an octal literal")),
            ),
            (
                "a instanceof @A B<T>[]::m + m(-0b12 c)",
                Err((32, "illegal digit in a binary literal")),
            ),
            (
                "a instanceof @A B<T>[]::m + m(1e999) + m(2147483648 c)",
                Err((30, "floating-point number too large")),
            ),
            (
                "a instanceof @A B<T>[]::m.n(2147483648) c",
                Err((28, "integer number too large")),
            ),
            (
                "a instanceof @A B<T>[]::m.n(2147483648)()",
                Err((28, "integer number too large")),
            ),
            (
                "a instanceof @A B<T>[]::m.n(2147483648) + c d",
                Err((28, "integer number too large")),
            ),
            (
                "a instanceof @A B<T>[]::m.n(2147483648) + m(c d)",
                Err((28, "integer number too large")),
            ),
            (
                "a instanceof @A B<T>[]::m.n(2147483648 c)",
                Err((28, "integer number too large")),
            ),
            (
                "a instanceof @A B<T>[]::m.this.n(2147483648) c",
                Err((
                    26,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "a instanceof @A B<T>[]::m + c d",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers (Annotation (QualifiedName))) (Binary (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))) (Name))))",
                ),
            ),
            (
                "a instanceof @A B<T>[]::m + c _",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers (Annotation (QualifiedName))) (Binary (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))) (Name))))",
                ),
            ),
            (
                "a instanceof @A B<T>[]::m + c d && e",
                Ok(
                    "(Binary (InstanceOf (Name) (TypePattern (Modifiers (Annotation (QualifiedName))) (Binary (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))) (Name)))) (Name))",
                ),
            ),
            (
                "a instanceof @A B<T>[]::m * c + e d",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers (Annotation (QualifiedName))) (Binary (Binary (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))) (Name)) (Name))))",
                ),
            ),
            (
                "a instanceof @A B<T>[]::m == c instanceof D e f",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers (Annotation (QualifiedName))) (Binary (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))) (InstanceOf (Name) (TypePattern (Modifiers) (ClassType))))))",
                ),
            ),
            (
                "a instanceof @A B<T>[]::m + c * e d",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers (Annotation (QualifiedName))) (Binary (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))) (Binary (Name) (Name)))))",
                ),
            ),
            (
                "a instanceof @A B<T>[]::m instanceof F f g",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers (Annotation (QualifiedName))) (InstanceOf (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))) (TypePattern (Modifiers) (ClassType)))))",
                ),
            ),
            (
                "a instanceof @A B<T>[]::m + c ? e : f d",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers (Annotation (QualifiedName))) (Conditional (Binary (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))) (Name)) (Name) (Name))))",
                ),
            ),
            (
                "a instanceof @A B<T>[]::m += c d",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers (Annotation (QualifiedName))) (Assignment (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))) (Name))))",
                ),
            ),
            (
                "a instanceof @A B<T>[]::m ? c : d e",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers (Annotation (QualifiedName))) (Conditional (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))) (Name) (Name))))",
                ),
            ),
            (
                "a instanceof @A B<T>[]::m = c d",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers (Annotation (QualifiedName))) (Assignment (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))) (Name))))",
                ),
            ),
            ("a instanceof @A B<T>[]::m ? c d e", Err((29, ": expected"))),
            (
                "a instanceof @A B<T>[]::m + * c d",
                Err((28, "illegal start of expression")),
            ),
            (
                "a instanceof B<T>[]::m + c d",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers) (Binary (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))) (Name))))",
                ),
            ),
            (
                "a instanceof B<T>[]::m + c _",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers) (Binary (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))) (Name))))",
                ),
            ),
            (
                "a instanceof B<T>[]::m + 1 (D d)",
                Ok(
                    "(InstanceOf (Name) (RecordPattern (Modifiers) (Binary (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))) (Literal)) (TypePattern (Modifiers) (ClassType))))",
                ),
            ),
            (
                "a instanceof final B<T>[]::m + c d",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers) (Binary (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))) (Name))))",
                ),
            ),
            (
                "a instanceof final @A B<T>[]::m + c d",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers (Annotation (QualifiedName))) (Binary (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))) (Name))))",
                ),
            ),
            (
                "a instanceof @A final B<T>[]::m + c d",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers (Annotation (QualifiedName))) (Binary (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))) (Name))))",
                ),
            ),
            (
                "a instanceof B<T>[]::m + c",
                Ok(
                    "(InstanceOf (Name) (Modifiers) (Binary (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))) (Name)))",
                ),
            ),
            ("a instanceof B<T>[]::m ? c d e", Err((26, ": expected"))),
            (
                "a instanceof B<T>[]::m + * c d",
                Err((25, "illegal start of expression")),
            ),
            (
                "a instanceof @A B<T>[]::m.this.<T>new C()",
                Err((
                    26,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "a instanceof @A B<T>[]::m.this c",
                Err((
                    26,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "a instanceof @A B<T>[]::m.this _",
                Err((
                    26,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "a instanceof @A B<T>[]::m.this(c) (d)",
                Err((
                    26,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "a instanceof B<T>[]::m.this",
                Err((
                    23,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "a instanceof @A B<T>[]::m.n(this.) c",
                Err((33, "<identifier> expected")),
            ),
            (
                "a instanceof B[]::m",
                Ok("(InstanceOf (Name) (Modifiers) (ArrayType (ClassType) (Dimension)))"),
            ),
            (
                "a instanceof B[]<T>",
                Ok(
                    "(InstanceOf (Name) (Modifiers) (ClassType (ArrayType (ClassType) (Dimension)) (TypeArguments (ClassType))))",
                ),
            ),
            (
                "a instanceof B[][]<T>.x",
                Ok(
                    "(InstanceOf (Name) (Modifiers) (ClassType (ClassType (ArrayType (ClassType) (Dimension) (Dimension)) (TypeArguments (ClassType)))))",
                ),
            ),
            (
                "a instanceof a.B[]<T>[]",
                Ok(
                    "(InstanceOf (Name) (Modifiers) (ArrayType (ClassType (ArrayType (ClassType) (Dimension)) (TypeArguments (ClassType))) (Dimension)))",
                ),
            ),
            (
                "a instanceof B[]<T> c",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers) (ClassType (ArrayType (ClassType) (Dimension)) (TypeArguments (ClassType)))))",
                ),
            ),
            (
                "a instanceof @A B[]<T> c",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers (Annotation (QualifiedName))) (ClassType (ArrayType (ClassType) (Dimension)) (TypeArguments (ClassType)))))",
                ),
            ),
            (
                "x instanceof @B B[]<T>",
                Ok(
                    "(InstanceOf (Name) (Modifiers (Annotation (QualifiedName))) (ClassType (ArrayType (ClassType) (Dimension)) (TypeArguments (ClassType))))",
                ),
            ),
            (
                "x instanceof @B B[]<T>.x",
                Ok(
                    "(InstanceOf (Name) (Modifiers (Annotation (QualifiedName))) (ClassType (ClassType (ArrayType (ClassType) (Dimension)) (TypeArguments (ClassType)))))",
                ),
            ),
            ("a instanceof B[]<>", Err((17, "illegal start of type"))),
            (
                "a instanceof int[]<T>",
                Err((21, "reached end of file while parsing")),
            ),
            (
                "a instanceof B[]<@A T>(c d)",
                Err((17, "annotations not allowed on record patterns")),
            ),
            (
                "a instanceof B[]<T>(c d)",
                Ok(
                    "(InstanceOf (Name) (RecordPattern (Modifiers) (ClassType (ArrayType (ClassType) (Dimension)) (TypeArguments (ClassType))) (TypePattern (Modifiers) (ClassType))))",
                ),
            ),
            (
                "a instanceof B[]<T>.x[]::m",
                Ok(
                    "(InstanceOf (Name) (Modifiers) (MethodReference (ArrayType (ClassType (ClassType (ArrayType (ClassType) (Dimension)) (TypeArguments (ClassType)))) (Dimension))))",
                ),
            ),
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
            (
                "a instanceof B[].x @A",
                Err((19, "reached end of file while parsing")),
            ),
            ("a instanceof B[].x[ b", Err((19, "']' expected"))),
            ("a instanceof B[].<T>x", Err((17, "illegal start of type"))),
            ("a instanceof B[].;", Err((17, "<identifier> expected"))),
            (
                "a instanceof B[] @A .x",
                Err((17, "reached end of file while parsing")),
            ),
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
                "a instanceof int _[]",
                Err((
                    17,
                    "the underscore keyword '_' is not allowed to be followed by brackets",
                )),
            ),
            (
                "a instanceof B(var _[])",
                Err((
                    19,
                    "the underscore keyword '_' is not allowed to be followed by brackets",
                )),
            ),
            (
                "a instanceof var[] x",
                Err((16, "'var' is not allowed here")),
            ),
            (
                "a instanceof var[].x var",
                Ok(
                    "(InstanceOf (Name) (TypePattern (Modifiers) (ClassType (ArrayType (ClassType) (Dimension)))))",
                ),
            ),
            (
                "a instanceof var[].x(int y)",
                Ok(
                    "(InstanceOf (Name) (RecordPattern (Modifiers) (ClassType (ArrayType (ClassType) (Dimension))) (TypePattern (Modifiers) (PrimitiveType))))",
                ),
            ),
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
                Ok("(InstanceOf (Name) (Modifiers) (ClassType))"),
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
                .read(Expression)
                .map(|read| parser.weave(Tree::from(read)).to_string());

            assert_eq!(
                result,
                expected
                    .map(str::to_owned)
                    .map_err(|(offset, message): (usize, &str)| {
                        ParseError::Diagnostic(Diagnostic {
                            offset,
                            message: message.to_owned(),
                        })
                    }),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_crash_around_the_first_formal_parameter_then_returns_javac_s_tree_of_it() {
        let cases = [
            (
                "class A { void f(@X(a instanceof @A B<T>[]::this) int c) { } }",
                "B<T>[]::this",
            ),
            (
                "class A { void f(@X(a instanceof @A B<T>[]::m + x[0].this()) int c) { } }",
                "B<T>[]::m + x[0].this()",
            ),
            (
                "class A { void f(@X(a instanceof @A B<T>[]::m + x.super.this) int c) { } }",
                "B<T>[]::m + x.super.this",
            ),
            (
                "class A { void f(@X(a instanceof @A B<T>[]::m.n((d) -> 1) + x[0].this()) int c) { } }",
                "B<T>[]::m.n((d)->1) + x[0].this()",
            ),
            (
                "class A { void f(@X(a instanceof @A B<T>[]::m.n((int d) -> 1) + x[0].this()) int c) { } }",
                "B<T>[]::m.n((int d)->1) + x[0].<error>()",
            ),
            (
                "class A { void f(@X(a instanceof @A B<T>[]::m + n((int d) -> 1)[0].this()) int c) { } }",
                "B<T>[]::m + n((int d)->1)[0].<error>()",
            ),
            (
                "class A { void f(int b, @X(a instanceof @A B<T>[]::m + x[0].this()) int c) { } }",
                "B<T>[]::m + x[0].<error>()",
            ),
            (
                "class A { void f(@X(a instanceof @A B<T>[]::m.this().assert()) int c) { } }",
                "B<T>[]::m.this().<error>()",
            ),
            (
                "class A { void f(@X(a instanceof @A B<T>[]::m + x.this.assert) int c) { } }",
                "B<T>[]::m + x.this.<error>",
            ),
            (
                "class A { void f(int b, @X(a instanceof @A B<T>[]::m[0].this().assert()) int c) { } }",
                "B<T>[]::m[0].<error>().<error>()",
            ),
        ];
        for (source, tree) in cases {
            let result = crate::parser::parse(source).map(|_| ());

            assert_eq!(
                result,
                Err(ParseError::Unplaced(format!(
                    "Unexpected type tree: {tree} (...)"
                ))),
                "{source}"
            );
        }
    }

    #[test]
    fn when_expression_with_an_annotated_type_test_ending_in_a_method_reference_then_returns_javac_s_crash()
     {
        let cases = [
            (
                "a instanceof @A B<T>[]::m",
                "Unexpected type tree: B<T>[]::m (...)",
            ),
            (
                "a instanceof @A final B<T>[]::m",
                "Unexpected type tree: B<T>[]::m (...)",
            ),
            (
                "a instanceof final @A B[].x[]::m.n",
                "Unexpected type tree: B[].x[]::m (...)",
            ),
            (
                "a instanceof @A B[].x[]::m;",
                "Unexpected type tree: B[].x[]::m (...)",
            ),
            (
                "a instanceof @A B<T,U>[]::<V>m",
                "Unexpected type tree: B<T, U>[]::<V>m (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n(a+b)[0]",
                "Unexpected type tree: B<T>[]::m.n(a + b)[0] (...)",
            ),
            (
                "a instanceof @A B<T>[]::m++",
                "Unexpected type tree: B<T>[]::m++ (...)",
            ),
            (
                "a instanceof @A B<T>[] @C []::m",
                "Unexpected type tree: B<T>[] @C []::m (...)",
            ),
            (
                "a instanceof @A B<T>.@C D[]::m",
                "Unexpected type tree: B<T>.@C D[]::m (...)",
            ),
            (
                "a instanceof @A B[]<T>[]::m",
                "Unexpected type tree: B[]<T>[]::m (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.x<T>",
                "Unexpected type tree: B<T>[]::m.x < T > (ERROR) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + c",
                "Unexpected type tree: B<T>[]::m + c (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.x < c",
                "Unexpected type tree: B<T>[]::m.x < c (...)",
            ),
            (
                "a instanceof @A B<T>[]::m ? c : d",
                "Unexpected type tree: B<T>[]::m ? c : d (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.+c",
                "Unexpected type tree: B<T>[]::m.<error> + c (...)",
            ),
            (
                "a instanceof @A B<T>[]::m +",
                "Unexpected type tree: B<T>[]::m + (ERROR) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + -",
                "Unexpected type tree: B<T>[]::m + -(ERROR) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + !",
                "Unexpected type tree: B<T>[]::m + !(ERROR) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m = ++",
                "Unexpected type tree: B<T>[]::m = ++(ERROR) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m ? c : ~",
                "Unexpected type tree: B<T>[]::m ? c : ~(ERROR) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m[-]",
                "Unexpected type tree: B<T>[]::m[-(ERROR)] (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + - -",
                "Unexpected type tree: B<T>[]::m + --(ERROR) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + - c",
                "Unexpected type tree: B<T>[]::m + -c (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + -1",
                "Unexpected type tree: B<T>[]::m + -1 (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + -2147483648",
                "Unexpected type tree: B<T>[]::m + -2147483648 (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + -99999999999",
                "Unexpected type tree: B<T>[]::m + (ERROR) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + -2147483649",
                "Unexpected type tree: B<T>[]::m + (ERROR) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + 2147483648",
                "Unexpected type tree: B<T>[]::m + (ERROR) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + - 2147483649",
                "Unexpected type tree: B<T>[]::m + (ERROR) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + -0x100000000",
                "Unexpected type tree: B<T>[]::m + -(ERROR) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + 1e999",
                "Unexpected type tree: B<T>[]::m + (ERROR) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + 1e-999",
                "Unexpected type tree: B<T>[]::m + (ERROR) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + 2147483648++",
                "Unexpected type tree: B<T>[]::m + (ERROR)++ (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + 2147483648 .a",
                "Unexpected type tree: B<T>[]::m + (ERROR).a (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + 2147483648[0]",
                "Unexpected type tree: B<T>[]::m + (ERROR)[0] (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + (2147483648)",
                "Unexpected type tree: B<T>[]::m + ((ERROR)) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + (c)",
                "Unexpected type tree: B<T>[]::m + (c) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + (c).d++",
                "Unexpected type tree: B<T>[]::m + (c).d++ (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + (2147483648).a[0]--",
                "Unexpected type tree: B<T>[]::m + ((ERROR)).a[0]-- (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + -(2147483648)",
                "Unexpected type tree: B<T>[]::m + -((ERROR)) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + ((c + 2147483648) * d)",
                "Unexpected type tree: B<T>[]::m + ((c + (ERROR)) * d) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + (int) c",
                "Unexpected type tree: B<T>[]::m + (int)c (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + (c) -> d",
                "Unexpected type tree: B<T>[]::m + (c)->d (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + @C() (a)::m + @C() (a)[0]::m + @C() (a).y::m",
                "Unexpected type tree: B<T>[]::m + @C (a)::m + @C (a)[0]::m + (a).@C y::m (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + @C x -> {}::m",
                "Unexpected type tree: B<T>[]::m + @C (x)->{ (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + (c = 2147483648)",
                "Unexpected type tree: B<T>[]::m + (c = (ERROR)) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + m(2147483648)",
                "Unexpected type tree: B<T>[]::m + m((ERROR)) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + (int) 2147483648",
                "Unexpected type tree: B<T>[]::m + (int)(ERROR) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + new int[2147483648]",
                "Unexpected type tree: B<T>[]::m + new int[(ERROR)] (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + (int) -2147483649",
                "Unexpected type tree: B<T>[]::m + (int)(ERROR) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n(2147483648)",
                "Unexpected type tree: B<T>[]::m.n((ERROR)) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m[m(2147483648)]",
                "Unexpected type tree: B<T>[]::m[m((ERROR))] (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n(2147483648).<T>x",
                "Unexpected type tree: B<T>[]::m.n((ERROR)).<T>x() (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.this.n(2147483648)",
                "Unexpected type tree: B<T>[]::m.<error>.n((ERROR)) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n(2147483648) + c",
                "Unexpected type tree: B<T>[]::m.n((ERROR)) + c (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + this(c)",
                "Unexpected type tree: B<T>[]::m + this(c) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + this(2147483648)",
                "Unexpected type tree: B<T>[]::m + this((ERROR)) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + yield(c)",
                "Unexpected type tree: B<T>[]::m + (ERROR) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + yield(2147483648)",
                "Unexpected type tree: B<T>[]::m + (ERROR) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m += c = d",
                "Unexpected type tree: B<T>[]::m += (c = d) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m ? c : d = e",
                "Unexpected type tree: B<T>[]::m ? c : d = e (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + c instanceof D",
                "Unexpected type tree: B<T>[]::m + c instanceof D (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + c instanceof D + d",
                "Unexpected type tree: (B<T>[]::m + c instanceof D) + d (...)",
            ),
            (
                "a instanceof @A B<T>[]::m == c instanceof D + d",
                "Unexpected type tree: B<T>[]::m == (c instanceof D) + d (...)",
            ),
            (
                "a instanceof @A B<T>[]::m * c instanceof D << d instanceof E - e * f",
                "Unexpected type tree: ((B<T>[]::m * c instanceof D) << d instanceof E) - e * f (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + f(c instanceof D + d)",
                "Unexpected type tree: B<T>[]::m + f((c instanceof D) + d) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + f(c == d instanceof D + d, e instanceof E * g instanceof G - h)",
                "Unexpected type tree: B<T>[]::m + f(c == (d instanceof D) + d, ((e instanceof E) * g instanceof G) - h) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + f(c instanceof D ? d instanceof E + e : g)",
                "Unexpected type tree: B<T>[]::m + f(c instanceof D ? (d instanceof E) + e : g) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m ? c d",
                "Unexpected type tree: B<T>[]::m ? c : d (...)",
            ),
            (
                "a instanceof @A final B<T>[]::m.x + c",
                "Unexpected type tree: B<T>[]::m.x + c (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + c instanceof final E<T>[]::n - f g",
                "Unexpected type tree: B<T>[]::m + c instanceof final E<T>[]::n - f g (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + c instanceof @D E<T>[]::n - f g",
                "Unexpected type tree: B<T>[]::m + c instanceof @D (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + c instanceof @D E<T>[]::n instanceof F f g",
                "Unexpected type tree: B<T>[]::m + c instanceof @D (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + c instanceof @D E<T>[]::n ? f : h g",
                "Unexpected type tree: B<T>[]::m + c instanceof @D (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + c instanceof @D E<T>[]::n = f g",
                "Unexpected type tree: B<T>[]::m + c instanceof @D (...)",
            ),
            (
                "a instanceof @A B<T>[]::m + c instanceof @D E<T>[]::n += f g",
                "Unexpected type tree: B<T>[]::m + c instanceof @D (...)",
            ),
            (
                "a instanceof @A B<T>[]::m[)",
                "Unexpected type tree: B<T>[]::m[(ERROR)] (...)",
            ),
            (
                "a instanceof @A B<T>[]::m[*]",
                "Unexpected type tree: B<T>[]::m[(ERROR) * (ERROR)] (...)",
            ),
            (
                "a instanceof @A B<T>[]::m[c + ]",
                "Unexpected type tree: B<T>[]::m[c + (ERROR)] (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.x.y",
                "Unexpected type tree: B<T>[]::m (...)",
            ),
            (
                "a instanceof @A B<T>[]::m[0].x",
                "Unexpected type tree: B<T>[]::m[0] (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.x()",
                "Unexpected type tree: B<T>[]::m.x() (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.x++",
                "Unexpected type tree: B<T>[]::m.x++ (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.this",
                "Unexpected type tree: B<T>[]::m (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.class",
                "Unexpected type tree: B<T>[]::m (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.<T>x",
                "Unexpected type tree: B<T>[]::m.<T>x() (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.super.x",
                "Unexpected type tree: B<T>[]::m.super() (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.x[]::n",
                "Unexpected type tree: B<T>[]::m.x[(ERROR)]::n (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.this()",
                "Unexpected type tree: B<T>[]::m.<error>() (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.<T>this",
                "Unexpected type tree: B<T>[]::m.<T><error>() (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.<T>super",
                "Unexpected type tree: B<T>[]::m.<T>super() (...)",
            ),
            (
                "a instanceof @A B<T>[]::m._",
                "Unexpected type tree: B<T>[]::m (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.enum(c)",
                "Unexpected type tree: B<T>[]::m.<error>(c) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.",
                "Unexpected type tree: B<T>[]::m (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.;",
                "Unexpected type tree: B<T>[]::m (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.@X.y",
                "Unexpected type tree: B<T>[]::m (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.(b)",
                "Unexpected type tree: B<T>[]::m.<error>(b) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m[].y",
                "Unexpected type tree: B<T>[]::m[(ERROR)] (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.this++",
                "Unexpected type tree: B<T>[]::m.<error>++ (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.this.<T>x(c)",
                "Unexpected type tree: B<T>[]::m.<error>.<T>x(c) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.this.<T>super(c)",
                "Unexpected type tree: B<T>[]::m.<error>.<T>super(c) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.this.new C()",
                "Unexpected type tree: B<T>[]::m.<error>.new C() (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.<T>x[]",
                "Unexpected type tree: B<T>[]::m.<T>x()[(ERROR)] (...)",
            ),
            (
                "a instanceof @A B[].x[]::m.this",
                "Unexpected type tree: B[].x[]::m (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.this[0]",
                "Unexpected type tree: B<T>[]::m.<error>[0] (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.this::n",
                "Unexpected type tree: B<T>[]::m.<error>::n (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.super(c)",
                "Unexpected type tree: B<T>[]::m.super(c) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.this.super(c)",
                "Unexpected type tree: B<T>[]::m.<error>.super(c) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n(b instanceof @X C c)",
                "Unexpected type tree: B<T>[]::m.n(b instanceof @X (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n(c.)",
                "Unexpected type tree: B<T>[]::m.n(c.<error>) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n(c.enum)",
                "Unexpected type tree: B<T>[]::m.n(c.<error>) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.this(c.)",
                "Unexpected type tree: B<T>[]::m.<error>(c.<error>) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n(c.super)",
                "Unexpected type tree: B<T>[]::m.n(c.super.<error>) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n(c.super.)",
                "Unexpected type tree: B<T>[]::m.n(c.super.<error>) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n(c.<T>d)",
                "Unexpected type tree: B<T>[]::m.n(c.d) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n(c.d(e.))",
                "Unexpected type tree: B<T>[]::m.n(c.d(e.<error>)) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n(c.<T>d(e.))",
                "Unexpected type tree: B<T>[]::m.n(c.<T>d(e.<error>)) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n(c.super.d(e.))",
                "Unexpected type tree: B<T>[]::m.n(c.super.d(e.<error>)) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n(c.d.f(e.))",
                "Unexpected type tree: B<T>[]::m.n(c.d.f(e.<error>)) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n(c(e.))",
                "Unexpected type tree: B<T>[]::m.n(c(e.<error>)) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n(c.super(e.))",
                "Unexpected type tree: B<T>[]::m.n(c.super(e.<error>)) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n(x -> x)",
                "Unexpected type tree: B<T>[]::m.n((x)->x) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n(() -> 1)",
                "Unexpected type tree: B<T>[]::m.n(()->1) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n(switch (x) { default -> 1; })",
                "Unexpected type tree: B<T>[]::m.n(switch (x) { (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n(new C() { void g() {} })",
                "Unexpected type tree: B<T>[]::m.n(new C(){ (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n(new int[0])",
                "Unexpected type tree: B<T>[]::m.n(new int[0]) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n((int x) -> x)",
                "Unexpected type tree: B<T>[]::m.n((int x)->x) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n((var x) -> x)",
                "Unexpected type tree: B<T>[]::m.n((x)->x) (...)",
            ),
            (
                "a instanceof @A B<T>[]::m.n((final int x, String... y) -> x)",
                "Unexpected type tree: B<T>[]::m.n((final int x, String... y)->x) (...)",
            ),
        ];
        for (plain, message) in cases {
            let (words, _) = Scanned::new(plain).expect(plain);
            let dropped = words
                .tokens
                .iter()
                .flat_map(|token| {
                    let behind = match token.kind {
                        TokenKind::Identifier | TokenKind::Keyword(_) => "\u{ad}",
                        _ => "",
                    };
                    [&plain[token.start..token.end], behind]
                })
                .collect::<String>();
            for source in [plain, &dropped] {
                let (scanned, _) = Scanned::new(source).expect(source);
                let mut parser = Parser::from(&scanned);

                let result = parser
                    .read(Expression)
                    .map(|read| parser.weave(Tree::from(read)).to_string());

                assert_eq!(
                    result,
                    Err(ParseError::Unplaced(message.to_owned())),
                    "{source}"
                );
            }
        }
    }
}
