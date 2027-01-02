use std::marker::PhantomData;

use super::Scan;
use super::annotated::AnnotatedAfterArguments;
use super::creators::{CREATOR, Creator, INNER, Inner, InnerGrammar};
use super::grammar::{
    AT, Accept, Ahead, Alt, COMMA, Cut, DOT, Fail, Fails, Failure, Grammar, Input, Is,
    LEFT_BRACKET, Lexeme, Many, Map, Message, Miss, Name, Not, OneOf, Opt, Peek, Proposition,
    PushBack, RIGHT_BRACKET, Ran, Reason, Rule, Seq,
};
use super::literals::{Constant, Negated};
use super::names::{CLOSE_BRACKET, LoopAnnotations, TypedStart};
use super::operators::{
    Assigned, Assignment, Expression, FIX, Mode, Operand, POSTFIX, SWITCH_EXPRESSION, SetMode,
    Term, Unary, illegal,
};
use super::switch::Switch;
use super::types::{
    ANNOTATIONS, ArgumentType, DIMENSIONS, EXPRESSION_ARGUMENTS, ExpressionArgumentsGrammar,
    TypeArguments,
};
use crate::lexer::token::{Keyword, Punct, TokenKind};

pub(super) type Explicit = TypeArguments<ArgumentType>;

type Listed<A> = (Box<A>, Vec<(Lexeme, A)>);

#[derive(Clone)]
pub(crate) struct Call<A = Assigned> {
    pub(crate) open: Lexeme,
    pub(crate) listed: Option<Listed<A>>,
    pub(crate) close: Lexeme,
}

#[derive(Clone)]
pub(crate) struct Invoked {
    pub(crate) arguments: Option<Explicit>,
    pub(crate) name: Lexeme,
    pub(crate) call: Call,
}

#[derive(Clone)]
pub(crate) enum Select {
    Field(Lexeme),
    Invoked(Invoked),
}

#[derive(Clone)]
pub(crate) struct Index {
    pub(crate) open: Lexeme,
    pub(crate) index: Box<Assigned>,
    pub(crate) close: Lexeme,
}

#[derive(Clone)]
pub(crate) struct Reference {
    pub(crate) colons: Lexeme,
    pub(crate) arguments: Option<Explicit>,
    pub(crate) name: Lexeme,
}

#[derive(Clone)]
pub(crate) enum SuperSuffix {
    Call(Call),
    Reference(Reference),
    Select(Lexeme, Select),
}

#[derive(Clone)]
pub(crate) enum Dotted {
    Super(Lexeme, Call),
    Created(Box<Inner>),
    Select(Select),
}

#[derive(Clone)]
pub(crate) enum Rest {
    Index(Index),
    Reference(Reference),
    Dotted(Lexeme, Dotted),
}

#[derive(Clone)]
pub(crate) enum Segment {
    Field(Lexeme),
    Typed(Explicit, Lexeme),
}

#[derive(Clone)]
pub(crate) enum Qualified {
    Class(Lexeme),
    This(Lexeme),
    Super(Lexeme, SuperSuffix),
    Created(Box<Inner>),
    Invoked(Invoked),
}

#[derive(Clone)]
pub(crate) enum End {
    Call(Call),
    Index(Index),
    Dotted(Lexeme, Box<Qualified>),
}

#[derive(Clone)]
pub(crate) struct Qualident {
    pub(crate) segments: Vec<(Lexeme, Segment)>,
    pub(crate) end: Option<End>,
}

#[derive(Clone)]
pub(crate) enum Head {
    Literal(Constant),
    Negative(Lexeme, Negated),
    This(Lexeme, Option<Call>),
    Super(Lexeme, SuperSuffix),
    Created(Box<Creator>),
    Invocation {
        arguments: Explicit,
        keyword: Lexeme,
        call: Call,
    },
    Switch(Box<Switch>),
}

#[derive(Clone)]
pub(crate) struct ClassLiteral {
    pub(crate) dot: Lexeme,
    pub(crate) keyword: Lexeme,
}

enum Pending {
    Invoked(Call),
    Continues,
}

