use std::marker::PhantomData;

use super::Parser;
use super::blocks::{BlockStatementGrammar, Unclosed};
use super::deprecation::Deprecation;
use super::grammar::{
    AT, Accept, Ahead, Alt, Any, COMMA, Close, Cut, DOT, Fail, Failure, Grammar, IDENTIFIER, Input,
    Is, LEFT_BRACKET, Lexeme, Many, Map, Message, Miss, Name, Not, OneOf, Opt, Peek, Proposition,
    RIGHT_BRACKET, Ran, Reason, Rule, SEMICOLON, Seq,
};
use super::instanceof::TypeTestTarget;
use super::lambdas::{LambdaHead, RecoveredExplicitParameters};
use super::names::BasicTerm;
use super::operators::{
    ASSIGN as ASSIGNMENT, COLON, Conditional, Conditioned, INSTANCEOF, Operating, Operator,
    POSTFIX, PREFIX, QUESTION, SelectExpression, Stepped, Term, Unary, resolve,
};
use super::parens::{Analyzed, Parens, RIGHT_PAREN};
use super::projection::{Piece, Tree};
use super::selectors::{COLON_COLON, RestSelector};
use super::spelling::Spelling;
use super::syntax::NodeKind;
use super::types::{
    ARGUMENT, ArgumentType, DIMENSIONS, Dimension, PRIMITIVE, PushedSelection, Refusing, Selection,
    TYPE_OR_VOID, TypeGrammar, TypeOrVoidGrammar, UNRESTRICTED_SELECTED_TYPE_OR_VOID,
    UnrestrictedGrammar,
};
use crate::lexer::token::{Keyword, Punct, TokenKind};

pub(crate) enum Modified {
    No,
    Yes,
}

pub(super) enum Flagged {
    No,
    Placed,
    Unplaced,
}

pub(crate) enum PatternModifiers {
    None,
    Final,
    Annotated(usize, Finality),
}

pub(crate) enum Finality {
    Final,
    NotFinal,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Flag {
    Keyword(Keyword),
    Sealed,
    NonSealed,
    Enum,
    Interface,
    Annotation(usize),
}

const JAVAC_FLAG_ORDER: [(Flag, &str); 16] = [
    (Flag::Keyword(Keyword::Public), "public"),
    (Flag::Keyword(Keyword::Private), "private"),
    (Flag::Keyword(Keyword::Protected), "protected"),
    (Flag::Keyword(Keyword::Static), "static"),
    (Flag::Keyword(Keyword::Final), "final"),
    (Flag::Keyword(Keyword::Synchronized), "synchronized"),
    (Flag::Keyword(Keyword::Volatile), "volatile"),
    (Flag::Keyword(Keyword::Transient), "transient"),
    (Flag::Keyword(Keyword::Native), "native"),
    (Flag::Interface, "interface"),
    (Flag::Keyword(Keyword::Abstract), "abstract"),
    (Flag::Keyword(Keyword::Strictfp), "strictfp"),
    (Flag::Enum, "enum"),
    (Flag::Keyword(Keyword::Default), "default"),
    (Flag::Sealed, "sealed"),
    (Flag::NonSealed, "non-sealed"),
];

#[derive(Clone)]
pub(crate) struct QualifiedName {
    pub(crate) first: Lexeme,
    pub(crate) rest: Vec<(Lexeme, Lexeme)>,
}

#[derive(Clone)]
pub(crate) enum ElementValue {
    Annotation(Box<Annotation>),
    Array {
        open: Lexeme,
        elements: Elements,
        close: Lexeme,
    },
    Expression(Box<Conditioned>),
}

#[derive(Clone)]
pub(crate) enum Elements {
    Empty,
    Comma(Lexeme),
    Values {
        first: Box<ElementValue>,
        rest: Vec<(Lexeme, ElementValue)>,
        trailing: Option<Lexeme>,
    },
}

#[derive(Clone)]
pub(crate) enum Argument {
    Pair {
        name: Lexeme,
        assign: Lexeme,
        value: ElementValue,
    },
    Value(ElementValue),
}

#[derive(Clone)]
pub(crate) struct Arguments {
    pub(crate) open: Lexeme,
    pub(crate) listed: Option<(Argument, Vec<(Lexeme, Argument)>)>,
    pub(crate) close: Lexeme,
}

#[derive(Clone)]
pub(crate) struct UnclosedArguments {
    pub(crate) open: Lexeme,
    pub(crate) keyword: Lexeme,
    pub(crate) dimensions: Vec<Dimension>,
}

#[derive(Clone)]
pub(crate) struct Annotation {
    pub(crate) at: Lexeme,
    pub(crate) name: QualifiedName,
    pub(crate) arguments: AnnotationArguments,
}

#[derive(Clone)]
pub(crate) enum AnnotationArguments {
    Bare,
    Closed(Arguments),
    Unclosed(UnclosedArguments),
}

pub(crate) enum Argued<C, U> {
    Bare,
    Closed(C),
    Unclosed(U),
}

impl<'a> From<&'a Annotation> for Argued<&'a Arguments, &'a UnclosedArguments> {
    fn from(annotation: &'a Annotation) -> Self {
        match &annotation.arguments {
            AnnotationArguments::Bare => Argued::Bare,
            AnnotationArguments::Closed(closed) => Argued::Closed(closed),
            AnnotationArguments::Unclosed(unclosed) => Argued::Unclosed(unclosed),
        }
    }
}

#[derive(Clone)]
pub(crate) enum Modifier {
    Keyword(Lexeme),
    Annotation(Box<Annotation>),
}

#[derive(Default, Clone)]
pub(crate) struct Modifiers {
    pub(crate) modifiers: Vec<Modifier>,
    pub(crate) flags: Vec<Flag>,
}

const LAX_IDENTIFIER: OneOf = OneOf(&[
    TokenKind::Identifier,
    TokenKind::Keyword(Keyword::Underscore),
    TokenKind::Keyword(Keyword::Assert),
    TokenKind::Keyword(Keyword::Enum),
]);

const ASSIGN: OneOf = OneOf(&[TokenKind::Punct(Punct::Assign)]);

#[derive(Clone, Copy)]
pub(super) struct AnnotationGrammar;

impl Grammar for AnnotationGrammar {
    type Output = Annotation;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Annotation> {
        let ((at, name), after) = AnnotationHead.run(input)?;
        let (arguments, rest_input) = Opt(Map(
            Seq(
                Peek(Is(Accept::LeftParen)),
                Seq(
                    Is(Accept::LeftParen),
                    Seq(
                        Alt(
                            Map(Peek(Is(Accept::RightParen)), |()| None),
                            Map(
                                Seq(ArgumentGrammar, Many(Seq(COMMA, ArgumentGrammar))),
                                Some,
                            ),
                        ),
                        Is(Accept::RightParen),
                    ),
                ),
            ),
            |((), (open, (listed, close)))| Arguments {
                open,
                listed,
                close,
            },
        ))
        .run(after)?;
        Ok((
            Annotation {
                at,
                name,
                arguments: arguments.map_or(AnnotationArguments::Bare, AnnotationArguments::Closed),
            },
            rest_input,
        ))
    }
}

#[derive(Clone, Copy)]
struct AnnotationHead;

impl Grammar for AnnotationHead {
    type Output = (Lexeme, QualifiedName);
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (Lexeme, QualifiedName)> {
        let ((at, (first, rest)), after) = Seq(
            Any,
            Seq(
                Name,
                Many(Map(Seq(Peek(DOT), Seq(DOT, Name)), |((), segment)| segment)),
            ),
        )
        .run(input)?;
        Ok(((at, QualifiedName { first, rest }), after))
    }
}

#[derive(Clone, Copy)]
struct UnclosedAnnotation;

impl Grammar for UnclosedAnnotation {
    type Output = Annotation;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Annotation, Miss> {
        let ((at, name), after) = AnnotationHead.run(input)?;
        let (open, after) = Is(Accept::LeftParen).run(after)?;
        let ((keyword, dimensions), rest) = Seq(PRIMITIVE, DIMENSIONS).run(after)?;
        Ok((
            Annotation {
                at,
                name,
                arguments: AnnotationArguments::Unclosed(UnclosedArguments {
                    open,
                    keyword,
                    dimensions,
                }),
            },
            rest,
        ))
    }
}

#[derive(Clone, Copy)]
pub(super) struct TopLevelAnnotations;

impl Grammar for TopLevelAnnotations {
    type Output = Vec<Annotation>;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Vec<Annotation>> {
        Term(
            input.scan.mode,
            Many(Alt(
                Ahead(UnclosedAnnotation, Ahead(IDENTIFIER, Is(Accept::LeftParen))),
                Map(Seq(Peek(AT), AnnotationGrammar), |((), annotation)| {
                    annotation
                }),
            )),
        )
        .run(input)
    }
}

#[derive(Clone, Copy)]
struct ArgumentGrammar;

impl Grammar for ArgumentGrammar {
    type Output = Argument;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Argument> {
        Alt(
            Map(
                Seq(
                    Peek(Ahead(LAX_IDENTIFIER, ASSIGN)),
                    Seq(SelectExpression(Name), Seq(Any, ElementValueGrammar)),
                ),
                |((), (name, (assign, value)))| Argument::Pair {
                    name,
                    assign,
                    value,
                },
            ),
            Map(ElementValueGrammar, Argument::Value),
        )
        .run(input)
    }
}

#[derive(Clone, Copy)]
pub(super) struct ElementValueGrammar;

impl Grammar for ElementValueGrammar {
    type Output = ElementValue;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ElementValue> {
        match input.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Punct(Punct::At)) => Map(AnnotationGrammar, |annotation| {
                ElementValue::Annotation(Box::new(annotation))
            })
            .run(input),
            Some(TokenKind::Punct(Punct::LBrace)) => {
                let (open, after) = Any.run(input)?;
                let (elements, after) = elements(after)?;
                let (close, rest) = Alt(
                    Is(Accept::RightBrace),
                    Fail(
                        Message::AnnotationMissingElementValue,
                        Rule::PreviousEnd,
                        PhantomData,
                    ),
                )
                .run(after)?;
                Ok((
                    ElementValue::Array {
                        open,
                        elements,
                        close,
                    },
                    rest,
                ))
            }
            _ => Map(SelectExpression(Conditional(Unary, Unary)), |value| {
                ElementValue::Expression(Box::new(value))
            })
            .run(input),
        }
    }
}