enum Tail {
    Super(Lexeme, Call),
    Named(Lexeme, Pending),
}

enum After {
    Segment(Segment),
    Qualified(Qualified),
}

enum Step {
    Segment(Lexeme, Segment),
    End(End),
}

const LEFT_PAREN: Is = Is(Accept::LeftParen);

pub(super) const OPEN_BRACKET: OneOf = OneOf(&[TokenKind::Punct(Punct::LBracket)]);

pub(super) const COLON_COLON: OneOf = OneOf(&[TokenKind::Punct(Punct::ColonColon)]);

const CLASS_KEYWORD: OneOf = OneOf(&[TokenKind::Keyword(Keyword::Class)]);

const THIS: OneOf = OneOf(&[TokenKind::Keyword(Keyword::This)]);

const SUPER: OneOf = OneOf(&[TokenKind::Keyword(Keyword::Super)]);

const NEW: OneOf = OneOf(&[TokenKind::Keyword(Keyword::New)]);

const NOT_AFTER_TYPE_ARGUMENTS: OneOf = OneOf(&[
    TokenKind::Keyword(Keyword::Class),
    TokenKind::Keyword(Keyword::This),
    TokenKind::Keyword(Keyword::New),
]);

#[derive(Clone, Copy)]
pub(super) struct CallGrammar<G = Expression>(pub(super) G);

impl<G: Grammar<Failure = Failure> + Copy> Grammar for CallGrammar<G> {
    type Output = Call<G::Output>;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Call<G::Output>> {
        Map(
            Seq(
                LEFT_PAREN,
                Seq(
                    Alt(
                        Map(Peek(Is(Accept::RightParen)), |()| None),
                        Map(Seq(self.0, Many(Seq(COMMA, self.0))), |(first, rest)| {
                            Some((Box::new(first), rest))
                        }),
                    ),
                    Alt(
                        Is(Accept::RightParen),
                        Fail(
                            Message::ExpectedParenOrComma,
                            Rule::PreviousEnd,
                            PhantomData,
                        ),
                    ),
                ),
            ),
            |(open, (listed, close))| Call {
                open,
                listed,
                close,
            },
        )
        .run(input)
    }
}

pub(super) type ArgumentsGrammar = Alt<CallGrammar, Fail<Call>>;

pub(super) const ARGUMENTS: ArgumentsGrammar = Alt(
    CallGrammar(Expression),
    Fail(
        Message::Expected(Accept::LeftParen),
        Rule::Current,
        PhantomData,
    ),
);

#[derive(Clone, Copy)]
pub(super) struct OpenIndex;