const RECOVERED_NAME: Alt<OneOf, OneOf> =
    Alt(LAX_IDENTIFIER, OneOf(&[TokenKind::Keyword(Keyword::This)]));

const NEW: OneOf = OneOf(&[TokenKind::Keyword(Keyword::New)]);

const BRACKETS_SUFFIX: Opt<Seq<Is, Opt<Alt<Is, OneOf>>>> =
    Opt(Seq(DOT, Opt(Alt(Is(Accept::Class), LAX_IDENTIFIER))));

type RecoveredQualident =
    Seq<Opt<Alt<OneOf, OneOf>>, Many<Seq<Is, Seq<RecoveredAnnotations, Opt<OneOf>>>>>;

const RECOVERED_QUALIDENT: RecoveredQualident = Seq(
    Opt(Alt(LAX_IDENTIFIER, PRIMITIVE)),
    Many(Seq(DOT, Seq(RecoveredAnnotations, Opt(LAX_IDENTIFIER)))),
);

type RecoveredReference = Seq<
    OneOf,
    Seq<
        Opt<RecoveredTypeArguments<TypeOrVoidGrammar<TypeGrammar>>>,
        Opt<Alt<OneOf, Alt<OneOf, OneOf>>>,
    >,
>;

const RECOVERED_REFERENCE: RecoveredReference = Seq(
    COLON_COLON,
    Seq(
        Opt(RecoveredTypeArguments(TYPE_OR_VOID)),
        Opt(Alt(NEW, RECOVERED_NAME)),
    ),
);

const CLASS_OR_THIS: OneOf = OneOf(&[
    TokenKind::Keyword(Keyword::Class),
    TokenKind::Keyword(Keyword::This),
]);

const LITERAL: OneOf = OneOf(&[
    TokenKind::True,
    TokenKind::False,
    TokenKind::Null,
    TokenKind::IntegerLiteral,
    TokenKind::FloatingLiteral,
    TokenKind::CharLiteral,
    TokenKind::StringLiteral,
    TokenKind::TextBlock,
]);

const THIS: OneOf = OneOf(&[TokenKind::Keyword(Keyword::This)]);

const SUPER: OneOf = OneOf(&[TokenKind::Keyword(Keyword::Super)]);

const CLASS: OneOf = OneOf(&[TokenKind::Keyword(Keyword::Class)]);

const LEFT_BRACE: Is = Is(Accept::LeftBrace);

const DIMENSION: OneOf = OneOf(&[
    TokenKind::Punct(Punct::LBracket),
    TokenKind::Punct(Punct::At),
]);

const VOID: OneOf = OneOf(&[TokenKind::Keyword(Keyword::Void)]);

pub(super) const SWITCH: OneOf = OneOf(&[TokenKind::Keyword(Keyword::Switch)]);

const LESS: OneOf = OneOf(&[TokenKind::Punct(Punct::Lt)]);

const INCREMENT: OneOf = OneOf(&[
    TokenKind::Punct(Punct::PlusPlus),
    TokenKind::Punct(Punct::MinusMinus),
]);

const ARROW: Is = Is(Accept::Arrow);

const AMP: OneOf = OneOf(&[TokenKind::Punct(Punct::Amp)]);

const ELLIPSIS: OneOf = OneOf(&[TokenKind::Punct(Punct::Ellipsis)]);

#[derive(Clone, Copy)]
enum Expressed {
    Statement,
    Erroneous,
    Other(Lexeme),
    Undecided,
}

impl Operating for Expressed {
    type Operand = Expressed;
    type Target = ();
    fn operand(operand: Expressed) -> Self {
        operand
    }
    fn binary(_: Self, (operator, _): (Lexeme, u8), _: Self) -> Self {
        Expressed::Other(operator)
    }
    fn tested(_: Self, keyword: Lexeme, (): ()) -> Self {
        Expressed::Other(keyword)
    }
}

pub(super) enum Annotations {
    Unannotated,
    Annotated,
}

#[derive(Clone, Copy)]
pub(super) struct RecoveredAnnotations;

impl Grammar for RecoveredAnnotations {
    type Output = Annotations;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Annotations> {
        let (annotations, after) = Many(Seq(Peek(AT), RecoveredAnnotation)).run(input)?;
        Ok((
            match annotations.is_empty() {
                true => Annotations::Unannotated,
                false => Annotations::Annotated,
            },
            after,
        ))
    }
}

#[derive(Clone, Copy)]
struct RecoveredAnnotation;

impl Grammar for RecoveredAnnotation {
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        let (_, after) = Seq(
            Seq(
                Any,
                Seq(Opt(RECOVERED_NAME), Many(Seq(DOT, Opt(RECOVERED_NAME)))),
            ),
            Opt(Seq(
                Is(Accept::LeftParen),
                Seq(
                    Opt(Seq(
                        Not(TokenKind::Punct(Punct::RParen)),
                        Seq(RecoveredArgument, Many(Seq(COMMA, RecoveredArgument))),
                    )),
                    Opt(Is(Accept::RightParen)),
                ),
            )),
        )
        .run(input)?;
        Ok(((), after))
    }
}

#[derive(Clone, Copy)]
struct RecoveredArgument;

impl Grammar for RecoveredArgument {
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        Alt(
            Map(
                Seq(
                    Peek(Ahead(LAX_IDENTIFIER, ASSIGN)),
                    Seq(Any, Seq(Any, RecoveredValue)),
                ),
                |_| (),
            ),
            RecoveredValue,
        )
        .run(input)
    }
}

#[derive(Clone, Copy)]
struct RecoveredValue;

impl Grammar for RecoveredValue {
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        let right_brace = TokenKind::Punct(Punct::RBrace);
        match input.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Punct(Punct::At)) => RecoveredAnnotation.run(input),
            Some(TokenKind::Punct(Punct::LBrace)) => {
                let (_, after) = Seq(
                    Any,
                    Seq(
                        Alt(
                            Map(COMMA, |_| ()),
                            Map(
                                Opt(Seq(
                                    Not(right_brace),
                                    Seq(
                                        RecoveredValue,
                                        Seq(
                                            Many(Seq(
                                                Peek(Ahead(COMMA, Not(right_brace))),
                                                Seq(COMMA, RecoveredValue),
                                            )),
                                            Opt(COMMA),
                                        ),
                                    ),
                                )),
                                |_| (),
                            ),
                        ),
                        Opt(Is(Accept::RightBrace)),
                    ),
                )
                .run(input)?;
                Ok(((), after))
            }
            _ => Map(RecoveredTerm1, |_| ()).run(input),
        }
    }
}

#[derive(Clone, Copy)]
struct RecoveredTerm;

impl Grammar for RecoveredTerm {
    type Output = Expressed;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Expressed> {
        let ((expressed, assigned), after) =
            Seq(RecoveredTerm1, Opt(Seq(ASSIGNMENT, RecoveredTerm))).run(input)?;
        Ok((assigned.map_or(expressed, |_| Expressed::Statement), after))
    }
}

#[derive(Clone, Copy)]
struct RecoveredTerm1;

impl Grammar for RecoveredTerm1 {
    type Output = Expressed;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Expressed> {
        let ((expressed, conditional), after) = Seq(
            RecoveredTerm2,
            Opt(Seq(
                QUESTION,
                Seq(RecoveredTerm, Seq(Opt(COLON), RecoveredTerm1)),
            )),
        )
        .run(input)?;
        Ok((
            conditional.map_or(expressed, |(question, _)| Expressed::Other(question)),
            after,
        ))
    }
}

#[derive(Clone, Copy)]
struct RecoveredTerm2;

impl Grammar for RecoveredTerm2 {
    type Output = Expressed;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Expressed> {
        let ((expressed, steps), after) = Seq(
            RecoveredTerm3,
            Many(Alt(
                Map(
                    Seq(
                        INSTANCEOF,
                        Recovering(TypeTestTarget, Seq(RECOVERED_QUALIDENT, RecoveredBrackets)),
                    ),
                    |(instanceof, ())| Stepped::TypeTest(instanceof, ()),
                ),
                Map(Seq(Operator, RecoveredTerm3), |(operator, operand)| {
                    Stepped::Binary(operator, operand)
                }),
            )),
        )
        .run(input)?;
        Ok((resolve(expressed, steps), after))
    }
}

#[derive(Clone, Copy)]
struct Recovering<S, R>(S, R);

impl<S: Grammar, R: Grammar<Failure = Failure>> Grammar for Recovering<S, R> {
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        match self.0.run(input) {
            Ok((_, rest)) => Ok(((), rest)),
            Err(_) => self.1.run(input).map(|(_, rest)| ((), rest)),
        }
    }
}

#[derive(Clone, Copy)]
struct RecoveredTerm3;

impl Grammar for RecoveredTerm3 {
    type Output = Expressed;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Expressed> {
        let (expressed, after) = Opt(Alt(
            Map(Seq(INCREMENT, RecoveredTerm3), |_| Expressed::Statement),
            Alt(
                Map(Seq(PREFIX, RecoveredTerm3), |(operator, _)| {
                    Expressed::Other(operator)
                }),
                Map(
                    Alt(
                        Map(
                            Seq(
                                PRIMITIVE,
                                Seq(RecoveredBrackets, Seq(BRACKETS_SUFFIX, RecoveredRest)),
                            ),
                            |_| (),
                        ),
                        Alt(
                            RecoveredParens,
                            Alt(
                                Map(
                                    Seq(Peek(AT), Seq(RecoveredAnnotations, RecoveredTerm3)),
                                    |_| (),
                                ),
                                Alt(
                                    Map(
                                        Seq(
                                            Peek(Ahead(LAX_IDENTIFIER, ARROW)),
                                            RecoveredLambda(Seq(Any, ARROW)),
                                        ),
                                        |_| (),
                                    ),
                                    Alt(
                                        Map(
                                            Seq(
                                                Peek(LAX_IDENTIFIER),
                                                Recovering(Unary, Seq(Any, RecoveredSelectors)),
                                            ),
                                            |_| (),
                                        ),
                                        Alt(
                                            Map(
                                                Seq(Peek(NEW), Recovering(Unary, RecoveredCreator)),
                                                |_| (),
                                            ),
                                            Alt(
                                                Map(
                                                    Seq(
                                                        Peek(LITERAL),
                                                        Recovering(Unary, Seq(Any, RecoveredRest)),
                                                    ),
                                                    |_| (),
                                                ),
                                                Alt(
                                                    Map(
                                                        Seq(
                                                            Peek(THIS),
                                                            Recovering(
                                                                Unary,
                                                                Seq(
                                                                    Any,
                                                                    Seq(
                                                                        Opt(RecoveredArguments),
                                                                        RecoveredRest,
                                                                    ),
                                                                ),
                                                            ),
                                                        ),
                                                        |_| (),
                                                    ),
                                                    Alt(
                                                        Map(
                                                            Seq(
                                                                Peek(SUPER),
                                                                Recovering(
                                                                    Unary,
                                                                    Seq(
                                                                        Any,
                                                                        Seq(
                                                                            RecoveredSuperSuffix,
                                                                            RecoveredRest,
                                                                        ),
                                                                    ),
                                                                ),
                                                            ),
                                                            |_| (),
                                                        ),
                                                        Alt(
                                                            Map(
                                                                Seq(
                                                                    VOID,
                                                                    Opt(Seq(
                                                                        Peek(DOT),
                                                                        Seq(
                                                                            BRACKETS_SUFFIX,
                                                                            RecoveredRest,
                                                                        ),
                                                                    )),
                                                                ),
                                                                |_| (),
                                                            ),
                                                            Map(
                                                                Seq(Peek(SWITCH), Cut(Unary)),
                                                                |_| (),
                                                            ),
                                                        ),
                                                    ),
                                                ),
                                            ),
                                        ),
                                    ),
                                ),
                            ),
                        ),
                    ),
                    |_| Expressed::Undecided,
                ),
            ),
        ))
        .run(input)?;
        Ok((expressed.unwrap_or(Expressed::Erroneous), after))
    }
}

type RecoveredCastType = Recovering<
    UnrestrictedGrammar<Refusing<PushedSelection>, Selection, ArgumentType>,
    Seq<RecoveredQualident, RecoveredBrackets>,
>;

const RECOVERED_CAST_TYPE: RecoveredCastType = Recovering(
    UNRESTRICTED_SELECTED_TYPE_OR_VOID,
    Seq(RECOVERED_QUALIDENT, RecoveredBrackets),
);

#[derive(Clone, Copy)]
struct RecoveredParens;