impl Grammar for OpenIndex {
    type Output = (Lexeme, Assigned);
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (Lexeme, Assigned)> {
        Seq(LEFT_BRACKET, Assignment(Unary, Unary)).run(input)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Indexed;

impl Grammar for Indexed {
    type Output = Index;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Index> {
        Map(Seq(OpenIndex, RIGHT_BRACKET), |((open, index), close)| {
            Index {
                open,
                index: Box::new(index),
                close,
            }
        })
        .run(input)
    }
}

type ReferenceGrammar = Map<
    Seq<OneOf, Seq<Opt<ExpressionArgumentsGrammar>, Alt<OneOf, Name>>>,
    fn((Lexeme, (Option<Explicit>, Lexeme))) -> Reference,
>;

const REFERENCE: ReferenceGrammar = Map(
    Seq(COLON_COLON, Seq(Opt(EXPRESSION_ARGUMENTS), Alt(NEW, Name))),
    |(colons, (arguments, name))| Reference {
        colons,
        arguments,
        name,
    },
);

type FieldOrCallGrammar = Map<Seq<Name, Opt<CallGrammar>>, fn((Lexeme, Option<Call>)) -> Select>;

const FIELD_OR_CALL: FieldOrCallGrammar = Map(
    Seq(Name, Opt(CallGrammar(Expression))),
    |(name, call)| match call {
        Some(call) => Select::Invoked(Invoked {
            arguments: None,
            name,
            call,
        }),
        None => Select::Field(name),
    },
);

type SelectGrammar = Alt<
    Map<
        Seq<ExpressionArgumentsGrammar, Seq<Name, ArgumentsGrammar>>,
        fn((Explicit, (Lexeme, Call))) -> Select,
    >,
    FieldOrCallGrammar,
>;

const SELECT: SelectGrammar = Alt(
    Map(
        Seq(EXPRESSION_ARGUMENTS, Seq(Name, ARGUMENTS)),
        |(arguments, (name, call))| {
            Select::Invoked(Invoked {
                arguments: Some(arguments),
                name,
                call,
            })
        },
    ),
    FIELD_OR_CALL,
);

type SuperSuffixGrammar = Alt<
    Map<CallGrammar, fn(Call) -> SuperSuffix>,
    Alt<
        Map<ReferenceGrammar, fn(Reference) -> SuperSuffix>,
        Map<Seq<Is, SelectGrammar>, fn((Lexeme, Select)) -> SuperSuffix>,
    >,
>;

const SUPER_SUFFIX: SuperSuffixGrammar = Alt(
    Map(CallGrammar(Expression), SuperSuffix::Call),
    Alt(
        Map(REFERENCE, SuperSuffix::Reference),
        Map(Seq(DOT, SELECT), |(dot, select)| {
            SuperSuffix::Select(dot, select)
        }),
    ),
);

type IllegalGrammar<T> = Map<Seq<Peek<OneOf>, Cut<Fail<T>>>, fn(((), T)) -> T>;

type DottedGrammar = Alt<
    Map<Seq<OneOf, ArgumentsGrammar>, fn((Lexeme, Call)) -> Dotted>,
    Alt<
        Map<InnerGrammar, fn(Inner) -> Dotted>,
        Alt<
            Map<
                Seq<
                    SetMode<ExpressionArgumentsGrammar>,
                    Alt<IllegalGrammar<(Lexeme, Call)>, Seq<Alt<OneOf, Name>, ArgumentsGrammar>>,
                >,
                fn((Explicit, (Lexeme, Call))) -> Dotted,
            >,
            Map<FieldOrCallGrammar, fn(Select) -> Dotted>,
        >,
    >,
>;

const DOTTED: DottedGrammar = Alt(
    Map(Seq(SUPER, ARGUMENTS), |(keyword, call)| {
        Dotted::Super(keyword, call)
    }),
    Alt(
        Map(INNER, |created| Dotted::Created(Box::new(created))),
        Alt(
            Map(
                Seq(
                    SetMode(Mode::Lambdas, EXPRESSION_ARGUMENTS),
                    Alt(
                        Map(
                            Seq(
                                Peek(NEW),
                                Cut(Fail(
                                    Message::IllegalStartOfExpression,
                                    Rule::Current,
                                    PhantomData,
                                )),
                            ),
                            |((), illegal)| illegal,
                        ),
                        Seq(Alt(SUPER, Name), ARGUMENTS),
                    ),
                ),
                |(arguments, (name, call))| {
                    Dotted::Select(Select::Invoked(Invoked {
                        arguments: Some(arguments),
                        name,
                        call,
                    }))
                },
            ),
            Map(FIELD_OR_CALL, Dotted::Select),
        ),
    ),
);

#[derive(Clone, Copy)]
struct UnindexedGrammar;

impl Grammar for UnindexedGrammar {
    type Output = Rest;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Rest> {
        Alt(
            Map(REFERENCE, Rest::Reference),
            Map(Seq(DOT, DOTTED), |(dot, dotted)| Rest::Dotted(dot, dotted)),
        )
        .run(input)
    }
}

#[derive(Clone, Copy)]
pub(super) struct RestSelector;

impl Grammar for RestSelector {
    type Output = Option<Rest>;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Option<Rest>> {
        let selector = Alt(Map(Indexed, Rest::Index), UnindexedGrammar);
        let (annotations, after) = ANNOTATIONS.run(input)?;
        match (
            selector.run(after),
            annotations.first(),
            after.scan.pushback,
        ) {
            (Ok((selected, rest)), _, _) => Ok((Some(selected), rest)),
            (Err(failure), None, _) => Err(failure),
            (Err(failure), Some(_), _) if failure.committed => Err(failure),
            (Err(_), Some(_), PushBack::Permitted) => Ok((
                None,
                Input {
                    scan: Scan {
                        pushed: Some(input.pos),
                        ..after.scan
                    },
                    ..after
                },
            )),
            (Err(_), Some(_), PushBack::Refused) => Err(illegal(after.scan.mode, input.pos, after)),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct RestSelectors;

impl Grammar for RestSelectors {
    type Output = Vec<Rest>;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Vec<Rest>> {
        self.gather(Vec::new(), input)
    }
}

impl RestSelectors {
    fn gather<'a>(&self, mut read: Vec<Rest>, input: Input<'a>) -> Ran<'a, Vec<Rest>> {
        match RestSelector.run(input).map_err(Fails::settle) {
            Ok((Some(selected), rest)) => {
                read.push(selected);
                self.gather(read, rest)
            }
            Ok((None, rest)) => Ok((read, rest)),
            Err(Some(failure)) => Err(failure),
            Err(None) => Ok((read, input)),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Place {
    Statement,
    For,
    Resource,
}

#[derive(Clone, Copy)]
pub(super) struct StartSelectors {
    pub(super) place: Place,
    pub(super) at: usize,
}

impl Grammar for StartSelectors {
    type Output = Vec<Rest>;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Vec<Rest>> {
        self.gather(Vec::new(), input)
    }
}

impl StartSelectors {
    fn refused(&self, typed: usize, behind: &[Rest], rest: Input<'_>) -> Failure {
        let at = match behind {
            [] | [Rest::Dotted(_, Dotted::Select(Select::Field(_)))] => typed,
            [.., Rest::Dotted(dot, Dotted::Select(Select::Field(_)))] => dot.at,
            [.., Rest::Index(index)] => index.open.at,
            [.., Rest::Reference(_) | Rest::Dotted(..)] => self.at,
        };
        let named = behind
            .iter()
            .all(|rest| matches!(rest, Rest::Dotted(_, Dotted::Select(Select::Field(_)))));
        let (message, at) = match (self.place, rest.current().map(|lexeme| lexeme.token.kind)) {
            (Place::For, Some(TokenKind::Punct(Punct::Colon))) if named => {
                (Message::BadForInitializer, self.at)
            }
            (Place::Statement | Place::For, _) => (Message::NotAStatement, at),
            (Place::Resource, _) => (Message::ResourceNeedsVariable, at),
        };
        Failure {
            reason: Reason::Failed(Proposition {
                message,
                rule: Rule::Earlier(at),
                at: rest.pos,
                severed: rest.severed,
            }),
            committed: true,
        }
    }

    fn gather<'a>(&self, mut read: Vec<Rest>, input: Input<'a>) -> Ran<'a, Vec<Rest>> {
        let (_, after) = ANNOTATIONS.run(input)?;
        match (
            Peek(Ahead(OPEN_BRACKET, CLOSE_BRACKET)).run(after),
            Peek(Ahead(DOT, AT)).run(after),
        ) {
            (Ok(_), _) => {
                let (_, rest) = Term(Mode::Type, DIMENSIONS).run(after)?;
                let (behind, rest) = Opt(Seq(Peek(COLON_COLON), RestSelectors)).run(rest)?;
                let behind = behind.map_or(Vec::new(), |((), behind)| behind);
                Err(self.refused(input.pos, &behind, rest))
            }
            (Err(_), Ok(_)) => {
                let ((dot, (_, select)), rest) =
                    Seq(DOT, Seq(ANNOTATIONS, FIELD_OR_CALL)).run(after)?;
                let (behind, rest) = match select {
                    field @ Select::Field(_) => {
                        self.gather(vec![Rest::Dotted(dot, Dotted::Select(field))], rest)
                    }
                    invoked @ Select::Invoked(_) => {
                        RestSelectors.gather(vec![Rest::Dotted(dot, Dotted::Select(invoked))], rest)
                    }
                }?;
                Err(self.refused(after.pos + 1, &behind, rest))
            }
            (Err(_), Err(_)) => match RestSelector.run(after).map_err(Fails::settle) {
                Ok((Some(field @ Rest::Dotted(_, Dotted::Select(Select::Field(_)))), rest)) => {
                    read.push(field);
                    self.gather(read, rest)
                }
                Ok((Some(selected), rest)) => {
                    read.push(selected);
                    RestSelectors.gather(read, rest)
                }
                Err(Some(failure)) => Err(failure),
                Ok((None, _)) | Err(None) => RestSelectors.gather(read, input),
            },
        }
    }
}

type PendingGrammar = Alt<
    Map<CallGrammar, fn(Call) -> Pending>,
    Alt<
        Map<Peek<Ahead<Is, Not>>, fn(()) -> Pending>,
        Alt<
            Map<TypedStart, fn(()) -> Pending>,
            Alt<
                Map<Seq<Is, Fail<Pending>>, fn((Lexeme, Pending)) -> Pending>,
                Alt<
                    Map<Seq<Indexed, Fail<Pending>>, fn((Index, Pending)) -> Pending>,
                    Alt<
                        Map<Seq<LoopAnnotations, Fail<Pending>>, fn(((), Pending)) -> Pending>,
                        Fail<Pending>,
                    >,
                >,
            >,
        >,
    >,
>;

const ILLEGAL_PENDING: Fail<Pending> = Fail(
    Message::IllegalStartOfExpression,
    Rule::Current,
    PhantomData,
);

const PENDING: PendingGrammar = Alt(
    Map(CallGrammar(Expression), Pending::Invoked),
    Alt(
        Map(Peek(Ahead(DOT, Not(TokenKind::Identifier))), |()| {
            Pending::Continues
        }),
        Alt(
            Map(TypedStart, |()| Pending::Continues),
            Alt(
                Map(Seq(DOT, ILLEGAL_PENDING), |(_, illegal)| illegal),
                Alt(
                    Map(Seq(Indexed, ILLEGAL_PENDING), |(_, illegal)| illegal),
                    Alt(
                        Map(Seq(LoopAnnotations, ILLEGAL_PENDING), |(_, fails)| fails),
                        ILLEGAL_PENDING,
                    ),
                ),
            ),
        ),
    ),
);

type TypedTailGrammar = Alt<
    IllegalGrammar<Tail>,
    Alt<
        Map<Seq<OneOf, ArgumentsGrammar>, fn((Lexeme, Call)) -> Tail>,
        Map<Seq<Name, PendingGrammar>, fn((Lexeme, Pending)) -> Tail>,
    >,
>;

const TYPED_TAIL: TypedTailGrammar = Alt(
    Map(
        Seq(
            Peek(NOT_AFTER_TYPE_ARGUMENTS),
            Cut(Fail(
                Message::IllegalStartOfExpression,
                Rule::Current,
                PhantomData,
            )),
        ),
        |((), illegal)| illegal,
    ),
    Alt(
        Map(Seq(SUPER, ARGUMENTS), |(keyword, call)| {
            Tail::Super(keyword, call)
        }),
        Map(Seq(Name, PENDING), |(name, pending)| {
            Tail::Named(name, pending)
        }),
    ),
);

#[derive(Clone, Copy)]
struct AfterDotGrammar;

impl Grammar for AfterDotGrammar {
    type Output = After;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, After> {
        Alt(
            Map(CLASS_KEYWORD, |keyword| {
                After::Qualified(Qualified::Class(keyword))
            }),
            Alt(
                Map(THIS, |keyword| After::Qualified(Qualified::This(keyword))),
                Alt(
                    Map(Seq(SUPER, SUPER_SUFFIX), |(keyword, suffix)| {
                        After::Qualified(Qualified::Super(keyword, suffix))
                    }),
                    Alt(
                        Map(INNER, |created| {
                            After::Qualified(Qualified::Created(Box::new(created)))
                        }),
                        Alt(
                            Map(
                                Seq(Term(Mode::Lambdas, EXPRESSION_ARGUMENTS), TYPED_TAIL),
                                |(arguments, tail)| match tail {
                                    Tail::Super(name, call)
                                    | Tail::Named(name, Pending::Invoked(call)) => {
                                        After::Qualified(Qualified::Invoked(Invoked {
                                            arguments: Some(arguments),
                                            name,
                                            call,
                                        }))
                                    }
                                    Tail::Named(name, Pending::Continues) => {
                                        After::Segment(Segment::Typed(arguments, name))
                                    }
                                },
                            ),
                            Map(
                                Seq(Name, Opt(CallGrammar(Expression))),
                                |(name, call)| match call {
                                    Some(call) => After::Qualified(Qualified::Invoked(Invoked {
                                        arguments: None,
                                        name,
                                        call,
                                    })),
                                    None => After::Segment(Segment::Field(name)),
                                },
                            ),
                        ),
                    ),
                ),
            ),
        )
        .run(input)
    }
}

#[derive(Clone, Copy)]
struct Stepped;

impl Grammar for Stepped {
    type Output = Step;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Step> {
        Alt(
            Map(CallGrammar(Expression), |call| Step::End(End::Call(call))),
            Alt(
                Map(
                    Seq(
                        Peek(Ahead(OPEN_BRACKET, Not(TokenKind::Punct(Punct::RBracket)))),
                        Indexed,
                    ),
                    |((), index)| Step::End(End::Index(index)),
                ),
                Map(Seq(DOT, AfterDotGrammar), |(dot, after)| match after {
                    After::Segment(segment) => Step::Segment(dot, segment),
                    After::Qualified(qualified) => Step::End(End::Dotted(dot, Box::new(qualified))),
                }),
            ),
        )
        .run(input)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Qualify;

impl Grammar for Qualify {
    type Output = Qualident;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Qualident> {
        self.gather(Vec::new(), input)
    }
}

impl Qualify {
    fn gather<'a>(
        &self,
        mut segments: Vec<(Lexeme, Segment)>,
        input: Input<'a>,
    ) -> Ran<'a, Qualident> {
        match Stepped.run(input).map_err(Fails::settle) {
            Ok((Step::Segment(dot, segment), rest)) => {
                segments.push((dot, segment));
                self.gather(segments, rest)
            }
            Ok((Step::End(end), rest)) => Ok((
                Qualident {
                    segments,
                    end: Some(end),
                },
                rest,
            )),
            Err(Some(failure)) => Err(failure),
            Err(None) => Ok((
                Qualident {
                    segments,
                    end: None,
                },
                input,
            )),
        }
    }
}

const THIS_OR_SUPER: OneOf = OneOf(&[
    TokenKind::Keyword(Keyword::This),
    TokenKind::Keyword(Keyword::Super),
]);

#[derive(Clone, Copy)]
pub(super) struct InvocationGrammar;

impl Grammar for InvocationGrammar {
    type Output = Operand;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Operand, Miss> {
        let (arguments, after) = SetMode(Mode::Lambdas, EXPRESSION_ARGUMENTS).run(input)?;
        match after.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Keyword(Keyword::Switch)) => {
                SWITCH_EXPRESSION.run(after).map_err(Miss::from)
            }
            _ => {
                let (((keyword, call), (rest, postfixes)), after) = Cut(Seq(
                    Seq(
                        Alt(
                            THIS_OR_SUPER,
                            Alt(
                                AnnotatedAfterArguments,
                                Fail(
                                    Message::IllegalStartOfExpression,
                                    Rule::Current,
                                    PhantomData,
                                ),
                            ),
                        ),
                        ARGUMENTS,
                    ),
                    Seq(RestSelectors, Many(POSTFIX)),
                ))
                .run(after)?;
                let head = Head::Invocation {
                    arguments,
                    keyword,
                    call,
                };
                Ok((
                    FIX((Operand::Headed(Box::new(head), rest), postfixes)),
                    after,
                ))
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct HeadGrammar;

impl Grammar for HeadGrammar {
    type Output = Head;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Head, Miss> {
        Alt(
            Map(
                Seq(THIS, Opt(CallGrammar(Expression))),
                |(keyword, call)| Head::This(keyword, call),
            ),
            Alt(
                Map(Seq(SUPER, SUPER_SUFFIX), |(keyword, suffix)| {
                    Head::Super(keyword, suffix)
                }),
                Map(CREATOR, |creator| Head::Created(Box::new(creator))),
            ),
        )
        .run(input)
    }
}

#[cfg(test)]
mod tests {
    use crate::parser::grammar::{Any, Pushing};
    use crate::parser::operators::Expression;
    use crate::parser::projection::Tree;
    use crate::parser::{Diagnostic, ParseError};
    use crate::parser::{Parser, Scanned};

    #[test]
    fn when_rest_selectors_with_annotations_that_no_selector_follows_then_returns_their_place_or_javac_s_error()
     {
        let permitted = |parser: &mut Parser| {
            parser
                .read(Pushing(super::Term(
                    super::Mode::Lambdas,
                    super::RestSelectors,
                )))
                .map(|(rest, pushed)| (rest.len(), pushed))
        };
        let refused = |parser: &mut Parser| {
            parser
                .read(super::Term(super::Mode::Lambdas, super::RestSelectors))
                .map(|rest| (rest.len(), None))
        };
        type Count<'c> = &'c dyn Fn(&mut Parser) -> Result<(usize, Option<usize>), ParseError>;
        let cases: [(&str, Count, _); 9] = [
            (".b[0] x", &permitted, Ok((2, None, "x"))),
            (".b @A x", &permitted, Ok((1, Some(3), "x"))),
            ("@A @B x", &permitted, Ok((0, Some(0), "x"))),
            ("@A [0] .b @B() )", &permitted, Ok((2, Some(10), ")"))),
            ("@A() .b x", &permitted, Ok((1, None, "x"))),
            ("@A [0 x", &permitted, Err((5, "']' expected"))),
            (".b x", &refused, Ok((1, None, "x"))),
            (".b @A x", &refused, Err((3, "illegal start of expression"))),
            ("@A [0 x", &refused, Err((5, "']' expected"))),
        ];
        for (source, take, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let read = take(&mut parser).map(|(count, pushed)| {
                let next = parser.read(Any).expect("a token follows");
                (
                    count,
                    pushed
                        .and_then(|at| scanned.lexeme(at))
                        .map(|lexeme| lexeme.token.start),
                    &source[next.token.start..next.token.end],
                )
            });

            assert_eq!(
                read,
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
    fn when_expression_with_each_selector_then_returns_its_tree_or_javac_s_error() {
        let cases = [
            ("a", Ok("(Name)")),
            ("a.b", Ok("(FieldAccess (Name))")),
            ("a(1)", Ok("(MethodCall (Name) (Arguments (Literal)))")),
            ("a.b()", Ok("(MethodCall (Name) (Arguments))")),
            ("<T>switch x {}", Err((9, "'(' expected"))),
            (
                "<T>switch (x) { default -> 1; }",
                Ok(
                    "(SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel) (ExpressionStmt (Literal)))))",
                ),
            ),
            (
                "a.<T>b()",
                Ok("(MethodCall (Name) (TypeArguments (ClassType)) (Arguments))"),
            ),
            (
                "a.<T>b.<U>c()",
                Ok(
                    "(MethodCall (FieldAccess (Name) (TypeArguments (ClassType))) (TypeArguments (ClassType)) (Arguments))",
                ),
            ),
            (
                "a.<void>b()",
                Ok("(MethodCall (Name) (TypeArguments (VoidType)) (Arguments))"),
            ),
            ("a[0]", Ok("(ArrayAccess (Name) (Literal))")),
            (
                "a.<T>b.class",
                Ok("(ClassLiteral (FieldAccess (Name) (TypeArguments (ClassType))))"),
            ),
            ("a.this", Ok("(This (Name))")),
            ("A.super.f()", Ok("(MethodCall (Super (Name)) (Arguments))")),
            (
                "A.super.<T>f()",
                Ok("(MethodCall (Super (Name)) (TypeArguments (ClassType)) (Arguments))"),
            ),
            ("A.super.f", Ok("(FieldAccess (Super (Name)))")),
            ("A.super::f", Ok("(MethodReference (Super (Name)))")),
            ("A.super()", Ok("(MethodCall (Super (Name)) (Arguments))")),
            (
                "A.<T>super()",
                Ok("(MethodCall (Name) (TypeArguments (ClassType)) (Arguments))"),
            ),
            ("a.new B()", Ok("(NewClass (Name) (ClassType) (Arguments))")),
            (
                "a::<T>f",
                Ok("(MethodReference (ClassType) (TypeArguments (ClassType)))"),
            ),
            ("a::new", Ok("(MethodReference (ClassType))")),
            ("f().g", Ok("(FieldAccess (MethodCall (Name) (Arguments)))")),
            (
                "f().<T>g()",
                Ok(
                    "(MethodCall (MethodCall (Name) (Arguments)) (TypeArguments (ClassType)) (Arguments))",
                ),
            ),
            (
                "f().super()",
                Ok("(MethodCall (Super (MethodCall (Name) (Arguments))) (Arguments))"),
            ),
            (
                "f().<T>super()",
                Ok(
                    "(MethodCall (MethodCall (Name) (Arguments)) (TypeArguments (ClassType)) (Arguments))",
                ),
            ),
            (
                "f()[0]",
                Ok("(ArrayAccess (MethodCall (Name) (Arguments)) (Literal))"),
            ),
            (
                "f()::g",
                Ok("(MethodReference (MethodCall (Name) (Arguments)))"),
            ),
            (
                "f().new B()",
                Ok("(NewClass (MethodCall (Name) (Arguments)) (ClassType) (Arguments))"),
            ),
            ("this(1)", Ok("(MethodCall (This) (Arguments (Literal)))")),
            ("1", Ok("(Literal)")),
            ("\"s\".length()", Ok("(MethodCall (Literal) (Arguments))")),
            ("this", Ok("(This)")),
            (
                "<T>this(1)",
                Ok("(MethodCall (TypeArguments (ClassType)) (Arguments (Literal)))"),
            ),
            (
                "<T>super().f",
                Ok("(FieldAccess (MethodCall (TypeArguments (ClassType)) (Arguments)))"),
            ),
            ("<T>a()", Err((3, "illegal start of expression"))),
            ("<?>this()", Err((1, "illegal start of type"))),
            ("<T>this .x()", Err((8, "'(' expected"))),
            ("this.f", Ok("(FieldAccess (This))")),
            ("super.f()", Ok("(MethodCall (Super) (Arguments))")),
            ("super::f", Ok("(MethodReference (Super))")),
            ("int.class", Ok("(ClassLiteral (PrimitiveType))")),
            ("void.class", Ok("(ClassLiteral (VoidType))")),
            ("int.x", Err((4, "class expected"))),
            ("void.x", Err((5, "class expected"))),
            ("a.<T>b;", Err((6, "illegal start of expression"))),
            ("a.<T>b.c", Err((7, "illegal start of expression"))),
            ("a.<T>b[0];", Err((9, "illegal start of expression"))),
            ("a.<T>class", Err((5, "illegal start of expression"))),
            ("a.<?>f()", Err((3, "illegal start of type"))),
            ("a::<?>f", Err((4, "illegal start of type"))),
            ("A.super;", Err((7, "'.' expected"))),
            ("super;", Err((5, "'.' expected"))),
            ("f().super;", Err((9, "'(' expected"))),
            ("f().this", Err((4, crate::parser::RECEIVER_THIS))),
            ("f().class", Err((4, "<identifier> expected"))),
            ("f().<T>new B()", Err((7, "illegal start of expression"))),
            ("f().<T>g;", Err((8, "'(' expected"))),
            ("a[0;", Err((3, "']' expected"))),
            ("m(c d)", Err((3, "')' or ',' expected"))),
            ("f().<T>g ;", Err((9, "'(' expected"))),
            ("f().super ;", Err((10, "'(' expected"))),
            ("f().<T>super ;", Err((13, "'(' expected"))),
            ("A.super.<T>f ;", Err((13, "'(' expected"))),
            ("super.<T>f ;", Err((11, "'(' expected"))),
            ("a.<T>super .g()", Err((11, "'(' expected"))),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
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
}