impl Grammar for RecoveredParens {
    type Output = ();
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (), Miss> {
        let (parens, _) = Analyzed.run(input)?;
        Ok(match parens {
            Parens::Parenthesized => Map(
                Seq(
                    Is(Accept::LeftParen),
                    Seq(RecoveredTerm, Seq(Opt(RIGHT_PAREN), RecoveredRest)),
                ),
                |_| (),
            )
            .run(input),
            Parens::Cast => Map(
                Seq(
                    Is(Accept::LeftParen),
                    Seq(
                        Seq(RECOVERED_CAST_TYPE, Many(Seq(AMP, RECOVERED_CAST_TYPE))),
                        Seq(Opt(RIGHT_PAREN), RecoveredTerm3),
                    ),
                ),
                |_| (),
            )
            .run(input),
            Parens::ExplicitLambda(_) => RecoveredLambda(Seq(
                RecoveredExplicitParameters(RecoveredFormalParameter),
                Opt(ARROW),
            ))
            .run(input),
            Parens::ImplicitLambda(implicitly) => {
                RecoveredLambda(LambdaHead(implicitly.into())).run(input)
            }
        }?)
    }
}

#[derive(Clone, Copy)]
struct RecoveredLambda<H>(H);

impl<H: Grammar<Failure = Failure> + Copy> Grammar for RecoveredLambda<H> {
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        Recovering(
            Unary,
            Seq(
                self.0,
                Alt(
                    Map(Seq(Peek(LEFT_BRACE), RecoveredBlock), |_| ()),
                    Map(RecoveredTerm, |_| ()),
                ),
            ),
        )
        .run(input)
    }
}

#[derive(Clone, Copy)]
struct RecoveredFormalParameter;

impl Grammar for RecoveredFormalParameter {
    type Output = Option<Lexeme>;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Option<Lexeme>> {
        let ((_, (_, (name, ()))), after) = Seq(
            ModifiersGrammar,
            Seq(
                Seq(RECOVERED_CAST_TYPE, Opt(ELLIPSIS)),
                Seq(Opt(LAX_IDENTIFIER), RecoveredBrackets),
            ),
        )
        .run(input)?;
        Ok((name, after))
    }
}

#[derive(Clone, Copy)]
struct RecoveredBlock;

impl Grammar for RecoveredBlock {
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        let (_, after) = Seq(
            LEFT_BRACE,
            Seq(
                Many(Seq(Unclosed, Cut(RecoveredBlockStatement))),
                Opt(Is(Accept::RightBrace)),
            ),
        )
        .run(input)?;
        Ok(((), after))
    }
}

#[derive(Clone, Copy)]
struct RecoveredBlockStatement;

impl Grammar for RecoveredBlockStatement {
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        match BlockStatementGrammar.run(input) {
            Ok((_, rest)) => Ok(((), rest)),
            Err(strict) => {
                let (expressed, after) = RecoveredTerm.run(input)?;
                match expressed {
                    Expressed::Statement | Expressed::Erroneous => {
                        Map(SEMICOLON, |_| ()).run(after)
                    }
                    Expressed::Other(term) => Err(Failure {
                        reason: Reason::Logged(Proposition {
                            message: Message::NotAStatement,
                            rule: Rule::Current,
                            at: term.at,
                            severed: None,
                        }),
                        committed: true,
                    }),
                    Expressed::Undecided => Err(strict),
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct RecoveredTypeArguments<A>(A);

impl<A: Grammar + Clone> Grammar for RecoveredTypeArguments<A> {
    type Output = ();
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (), Miss> {
        let (_, after) = Seq(
            LESS,
            Seq(
                Seq(Opt(self.0.clone()), Many(Seq(COMMA, Opt(self.0.clone())))),
                Opt(Close),
            ),
        )
        .run(input)?;
        Ok(((), after))
    }
}

#[derive(Clone, Copy)]
struct RecoveredInnerCreator;

impl Grammar for RecoveredInnerCreator {
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        let (_, after) = Seq(
            Seq(Any, Any),
            Seq(
                Opt(RecoveredTypeArguments(TYPE_OR_VOID)),
                Seq(
                    RecoveredAnnotations,
                    Seq(
                        Opt(RECOVERED_NAME),
                        Seq(
                            Opt(RecoveredTypeArguments(TYPE_OR_VOID)),
                            Opt(RecoveredArguments),
                        ),
                    ),
                ),
            ),
        )
        .run(input)?;
        Ok(((), after))
    }
}

#[derive(Clone, Copy)]
struct RecoveredSuperSuffix;

impl Grammar for RecoveredSuperSuffix {
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        Alt(
            RecoveredArguments,
            Alt(
                Map(RECOVERED_REFERENCE, |_| ()),
                Map(
                    Seq(
                        Opt(DOT),
                        Seq(
                            Opt(RecoveredTypeArguments(TYPE_OR_VOID)),
                            Seq(Opt(RECOVERED_NAME), Opt(RecoveredArguments)),
                        ),
                    ),
                    |_| (),
                ),
            ),
        )
        .run(input)
    }
}

#[derive(Clone, Copy)]
struct RecoveredRest;

impl Grammar for RecoveredRest {
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        let selector = Alt(
            Map(
                Seq(LEFT_BRACKET, Seq(RecoveredTerm, Opt(RIGHT_BRACKET))),
                |_| (),
            ),
            Alt(
                Map(RECOVERED_REFERENCE, |_| ()),
                Alt(
                    Map(
                        Seq(
                            Peek(Ahead(DOT, NEW)),
                            Recovering(RestSelector, RecoveredInnerCreator),
                        ),
                        |_| (),
                    ),
                    Map(
                        Seq(
                            DOT,
                            Seq(
                                Opt(RecoveredTypeArguments(TYPE_OR_VOID)),
                                Alt(
                                    Map(Seq(SUPER, Opt(RecoveredArguments)), |_| ()),
                                    Map(
                                        Seq(
                                            Opt(Alt(RECOVERED_NAME, CLASS)),
                                            Opt(RecoveredArguments),
                                        ),
                                        |_| (),
                                    ),
                                ),
                            ),
                        ),
                        |_| (),
                    ),
                ),
            ),
        );
        let step = Alt(
            Map(Seq(Peek(Ahead(DOT, AT)), DOT), |_| ()),
            Map(Seq(selector, RecoveredRest), |_| ()),
        );
        let (annotations, annotated) = RecoveredAnnotations.run(input)?;
        match annotations {
            Annotations::Annotated => Map(Opt(step), |_| ()).run(annotated),
            Annotations::Unannotated => Alt(step, Map(Many(POSTFIX), |_| ())).run(annotated),
        }
    }
}

#[derive(Clone, Copy)]
struct RecoveredSelectors;

impl Grammar for RecoveredSelectors {
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        let indexed = Map(
            Seq(
                LEFT_BRACKET,
                Alt(
                    Map(
                        Seq(
                            RIGHT_BRACKET,
                            Seq(RecoveredBrackets, Seq(BRACKETS_SUFFIX, RecoveredRest)),
                        ),
                        |_| (),
                    ),
                    Map(
                        Seq(RecoveredTerm, Seq(Opt(RIGHT_BRACKET), RecoveredRest)),
                        |_| (),
                    ),
                ),
            ),
            |_| (),
        );
        let (annotations, annotated) = RecoveredAnnotations.run(input)?;
        match annotations {
            Annotations::Annotated => Map(Opt(indexed), |_| ()).run(annotated),
            Annotations::Unannotated => Alt(
                indexed,
                Alt(
                    Map(Seq(RecoveredArguments, RecoveredRest), |_| ()),
                    Alt(
                        Map(
                            Seq(
                                Peek(Ahead(DOT, NEW)),
                                Seq(
                                    Recovering(RestSelector, RecoveredInnerCreator),
                                    RecoveredRest,
                                ),
                            ),
                            |_| (),
                        ),
                        Alt(
                            Map(
                                Seq(
                                    Peek(Ahead(DOT, CLASS_OR_THIS)),
                                    Seq(Seq(Any, Any), RecoveredRest),
                                ),
                                |_| (),
                            ),
                            Alt(
                                Map(Seq(Peek(Ahead(DOT, AT)), Any), |_| ()),
                                Alt(RecoveredSelect, RecoveredRest),
                            ),
                        ),
                    ),
                ),
            )
            .run(annotated),
        }
    }
}

#[derive(Clone, Copy)]
struct RecoveredSelect;

impl Grammar for RecoveredSelect {
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        let ((_, typed), after) = Seq(DOT, Opt(RecoveredTypeArguments(TYPE_OR_VOID))).run(input)?;
        let superclass = Map(Seq(SUPER, Seq(RecoveredSuperSuffix, RecoveredRest)), |_| ());
        match typed {
            None => Alt(
                superclass,
                Map(Seq(Opt(LAX_IDENTIFIER), RecoveredSelectors), |_| ()),
            )
            .run(after),
            Some(()) => Alt(
                superclass,
                Map(
                    Seq(
                        Opt(LAX_IDENTIFIER),
                        Alt(
                            Map(Seq(Peek(Ahead(DOT, IDENTIFIER)), DOT), |_| ()),
                            RecoveredSelectors,
                        ),
                    ),
                    |_| (),
                ),
            )
            .run(after),
        }
    }
}

#[derive(Clone, Copy)]
struct RecoveredCreator;

impl Grammar for RecoveredCreator {
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        let (_, after) = Seq(
            Seq(Any, RecoveredAnnotations),
            Seq(
                Alt(
                    Map(Seq(PRIMITIVE, RecoveredArrayCreatorRest), |_| ()),
                    Map(
                        Seq(
                            Seq(
                                Opt(LAX_IDENTIFIER),
                                Seq(
                                    Opt(RecoveredTypeArguments(ARGUMENT)),
                                    Many(Seq(
                                        DOT,
                                        Seq(
                                            RecoveredAnnotations,
                                            Seq(
                                                Opt(LAX_IDENTIFIER),
                                                Opt(RecoveredTypeArguments(ARGUMENT)),
                                            ),
                                        ),
                                    )),
                                ),
                            ),
                            Alt(
                                Map(Seq(Peek(DIMENSION), RecoveredArrayCreatorRest), |_| ()),
                                Map(Opt(RecoveredArguments), |_| ()),
                            ),
                        ),
                        |_| (),
                    ),
                ),
                RecoveredRest,
            ),
        )
        .run(input)?;
        Ok(((), after))
    }
}

#[derive(Clone, Copy)]
struct RecoveredArrayCreatorRest;

impl Grammar for RecoveredArrayCreatorRest {
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        let (_, after) = Seq(
            RecoveredAnnotations,
            Seq(
                Opt(LEFT_BRACKET),
                Alt(
                    Map(
                        Seq(
                            RIGHT_BRACKET,
                            Seq(RecoveredBrackets, Opt(RecoveredInitializer)),
                        ),
                        |_| (),
                    ),
                    Map(
                        Seq(
                            RecoveredTerm,
                            Seq(
                                Opt(RIGHT_BRACKET),
                                Seq(
                                    Many(Seq(
                                        Peek(DIMENSION),
                                        Seq(
                                            RecoveredAnnotations,
                                            Seq(
                                                Any,
                                                Alt(
                                                    Map(
                                                        Seq(RIGHT_BRACKET, RecoveredBrackets),
                                                        |_| (),
                                                    ),
                                                    Map(
                                                        Seq(RecoveredTerm, Opt(RIGHT_BRACKET)),
                                                        |_| (),
                                                    ),
                                                ),
                                            ),
                                        ),
                                    )),
                                    Opt(RecoveredInitializer),
                                ),
                            ),
                        ),
                        |_| (),
                    ),
                ),
            ),
        )
        .run(input)?;
        Ok(((), after))
    }
}

#[derive(Clone, Copy)]
struct RecoveredInitializer;

impl Grammar for RecoveredInitializer {
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        let right_brace = TokenKind::Punct(Punct::RBrace);
        let element = Alt(
            Map(Seq(Peek(LEFT_BRACE), RecoveredInitializer), |_| ()),
            Map(RecoveredTerm, |_| ()),
        );
        let (_, after) = Seq(
            LEFT_BRACE,
            Seq(
                Alt(
                    Map(COMMA, |_| ()),
                    Map(
                        Opt(Seq(
                            Not(right_brace),
                            Seq(
                                element,
                                Many(Seq(COMMA, Opt(Seq(Not(right_brace), element)))),
                            ),
                        )),
                        |_| (),
                    ),
                ),
                Opt(Is(Accept::RightBrace)),
            ),
        )
        .run(input)?;
        Ok(((), after))
    }
}

#[derive(Clone, Copy)]
struct RecoveredArguments;

impl Grammar for RecoveredArguments {
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        let (_, after) = Seq(
            Is(Accept::LeftParen),
            Seq(
                Opt(Seq(
                    Not(TokenKind::Punct(Punct::RParen)),
                    Seq(RecoveredTerm, Many(Seq(COMMA, RecoveredTerm))),
                )),
                Opt(RIGHT_PAREN),
            ),
        )
        .run(input)?;
        Ok(((), after))
    }
}

#[derive(Clone, Copy)]
struct RecoveredBrackets;

impl Grammar for RecoveredBrackets {
    type Output = ();
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ()> {
        let (_, after) = Seq(
            RecoveredAnnotations,
            Opt(Seq(
                LEFT_BRACKET,
                Seq(Opt(RIGHT_BRACKET), RecoveredBrackets),
            )),
        )
        .run(input)?;
        Ok(((), after))
    }
}

fn elements(input: Input<'_>) -> Ran<'_, Elements> {
    match input.current().map(|lexeme| lexeme.token.kind) {
        Some(TokenKind::Punct(Punct::RBrace)) => Ok((Elements::Empty, input)),
        Some(TokenKind::Punct(Punct::Comma)) => Map(Any, Elements::Comma).run(input),
        _ => {
            let (first, rest) = ElementValueGrammar.run(input)?;
            listed(first, Vec::new(), rest)
        }
    }
}

fn listed(
    first: ElementValue,
    mut rest: Vec<(Lexeme, ElementValue)>,
    input: Input<'_>,
) -> Ran<'_, Elements> {
    let (comma, after) = Opt(COMMA).run(input)?;
    match (comma, after.current().map(|lexeme| lexeme.token.kind)) {
        (Some(comma), Some(TokenKind::Punct(Punct::RBrace))) => Ok((
            Elements::Values {
                first: Box::new(first),
                rest,
                trailing: Some(comma),
            },
            after,
        )),
        (Some(comma), _) => {
            let (value, after) = ElementValueGrammar.run(after)?;
            rest.push((comma, value));
            listed(first, rest, after)
        }
        (None, _) => Ok((
            Elements::Values {
                first: Box::new(first),
                rest,
                trailing: None,
            },
            after,
        )),
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Sealed {
    Sealed,
    NonSealed,
}

pub(super) fn annotation_end(parser: &Parser, at: usize) -> usize {
    match parser.kind(at + 1) {
        TokenKind::Punct(Punct::Dot) => annotation_end(parser, at + 2),
        TokenKind::Punct(Punct::LParen) => parser
            .scan
            .scanned
            .closing
            .get(parser.pos + at + 1)
            .copied()
            .flatten()
            .map_or(
                parser.scan.scanned.significant.len() - parser.pos,
                |close| close - parser.pos,
            ),
        _ => at,
    }
}

pub(super) fn sealed_modifier(parser: &Parser) -> Option<(Sealed, usize)> {
    let scanned = parser.scan.scanned;
    match parser.token(0) {
        Some(word) if Spelling(word, scanned) == "sealed" => Some((Sealed::Sealed, 1)),
        Some(non) if Spelling(non, scanned) == "non" => match parser.kind(1) {
            TokenKind::Punct(Punct::Minus) => match (parser.token(1), parser.token(2)) {
                (Some(minus), Some(sealed))
                    if non.end == minus.start
                        && minus.end == sealed.start
                        && Spelling(sealed, scanned) == "sealed" =>
                {
                    Some((Sealed::NonSealed, 3))
                }
                _ => None,
            },
            _ => None,
        },
        _ => None,
    }
}

fn sealing(parser: &Parser) -> Option<Sealed> {
    let (sealed, next) = sealed_modifier(parser)?;
    let following = Parser {
        scan: parser.scan,
        pos: parser.pos + next,
        raw: 0,
        severed: parser.severed,
    };
    match (following.kind(0), sealed) {
        (
            TokenKind::Keyword(
                Keyword::Public
                | Keyword::Protected
                | Keyword::Private
                | Keyword::Abstract
                | Keyword::Static
                | Keyword::Final
                | Keyword::Strictfp
                | Keyword::Class
                | Keyword::Interface
                | Keyword::Enum,
            ),
            _,
        )
        | (TokenKind::Punct(Punct::At), Sealed::NonSealed) => Some(sealed),
        (TokenKind::Punct(Punct::At), Sealed::Sealed) => match following.kind(1) {
            TokenKind::Keyword(Keyword::Interface) => None,
            _ => Some(sealed),
        },
        (_, _) => sealed_modifier(&following).map(|_| sealed),
    }
}

impl Modifiers {
    pub(super) fn unmodified(self, input: Input<'_>) -> Result<Modifiers, Failure> {
        let refused = JAVAC_FLAG_ORDER
            .iter()
            .find(|(flag, _)| self.flags.contains(flag));
        match refused {
            Some((_, name)) => Fail(
                Message::ModifierNotAllowed(name),
                Rule::Current,
                PhantomData,
            )
            .run(input)
            .map(|(modifiers, _)| modifiers),
            None => Ok(self),
        }
    }

    fn final_only(self, after: Input<'_>) -> Result<Modifiers, Failure> {
        let (declared, refused_at) = match after.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Keyword(Keyword::Enum)) => (Some(Flag::Enum), after.pos),
            Some(TokenKind::Keyword(Keyword::Interface)) => (Some(Flag::Interface), after.pos),
            Some(TokenKind::Punct(Punct::At)) => (Some(Flag::Interface), after.pos + 1),
            _ => (None, after.pos),
        };
        let refused = JAVAC_FLAG_ORDER.iter().find(|(flag, _)| {
            *flag != Flag::Keyword(Keyword::Final)
                && (self.flags.contains(flag) || declared == Some(*flag))
        });
        match refused {
            Some((_, name)) => Err(Failure {
                reason: Reason::Failed(Proposition {
                    message: Message::ModifierNotAllowed(name),
                    rule: Rule::Earlier(refused_at),
                    at: after.pos,
                    severed: after.severed,
                }),
                committed: true,
            }),
            None => Ok(self),
        }
    }

    #[inline(never)]
    pub(super) fn flagged(&self, deprecation: Deprecation, next: Option<TokenKind>) -> Flagged {
        let flagged = self
            .flags
            .iter()
            .any(|flag| !matches!(flag, Flag::Annotation(_)))
            || matches!(
                next,
                Some(
                    TokenKind::Keyword(Keyword::Enum | Keyword::Interface)
                        | TokenKind::Punct(Punct::At)
                )
            )
            || deprecation == Deprecation::Deprecated;
        match (flagged, self.modified(), next) {
            (false, _, _) => Flagged::No,
            (true, Modified::Yes, _) | (true, Modified::No, Some(TokenKind::Punct(Punct::At))) => {
                Flagged::Placed
            }
            (true, Modified::No, _) => Flagged::Unplaced,
        }
    }

    #[inline(never)]
    fn classified(self, after: Input<'_>) -> Ran<'_, (PatternModifiers, Modifiers)> {
        let modifiers = self.final_only(after)?;
        let annotation = modifiers.flags.iter().find_map(|flag| match flag {
            Flag::Annotation(offset) => Some(*offset),
            Flag::Keyword(_) | Flag::Sealed | Flag::NonSealed | Flag::Enum | Flag::Interface => {
                None
            }
        });
        let classified = match (
            annotation,
            modifiers.flags.contains(&Flag::Keyword(Keyword::Final)),
        ) {
            (Some(offset), true) => PatternModifiers::Annotated(offset, Finality::Final),
            (Some(offset), false) => PatternModifiers::Annotated(offset, Finality::NotFinal),
            (None, true) => PatternModifiers::Final,
            (None, false) => PatternModifiers::None,
        };
        Ok(((classified, modifiers), after))
    }
}

#[derive(Clone, Copy)]
pub(super) struct ModifiersGrammar;

impl Grammar for ModifiersGrammar {
    type Output = Modifiers;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Modifiers> {
        gathered(
            Modifiers {
                modifiers: Vec::new(),
                flags: Vec::new(),
            },
            input,
        )
    }
}

fn gathered(mut read: Modifiers, input: Input<'_>) -> Ran<'_, Modifiers> {
    let parser = Parser {
        scan: input.scan,
        pos: input.pos,
        raw: 0,
        severed: input.severed,
    };
    let (flag, lexemes, rest) = match parser.kind(0) {
        TokenKind::Punct(Punct::At) => match parser.kind(1) {
            TokenKind::Keyword(Keyword::Interface) => return Ok((read, input)),
            _ => {
                let start = input
                    .current()
                    .map_or(input.scan.scanned.source.len(), |at| at.token.start);
                let (annotation, rest) = AnnotationGrammar.run(input)?;
                read.modifiers
                    .push(Modifier::Annotation(Box::new(annotation)));
                read.flags.push(Flag::Annotation(start));
                return gathered(read, rest);
            }
        },
        TokenKind::Keyword(
            keyword @ (Keyword::Public
            | Keyword::Protected
            | Keyword::Private
            | Keyword::Static
            | Keyword::Abstract
            | Keyword::Final
            | Keyword::Native
            | Keyword::Synchronized
            | Keyword::Transient
            | Keyword::Volatile
            | Keyword::Strictfp),
        ) => {
            let (lexeme, rest) = Any.run(input)?;
            (Flag::Keyword(keyword), vec![lexeme], rest)
        }
        TokenKind::Keyword(Keyword::Default) => {
            let (lexeme, rest) = Any.run(input)?;
            (Flag::Keyword(Keyword::Default), vec![lexeme], rest)
        }
        TokenKind::Identifier => match sealing(&parser) {
            Some(Sealed::Sealed) => {
                let (lexeme, rest) = Any.run(input)?;
                (Flag::Sealed, vec![lexeme], rest)
            }
            Some(Sealed::NonSealed) => {
                let ((non, (minus, sealed)), rest) = Seq(Any, Seq(Any, Any)).run(input)?;
                (Flag::NonSealed, vec![non, minus, sealed], rest)
            }
            None => return Ok((read, input)),
        },
        _ => return Ok((read, input)),
    };
    match read.flags.contains(&flag) {
        true => Err(Failure {
            reason: Reason::Failed(Proposition {
                message: Message::RepeatedModifier,
                rule: Rule::Current,
                at: input.pos,
                severed: input.severed,
            }),
            committed: true,
        }),
        false => {
            read.modifiers
                .extend(lexemes.into_iter().map(Modifier::Keyword));
            read.flags.push(flag);
            gathered(read, rest)
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct OptFinalGrammar;

impl Grammar for OptFinalGrammar {
    type Output = Modifiers;
    type Failure = Failure;
    #[inline(always)]
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Modifiers> {
        let (modifiers, after) = ModifiersGrammar.run(input)?;
        Ok((modifiers.final_only(after)?, after))
    }
}

#[derive(Clone, Copy)]
pub(super) struct PatternModifiersGrammar;

impl Grammar for PatternModifiersGrammar {
    type Output = (PatternModifiers, Modifiers);
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (PatternModifiers, Modifiers)> {
        let (modifiers, after) = ModifiersGrammar.run(input)?;
        modifiers.classified(after)
    }
}

impl From<QualifiedName> for Piece {
    fn from(name: QualifiedName) -> Self {
        Piece::Tree(Tree {
            kind: NodeKind::QualifiedName,
            children: std::iter::once(Piece::Token(name.first))
                .chain(
                    name.rest
                        .into_iter()
                        .flat_map(|(dot, part)| [Piece::Token(dot), Piece::Token(part)]),
                )
                .collect(),
        })
    }
}

impl From<ElementValue> for Tree {
    fn from(value: ElementValue) -> Self {
        match value {
            ElementValue::Annotation(annotation) => Tree::from(*annotation),
            ElementValue::Array {
                open,
                elements,
                close,
            } => Tree {
                kind: NodeKind::ElementValueArray,
                children: std::iter::once(Piece::Token(open))
                    .chain(Vec::from(elements))
                    .chain([Piece::Token(close)])
                    .collect(),
            },
            ElementValue::Expression(value) => Tree::from(*value),
        }
    }
}

impl From<Elements> for Vec<Piece> {
    fn from(elements: Elements) -> Self {
        match elements {
            Elements::Empty => Vec::new(),
            Elements::Comma(comma) => vec![Piece::Token(comma)],
            Elements::Values {
                first,
                rest,
                trailing,
            } => std::iter::once(Piece::from(*first))
                .chain(
                    rest.into_iter()
                        .flat_map(|(comma, value)| [Piece::Token(comma), Piece::from(value)]),
                )
                .chain(trailing.map(Piece::Token))
                .collect(),
        }
    }
}

impl From<ElementValue> for Piece {
    fn from(value: ElementValue) -> Self {
        Tree::from(value).into()
    }
}

impl From<Argument> for Piece {
    fn from(argument: Argument) -> Self {
        match argument {
            Argument::Pair {
                name,
                assign,
                value,
            } => Piece::Tree(Tree {
                kind: NodeKind::ElementValuePair,
                children: vec![Piece::Token(name), Piece::Token(assign), value.into()],
            }),
            Argument::Value(value) => value.into(),
        }
    }
}

impl From<Annotation> for Tree {
    fn from(annotation: Annotation) -> Self {
        let head = [Piece::Token(annotation.at), annotation.name.clone().into()];
        let arguments =
            match annotation.arguments {
                AnnotationArguments::Bare => None,
                AnnotationArguments::Closed(arguments) => Some(Piece::Tree(Tree {
                    kind: NodeKind::AnnotationArguments,
                    children: std::iter::once(Piece::Token(arguments.open))
                        .chain(arguments.listed.into_iter().flat_map(|(first, rest)| {
                            std::iter::once(Piece::from(first)).chain(rest.into_iter().flat_map(
                                |(comma, argument)| [Piece::Token(comma), argument.into()],
                            ))
                        }))
                        .chain([Piece::Token(arguments.close)])
                        .collect(),
                })),
                AnnotationArguments::Unclosed(unclosed) => Some(Piece::Tree(Tree {
                    kind: NodeKind::AnnotationArguments,
                    children: vec![
                        Piece::Token(unclosed.open),
                        Piece::Tree(Tree::from(BasicTerm::Primitive {
                            keyword: unclosed.keyword,
                            dimensions: unclosed.dimensions,
                            suffix: None,
                            rest: Vec::new(),
                        })),
                    ],
                })),
            };
        Tree {
            kind: NodeKind::Annotation,
            children: head.into_iter().chain(arguments).collect(),
        }
    }
}

impl From<Annotation> for Piece {
    fn from(annotation: Annotation) -> Self {
        Piece::Tree(Tree::from(annotation))
    }
}

impl Modifiers {
    pub(super) fn modified(&self) -> Modified {
        match self.modifiers.is_empty() {
            true => Modified::No,
            false => Modified::Yes,
        }
    }
}

impl From<Modifiers> for Piece {
    fn from(modifiers: Modifiers) -> Self {
        Piece::Tree(Tree::from(modifiers))
    }
}

impl From<Modifiers> for Tree {
    fn from(modifiers: Modifiers) -> Self {
        Tree {
            kind: NodeKind::Modifiers,
            children: modifiers
                .modifiers
                .into_iter()
                .map(|modifier| match modifier {
                    Modifier::Keyword(keyword) => Piece::Token(keyword),
                    Modifier::Annotation(annotation) => Piece::Tree(Tree::from(*annotation)),
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Argued, Flagged, ModifiersGrammar, OptFinalGrammar, TopLevelAnnotations};
    use crate::parser::blocks::BlockGrammar;
    use crate::parser::deprecation::Deprecation;
    use crate::parser::grammar::{Grammar, Input};
    use crate::parser::literals::Overflow;
    use crate::parser::projection::{Construct, project};
    use crate::parser::{Diagnostic, ParseError};
    use crate::parser::{Parser, Scanned};

    type Case<'c> = (&'c str, Result<&'c str, (usize, &'c str)>);

    #[test]
    fn when_block_with_modifiers_or_annotations_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 17] = [
            (
                "{ @A int x; }",
                Ok(
                    "(Block (LocalVariableDecl (Modifiers (Annotation (QualifiedName))) (PrimitiveType) (VariableDeclarator)))",
                ),
            ),
            (
                "{ @A() int x; }",
                Ok(
                    "(Block (LocalVariableDecl (Modifiers (Annotation (QualifiedName) (AnnotationArguments))) (PrimitiveType) (VariableDeclarator)))",
                ),
            ),
            (
                "{ @a.B(1) int x; }",
                Ok(
                    "(Block (LocalVariableDecl (Modifiers (Annotation (QualifiedName) (AnnotationArguments (Literal)))) (PrimitiveType) (VariableDeclarator)))",
                ),
            ),
            (
                "{ @A(x = 1, y = {}) int x; }",
                Ok(
                    "(Block (LocalVariableDecl (Modifiers (Annotation (QualifiedName) (AnnotationArguments (ElementValuePair (Literal)) (ElementValuePair (ElementValueArray))))) (PrimitiveType) (VariableDeclarator)))",
                ),
            ),
            (
                "{ @A({,}) int x; }",
                Ok(
                    "(Block (LocalVariableDecl (Modifiers (Annotation (QualifiedName) (AnnotationArguments (ElementValueArray)))) (PrimitiveType) (VariableDeclarator)))",
                ),
            ),
            (
                "{ @A({a, b,}) int x; }",
                Ok(
                    "(Block (LocalVariableDecl (Modifiers (Annotation (QualifiedName) (AnnotationArguments (ElementValueArray (Name) (Name))))) (PrimitiveType) (VariableDeclarator)))",
                ),
            ),
            (
                "{ @A(@B(c)) int x; }",
                Ok(
                    "(Block (LocalVariableDecl (Modifiers (Annotation (QualifiedName) (AnnotationArguments (Annotation (QualifiedName) (AnnotationArguments (Name)))))) (PrimitiveType) (VariableDeclarator)))",
                ),
            ),
            (
                "{ @A(x = @B, y = {@C, @D}) int x; }",
                Ok(
                    "(Block (LocalVariableDecl (Modifiers (Annotation (QualifiedName) (AnnotationArguments (ElementValuePair (Annotation (QualifiedName))) (ElementValuePair (ElementValueArray (Annotation (QualifiedName)) (Annotation (QualifiedName))))))) (PrimitiveType) (VariableDeclarator)))",
                ),
            ),
            ("{ final @A final int x; }", Err((11, "repeated modifier"))),
            (
                "{ @A @A int x; }",
                Ok(
                    "(Block (LocalVariableDecl (Modifiers (Annotation (QualifiedName)) (Annotation (QualifiedName))) (PrimitiveType) (VariableDeclarator)))",
                ),
            ),
            (
                "{ if (a instanceof @interface x) {} }",
                Err((20, "modifier interface not allowed here")),
            ),
            (
                "{ if (a instanceof final @interface x) {} }",
                Err((26, "modifier interface not allowed here")),
            ),
            (
                "{ if (a instanceof static String s) {} }",
                Err((26, "modifier static not allowed here")),
            ),
            ("{ @A(,) int x; }", Err((5, "illegal start of expression"))),
            (
                "{ @A(x =) int x; }",
                Err((8, "illegal start of expression")),
            ),
            (
                "{ @A(_ = 1) int x; }",
                Err((5, "underscore not allowed here")),
            ),
            (
                "{ @this int x; }",
                Err((
                    3,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect(source);
            let mut parser = Parser::from(&scanned);

            let result = parser
                .read(BlockGrammar)
                .map(|block| parser.weave(project(Construct::Block(block))).to_string());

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
    fn when_argued_from_with_a_top_level_annotation_then_returns_which_arguments_it_has() {
        let cases = [
            ("@A int f() {}", "bare"),
            ("@A() int f() {}", "closed"),
            ("@A( int f() {}", "unclosed"),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let input = Input {
                scan: Parser::from(&scanned).scan,
                pos: 0,
                severed: None,
                overflow: Overflow::Failing,
            };
            let Ok((annotations, _)) = TopLevelAnnotations.run(input) else {
                panic!("the annotations read: {source}");
            };

            let argued: Vec<&str> = annotations
                .iter()
                .map(|annotation| match Argued::from(annotation) {
                    Argued::Bare => "bare",
                    Argued::Closed(_) => "closed",
                    Argued::Unclosed(_) => "unclosed",
                })
                .collect();

            assert_eq!(argued, [expected], "{source}");
        }
    }

    #[test]
    fn when_opt_final_with_modifiers_then_returns_where_they_end_or_javac_s_error_behind_them() {
        let cases = [
            ("int a", Ok(0)),
            ("final int a", Ok(1)),
            ("@A final @B(1) int a", Ok(8)),
            ("static int a", Err((7, "modifier static not allowed here"))),
            (
                "final static int a",
                Err((13, "modifier static not allowed here")),
            ),
            (
                "static final int a",
                Err((13, "modifier static not allowed here")),
            ),
            (
                "@A static int a",
                Err((10, "modifier static not allowed here")),
            ),
            (
                "static @A int a",
                Err((10, "modifier static not allowed here")),
            ),
            (
                "final static @A int a",
                Err((16, "modifier static not allowed here")),
            ),
            (
                "static public int a",
                Err((14, "modifier public not allowed here")),
            ),
            (
                "public private int a",
                Err((15, "modifier public not allowed here")),
            ),
            (
                "private protected int a",
                Err((18, "modifier private not allowed here")),
            ),
            (
                "protected static int a",
                Err((17, "modifier protected not allowed here")),
            ),
            (
                "static synchronized int a",
                Err((20, "modifier static not allowed here")),
            ),
            (
                "synchronized volatile int a",
                Err((22, "modifier synchronized not allowed here")),
            ),
            (
                "volatile transient int a",
                Err((19, "modifier volatile not allowed here")),
            ),
            (
                "transient native int a",
                Err((17, "modifier transient not allowed here")),
            ),
            (
                "native interface a",
                Err((7, "modifier native not allowed here")),
            ),
            (
                "interface a",
                Err((0, "modifier interface not allowed here")),
            ),
            (
                "abstract interface a",
                Err((9, "modifier interface not allowed here")),
            ),
            (
                "abstract strictfp int a",
                Err((18, "modifier abstract not allowed here")),
            ),
            (
                "strictfp enum a",
                Err((9, "modifier strictfp not allowed here")),
            ),
            ("enum a", Err((0, "modifier enum not allowed here"))),
            ("final enum a", Err((6, "modifier enum not allowed here"))),
            ("@A enum a", Err((3, "modifier enum not allowed here"))),
            ("default enum a", Err((8, "modifier enum not allowed here"))),
            (
                "non-sealed sealed abstract int a",
                Err((27, "modifier abstract not allowed here")),
            ),
            (
                "non-sealed final int a",
                Err((17, "modifier non-sealed not allowed here")),
            ),
            (
                "@interface a",
                Err((1, "modifier interface not allowed here")),
            ),
            (
                "final @interface a",
                Err((7, "modifier interface not allowed here")),
            ),
            (
                "@A @interface a",
                Err((4, "modifier interface not allowed here")),
            ),
            (
                "static enum a",
                Err((7, "modifier static not allowed here")),
            ),
            (
                "static @interface a",
                Err((8, "modifier static not allowed here")),
            ),
            ("final final int a", Err((6, "repeated modifier"))),
            ("static static int a", Err((7, "repeated modifier"))),
            ("static", Err((6, "modifier static not allowed here"))),
            (
                "final static  ",
                Err((14, "modifier static not allowed here")),
            ),
            ("enum", Err((0, "modifier enum not allowed here"))),
            ("interface", Err((0, "modifier interface not allowed here"))),
            (
                "@interface",
                Err((1, "modifier interface not allowed here")),
            ),
            ("@A static", Err((9, "modifier static not allowed here"))),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let input = Input {
                scan: Parser::from(&scanned).scan,
                pos: 0,
                severed: None,
                overflow: Overflow::Failing,
            };

            let ended = OptFinalGrammar
                .run(input)
                .map(|(_, rest)| rest.pos)
                .map_err(|failure| input.scan.error(failure));

            assert_eq!(
                ended,
                expected.map_err(|(offset, message): (usize, &str)| {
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
    fn when_flagged_with_each_flag_then_returns_whether_it_has_a_place() {
        let cases = [
            ("int a", "unflagged"),
            ("@A int a", "unflagged"),
            ("final int a", "placed"),
            ("@A final int a", "placed"),
            ("sealed final int a", "placed"),
            ("enum a", "unplaced"),
            ("interface a", "unplaced"),
            ("@interface a", "placed"),
            ("@A enum a", "placed"),
            ("@A interface a", "placed"),
            ("/** @deprecated */ int a", "unplaced"),
            ("/** @deprecated */ enum a", "unplaced"),
            ("/** @deprecated */ @interface a", "placed"),
            ("/** @deprecated */ @A int a", "placed"),
            ("@A /** @deprecated */ int a", "unflagged"),
            ("/** @deprecated */", "unplaced"),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let input = Input {
                scan: Parser::from(&scanned).scan,
                pos: 0,
                severed: None,
                overflow: Overflow::Failing,
            };
            let Ok((modifiers, after)) = ModifiersGrammar.run(input) else {
                panic!("the modifiers read: {source}");
            };

            let flagged = modifiers.flagged(
                Deprecation::from(&input),
                after.current().map(|lexeme| lexeme.token.kind),
            );

            let placed = match flagged {
                Flagged::No => "unflagged",
                Flagged::Placed => "placed",
                Flagged::Unplaced => "unplaced",
            };
            assert_eq!(placed, expected, "{source}");
        }
    }
}
