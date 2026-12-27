use super::declarations::{Initializer, VariableInitializerGrammar};
use super::modifiers::Annotation;
use super::type_declarations::{ClassBody, ClassBodyGrammar};
use std::marker::PhantomData;

use super::Scan;
use super::TypeContext;
use super::grammar::{
    Accept, Ahead, Alt, Any, COMMA, Check, Cut, DOT, Fail, Failure, Grammar, Here, Input, Is,
    LEFT_BRACKET, Lexeme, Many, Map, Message, Name, Not, OneOf, Opt, Peek, Proposition, PushBack,
    RIGHT_BRACE, RIGHT_BRACKET, Ran, Reason, Rule, Seq,
};
use super::operators::{Assigned, Expression};
use super::selectors::{ARGUMENTS, ArgumentsGrammar, Call, CallGrammar, Explicit};
use super::types::{
    ANNOTATIONS, AnnotationsGrammar, ArgumentType, Base, BaseKind, CREATOR_ARGUMENTS, ClassType,
    CreatorArguments, CreatorArgumentsGrammar, Dimension, EXPRESSION_ARGUMENTS,
    ExpressionArgumentsGrammar, INNER_ARGUMENTS, InnerArgumentsGrammar, Member, NameKind,
    PRIMITIVE, Type, TypeName, TypeOrVoid,
};
use crate::lexer::token::{Keyword, Punct, TokenKind};

#[derive(Clone)]
pub(crate) struct Creator {
    pub(crate) new: Lexeme,
    pub(crate) arguments: Option<Explicit>,
    pub(crate) created: Created,
}

#[derive(Clone)]
pub(crate) enum Created {
    Class(Instance<CreatorArguments>),
    Initialized {
        base: Base<CreatorArguments>,
        first: Dimension,
        more: Vec<Dimension>,
        initializer: ArrayInitializer,
    },
    Sized {
        base: Base<CreatorArguments>,
        first: Sized,
        more: Vec<Sized>,
        empty: Vec<Dimension>,
    },
}

#[derive(Clone)]
pub(crate) struct Instance<A> {
    pub(crate) annotations: Vec<Annotation>,
    pub(crate) class: ClassType<A>,
    pub(crate) call: Call,
    pub(crate) body: Option<ClassBody>,
}

#[derive(Clone)]
pub(crate) struct Inner {
    pub(crate) new: Lexeme,
    pub(crate) arguments: Option<Explicit>,
    pub(crate) instance: Instance<CreatorArguments<ArgumentType>>,
}

#[derive(Clone)]
pub(crate) struct Sized {
    pub(crate) annotations: Vec<Annotation>,
    pub(crate) open: Lexeme,
    pub(crate) size: Box<Assigned>,
    pub(crate) close: Lexeme,
}

#[derive(Clone)]
pub(crate) struct ArrayInitializer {
    pub(crate) open: Lexeme,
    pub(crate) elements: Elements,
    pub(crate) close: Lexeme,
}

#[derive(Clone)]
pub(crate) enum Elements {
    Empty,
    Comma(Lexeme),
    Listed {
        first: Box<Initializer>,
        rest: Vec<(Lexeme, Initializer)>,
        trailing: Option<Lexeme>,
    },
}

pub(super) enum Bracketed {
    Empty {
        close: Lexeme,
        more: Vec<Dimension>,
        initializer: ArrayInitializer,
    },
    Sized {
        size: Box<Assigned>,
        close: Lexeme,
        more: Vec<Sized>,
        empty: Vec<Dimension>,
        initializer: Option<ArrayInitializer>,
    },
}

pub(super) struct ArrayRest {
    annotations: Vec<Annotation>,
    open: Lexeme,
    bracketed: Bracketed,
}

pub(super) enum Tail {
    Array(Box<ArrayRest>),
    Instance(Call, Option<ClassBody>),
}

pub(super) enum Raw {
    Primitive(Lexeme, ArrayRest),
    Class(ClassType<CreatorArguments>, Tail),
}

type Read = (
    Lexeme,
    ((Option<Explicit>, (Vec<Annotation>, Raw)), Position),
);

const NEW: OneOf = OneOf(&[TokenKind::Keyword(Keyword::New)]);

const OPEN_BRACE: OneOf = OneOf(&[TokenKind::Punct(Punct::LBrace)]);

const CLOSE_BRACE: OneOf = OneOf(&[TokenKind::Punct(Punct::RBrace)]);

const OPEN_BRACKET: OneOf = OneOf(&[TokenKind::Punct(Punct::LBracket)]);

const CLOSE_BRACKET: OneOf = OneOf(&[TokenKind::Punct(Punct::RBracket)]);

const AT: OneOf = OneOf(&[TokenKind::Punct(Punct::At)]);

type SizeGrammar = Map<Expression, fn(Assigned) -> Box<Assigned>>;

const SIZE: SizeGrammar = Map(Expression, Box::new);

const ELEMENT: VariableInitializerGrammar = VariableInitializerGrammar;

pub(super) type BodyGrammar =
    Map<Seq<Peek<OneOf>, Cut<ClassBodyGrammar>>, fn(((), ClassBody)) -> ClassBody>;

pub(super) const BODY: BodyGrammar = Map(
    Seq(
        Peek(OPEN_BRACE),
        Cut(ClassBodyGrammar(TypeContext::Class(None))),
    ),
    |((), body)| body,
);

type ElementsGrammar = Alt<
    Map<Is, fn(Lexeme) -> Elements>,
    Alt<
        Map<Peek<OneOf>, fn(()) -> Elements>,
        Map<
            Seq<
                VariableInitializerGrammar,
                Seq<Many<Seq<Ahead<Is, Not>, VariableInitializerGrammar>>, Opt<Is>>,
            >,
            fn((Initializer, (Vec<(Lexeme, Initializer)>, Option<Lexeme>))) -> Elements,
        >,
    >,
>;

const ELEMENTS: ElementsGrammar = Alt(
    Map(COMMA, Elements::Comma),
    Alt(
        Map(Peek(CLOSE_BRACE), |()| Elements::Empty),
        Map(
            Seq(
                ELEMENT,
                Seq(
                    Many(Seq(
                        Ahead(COMMA, Not(TokenKind::Punct(Punct::RBrace))),
                        ELEMENT,
                    )),
                    Opt(COMMA),
                ),
            ),
            |(first, (rest, trailing))| Elements::Listed {
                first: Box::new(first),
                rest,
                trailing,
            },
        ),
    ),
);

pub(super) type ArrayInitializerGrammar =
    Map<Seq<OneOf, Seq<ElementsGrammar, Is>>, fn((Lexeme, (Elements, Lexeme))) -> ArrayInitializer>;

pub(super) const ARRAY_INITIALIZER: ArrayInitializerGrammar = Map(
    Seq(OPEN_BRACE, Seq(ELEMENTS, RIGHT_BRACE)),
    |(open, (elements, close))| ArrayInitializer {
        open,
        elements,
        close,
    },
);

type Position = (usize, Option<usize>);

#[derive(Clone, Copy)]
pub(super) struct Brackets;

impl Grammar for Brackets {
    type Output = Vec<Dimension>;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Vec<Dimension>> {
        brackets(Vec::new(), input)
    }
}

fn brackets(mut read: Vec<Dimension>, input: Input<'_>) -> Ran<'_, Vec<Dimension>> {
    match Peek(Alt(OPEN_BRACKET, AT)).run(input) {
        Err(_) => Ok((read, input)),
        Ok(_) => {
            let (((start, _), (annotations, (pair, (at, split)))), rest) = Seq(
                Here,
                Seq(
                    ANNOTATIONS,
                    Seq(Opt(Seq(OPEN_BRACKET, RIGHT_BRACKET)), Here),
                ),
            )
            .run(input)?;
            match (pair, input.scan.pushback) {
                (Some((open, close)), _) => {
                    read.push(Dimension {
                        annotations,
                        open,
                        close,
                    });
                    brackets(read, rest)
                }
                (None, PushBack::Permitted) => Ok((
                    read,
                    Input {
                        scan: Scan {
                            pushed: Some(start),
                            ..rest.scan
                        },
                        ..rest
                    },
                )),
                (None, PushBack::Refused) => Err(Failure {
                    reason: Reason::Failed(Proposition {
                        message: Message::IllegalStartOfExpression,
                        rule: Rule::Earlier(start),
                        at,
                        severed: split,
                    }),
                    committed: true,
                }),
            }
        }
    }
}

const BRACKETS: Brackets = Brackets;

type SizedLevelGrammar = Map<
    Seq<
        Peek<Ahead<Peek<Alt<OneOf, OneOf>>, Ahead<AnnotationsGrammar, Ahead<Any, Not>>>>,
        Seq<AnnotationsGrammar, Seq<Any, Seq<SizeGrammar, Is>>>,
    >,
    fn(((), (Vec<Annotation>, (Lexeme, (Box<Assigned>, Lexeme))))) -> Sized,
>;

const SIZED_LEVEL: SizedLevelGrammar = Map(
    Seq(
        Peek(Ahead(
            Peek(Alt(OPEN_BRACKET, AT)),
            Ahead(
                ANNOTATIONS,
                Ahead(Any, Not(TokenKind::Punct(Punct::RBracket))),
            ),
        )),
        Seq(ANNOTATIONS, Seq(Any, Seq(SIZE, RIGHT_BRACKET))),
    ),
    |((), (annotations, (open, (size, close))))| Sized {
        annotations,
        open,
        size,
        close,
    },
);

type EmptyLevelGrammar = Map<
    Seq<Peek<Alt<OneOf, OneOf>>, Seq<AnnotationsGrammar, Seq<Any, Seq<Is, Brackets>>>>,
    fn(((), (Vec<Annotation>, (Lexeme, (Lexeme, Vec<Dimension>))))) -> Vec<Dimension>,
>;

const EMPTY_LEVEL: EmptyLevelGrammar = Map(
    Seq(
        Peek(Alt(OPEN_BRACKET, AT)),
        Seq(ANNOTATIONS, Seq(Any, Seq(RIGHT_BRACKET, BRACKETS))),
    ),
    |((), (annotations, (open, (close, more))))| {
        std::iter::once(Dimension {
            annotations,
            open,
            close,
        })
        .chain(more)
        .collect()
    },
);

type InitializedGrammar = Alt<ArrayInitializerGrammar, Fail<ArrayInitializer>>;

const INITIALIZED: InitializedGrammar = Alt(
    ARRAY_INITIALIZER,
    Fail(Message::ArrayDimensionMissing, Rule::Current, PhantomData),
);

type BracketedGrammar = Alt<
    Map<
        Seq<OneOf, Seq<Brackets, InitializedGrammar>>,
        fn((Lexeme, (Vec<Dimension>, ArrayInitializer))) -> Bracketed,
    >,
    Map<
        Seq<
            SizeGrammar,
            Seq<
                Is,
                Seq<
                    Many<SizedLevelGrammar>,
                    Seq<Opt<EmptyLevelGrammar>, Opt<ArrayInitializerGrammar>>,
                >,
            >,
        >,
        fn(
            (
                Box<Assigned>,
                (
                    Lexeme,
                    (
                        Vec<Sized>,
                        (Option<Vec<Dimension>>, Option<ArrayInitializer>),
                    ),
                ),
            ),
        ) -> Bracketed,
    >,
>;

const BRACKETED: BracketedGrammar = Alt(
    Map(
        Seq(CLOSE_BRACKET, Seq(BRACKETS, INITIALIZED)),
        |(close, (more, initializer))| Bracketed::Empty {
            close,
            more,
            initializer,
        },
    ),
    Map(
        Seq(
            SIZE,
            Seq(
                RIGHT_BRACKET,
                Seq(
                    Many(SIZED_LEVEL),
                    Seq(Opt(EMPTY_LEVEL), Opt(ARRAY_INITIALIZER)),
                ),
            ),
        ),
        |(size, (close, (more, (empty, initializer))))| Bracketed::Sized {
            size,
            close,
            more,
            empty: empty.unwrap_or_default(),
            initializer,
        },
    ),
);

type ArrayRestGrammar = Map<
    Seq<AnnotationsGrammar, Seq<Is, BracketedGrammar>>,
    fn((Vec<Annotation>, (Lexeme, Bracketed))) -> ArrayRest,
>;

const ARRAY_REST: ArrayRestGrammar = Map(
    Seq(ANNOTATIONS, Seq(LEFT_BRACKET, BRACKETED)),
    |(annotations, (open, bracketed))| ArrayRest {
        annotations,
        open,
        bracketed,
    },
);

type SegmentArgumentsGrammar = Check<
    Seq<CreatorArgumentsGrammar, Opt<Peek<Is>>>,
    fn((CreatorArguments, Option<()>)) -> Result<CreatorArguments, Failure>,
>;

const SEGMENT_ARGUMENTS: SegmentArgumentsGrammar = Check(
    Seq(CREATOR_ARGUMENTS, Opt(Peek(DOT))),
    |(arguments, dot)| match (arguments, dot) {
        (CreatorArguments::Diamond { close, .. }, Some(())) => Err(Failure {
            reason: Reason::Failed(Proposition {
                message: Message::IllegalStartOfType,
                rule: Rule::Current,
                at: close.at + 1,
                severed: None,
            }),
            committed: true,
        }),
        (arguments, _) => Ok(arguments),
    },
);

type CreatedClassGrammar = Map<
    Seq<
        Name,
        Seq<
            Opt<SegmentArgumentsGrammar>,
            Many<
                Map<
                    Seq<Is, Seq<AnnotationsGrammar, Seq<Name, Opt<SegmentArgumentsGrammar>>>>,
                    fn(
                        (
                            Lexeme,
                            (Vec<Annotation>, (Lexeme, Option<CreatorArguments>)),
                        ),
                    ) -> Member<CreatorArguments>,
                >,
            >,
        >,
    >,
    fn(
        (
            Lexeme,
            (Option<CreatorArguments>, Vec<Member<CreatorArguments>>),
        ),
    ) -> ClassType<CreatorArguments>,
>;

const CREATED_CLASS: CreatedClassGrammar = Map(
    Seq(
        Name,
        Seq(
            Opt(SEGMENT_ARGUMENTS),
            Many(Map(
                Seq(DOT, Seq(ANNOTATIONS, Seq(Name, Opt(SEGMENT_ARGUMENTS)))),
                |(dot, (annotations, (name, arguments)))| Member {
                    lost: Vec::new(),
                    dot,
                    annotations,
                    name,
                    arguments,
                },
            )),
        ),
    ),
    |(name, (arguments, members))| ClassType {
        name: TypeName {
            lexeme: name,
            kind: NameKind::Plain,
        },
        arguments,
        members,
    },
);

type TailGrammar = Alt<
    Map<ArrayRestGrammar, fn(ArrayRest) -> Tail>,
    Alt<Map<Seq<CallGrammar, Opt<BodyGrammar>>, fn((Call, Option<ClassBody>)) -> Tail>, Fail<Tail>>,
>;

const TAIL: TailGrammar = Alt(
    Map(ARRAY_REST, |rest| Tail::Array(Box::new(rest))),
    Alt(
        Map(Seq(CallGrammar(Expression), Opt(BODY)), |(call, body)| {
            Tail::Instance(call, body)
        }),
        Fail(Message::ExpectedParenOrBracket, Rule::Current, PhantomData),
    ),
);

type ClassRawGrammar =
    Map<Seq<CreatedClassGrammar, TailGrammar>, fn((ClassType<CreatorArguments>, Tail)) -> Raw>;

const CLASS_RAW: ClassRawGrammar = Map(Seq(CREATED_CLASS, TAIL), |(class, tail)| {
    Raw::Class(class, tail)
});

type PlainGrammar = Seq<
    AnnotationsGrammar,
    Alt<Map<Seq<OneOf, ArrayRestGrammar>, fn((Lexeme, ArrayRest)) -> Raw>, ClassRawGrammar>,
>;

const PLAIN: PlainGrammar = Seq(
    ANNOTATIONS,
    Alt(
        Map(Seq(PRIMITIVE, ARRAY_REST), |(keyword, rest)| {
            Raw::Primitive(keyword, rest)
        }),
        CLASS_RAW,
    ),
);

type TypedGrammar = Seq<
    AnnotationsGrammar,
    Alt<Map<Seq<Peek<OneOf>, Cut<Fail<Raw>>>, fn(((), Raw)) -> Raw>, ClassRawGrammar>,
>;

const TYPED: TypedGrammar = Seq(
    ANNOTATIONS,
    Alt(
        Map(
            Seq(
                Peek(PRIMITIVE),
                Cut(Fail(
                    Message::Expected(Accept::Identifier),
                    Rule::PreviousEnd,
                    PhantomData,
                )),
            ),
            |((), illegal)| illegal,
        ),
        CLASS_RAW,
    ),
);

pub(super) type CreatorGrammar = Check<
    Seq<
        OneOf,
        Seq<
            Alt<
                Map<
                    Seq<ExpressionArgumentsGrammar, TypedGrammar>,
                    fn(
                        (Explicit, (Vec<Annotation>, Raw)),
                    ) -> (Option<Explicit>, (Vec<Annotation>, Raw)),
                >,
                Map<
                    PlainGrammar,
                    fn((Vec<Annotation>, Raw)) -> (Option<Explicit>, (Vec<Annotation>, Raw)),
                >,
            >,
            Here,
        >,
    >,
    fn(Read) -> Result<Creator, Failure>,
>;

pub(super) const CREATOR: CreatorGrammar = Check(
    Seq(
        NEW,
        Seq(
            Alt(
                Map(Seq(EXPRESSION_ARGUMENTS, TYPED), |(arguments, raw)| {
                    (Some(arguments), raw)
                }),
                Map(PLAIN, |raw| (None, raw)),
            ),
            Here,
        ),
    ),
    create,
);

fn create((new, ((arguments, (annotations, raw)), (at, split))): Read) -> Result<Creator, Failure> {
    let refused = |message, earlier: usize| Failure {
        reason: Reason::Failed(Proposition {
            message,
            rule: Rule::Earlier(earlier),
            at,
            severed: split,
        }),
        committed: true,
    };
    let array = |base: Base<CreatorArguments>, rest: ArrayRest, diamond: Option<Lexeme>| {
        let created = match rest.bracketed {
            Bracketed::Empty {
                close,
                more,
                initializer,
            } => Created::Initialized {
                base,
                first: Dimension {
                    annotations: rest.annotations,
                    open: rest.open,
                    close,
                },
                more,
                initializer,
            },
            Bracketed::Sized {
                initializer: Some(initializer),
                ..
            } => {
                return Err(refused(
                    Message::DimensionAndInitializer,
                    initializer.open.at,
                ));
            }
            Bracketed::Sized {
                size,
                close,
                more,
                empty,
                initializer: None,
            } => Created::Sized {
                base,
                first: Sized {
                    annotations: rest.annotations,
                    open: rest.open,
                    size,
                    close,
                },
                more,
                empty,
            },
        };
        match (diamond, &arguments) {
            (Some(open), _) => Err(refused(Message::ArrayWithDiamond, open.at)),
            (None, Some(arguments)) => Err(refused(
                Message::ArrayWithTypeArguments,
                tree_position(&arguments.first.ty),
            )),
            (None, None) => Ok(created),
        }
    };
    let created = match raw {
        Raw::Class(class, Tail::Instance(call, body)) => Created::Class(Instance {
            annotations,
            class,
            call,
            body,
        }),
        Raw::Class(class, Tail::Array(rest)) => {
            let diamond = std::iter::once(class.arguments.as_ref())
                .chain(class.members.iter().map(|member| member.arguments.as_ref()))
                .rev()
                .find_map(|listed| listed)
                .and_then(|listed| match listed {
                    CreatorArguments::Diamond { open, .. } => Some(*open),
                    CreatorArguments::Arguments(_) => None,
                });
            let base = Base {
                annotations,
                kind: BaseKind::Class(class),
            };
            array(base, *rest, diamond)?
        }
        Raw::Primitive(keyword, rest) => {
            let base = Base {
                annotations,
                kind: BaseKind::Primitive(keyword),
            };
            array(base, rest, None)?
        }
    };
    Ok(Creator {
        new,
        arguments,
        created,
    })
}

fn tree_position(argument: &TypeOrVoid) -> usize {
    let annotated = |annotations: &[Annotation], otherwise: usize| {
        annotations
            .first()
            .map_or(otherwise, |annotation| annotation.at.at)
    };
    match argument {
        TypeOrVoid::Void {
            annotations,
            keyword,
        } => annotated(annotations, keyword.at),
        TypeOrVoid::Type(Type { base, dimensions }) => match (&base.kind, dimensions.first()) {
            (BaseKind::Primitive(_), Some(dimension)) => dimension.open.at,
            (BaseKind::Class(_), Some(dimension)) => {
                annotated(&dimension.annotations, dimension.open.at)
            }
            (BaseKind::Primitive(keyword), None) => annotated(&base.annotations, keyword.at),
            (BaseKind::Class(class), None) => match (class.members.last(), &class.arguments) {
                (Some(member), _) => member.arguments.as_ref().map_or_else(
                    || annotated(&member.annotations, annotated(&member.lost, member.dot.at)),
                    |listed| listed.open.at,
                ),
                (None, Some(listed)) => listed.open.at,
                (None, None) => annotated(&base.annotations, class.name.lexeme.at),
            },
        },
    }
}

pub(super) type InnerGrammar = Map<
    Seq<
        OneOf,
        Seq<
            Opt<ExpressionArgumentsGrammar>,
            Seq<
                AnnotationsGrammar,
                Seq<Name, Seq<Opt<InnerArgumentsGrammar>, Seq<ArgumentsGrammar, Opt<BodyGrammar>>>>,
            >,
        >,
    >,
    fn(
        (
            Lexeme,
            (
                Option<Explicit>,
                (
                    Vec<Annotation>,
                    (
                        Lexeme,
                        (
                            Option<CreatorArguments<ArgumentType>>,
                            (Call, Option<ClassBody>),
                        ),
                    ),
                ),
            ),
        ),
    ) -> Inner,
>;

pub(super) const INNER: InnerGrammar = Map(
    Seq(
        NEW,
        Seq(
            Opt(EXPRESSION_ARGUMENTS),
            Seq(
                ANNOTATIONS,
                Seq(Name, Seq(Opt(INNER_ARGUMENTS), Seq(ARGUMENTS, Opt(BODY)))),
            ),
        ),
    ),
    |(new, (arguments, (annotations, (name, (listed, (call, body))))))| Inner {
        new,
        arguments,
        instance: Instance {
            annotations,
            class: ClassType {
                name: TypeName {
                    lexeme: name,
                    kind: NameKind::Plain,
                },
                arguments: listed,
                members: Vec::new(),
            },
            call,
            body,
        },
    },
);

#[cfg(test)]
mod tests {
    use crate::parser::operators::Expression;
    use crate::parser::projection::Tree;
    use crate::parser::{Diagnostic, ParseError};
    use crate::parser::{Parser, Scanned};

    #[test]
    fn when_expression_with_each_creation_then_returns_its_tree_or_javac_s_error() {
        let cases = [
            (
                "new <a.B<C>>D[1];",
                Err((8, "cannot create array with type arguments")),
            ),
            (
                "new <@A a.B>C[1];",
                Err((9, "cannot create array with type arguments")),
            ),
            (
                "new <a.@X B>C[1];",
                Err((7, "cannot create array with type arguments")),
            ),
            (
                "new <B @X []>C[1];",
                Err((7, "cannot create array with type arguments")),
            ),
            (
                "new <@A B<C>>D[1];",
                Err((9, "cannot create array with type arguments")),
            ),
            (
                "new <int @X []>C[1];",
                Err((12, "cannot create array with type arguments")),
            ),
            (
                "new <@A int>C[1];",
                Err((5, "cannot create array with type arguments")),
            ),
            (
                "new A[1][2][];",
                Ok(
                    "(NewArray (ClassType) (Dimension (Literal)) (Dimension (Literal)) (Dimension))",
                ),
            ),
            (
                "new <T>A[1];",
                Err((5, "cannot create array with type arguments")),
            ),
            (
                "new <a\n.B>C[1];",
                Err((7, "cannot create array with type arguments")),
            ),
            (
                "new <B<C>>D[1];",
                Err((6, "cannot create array with type arguments")),
            ),
            (
                "new <B[]>C[1];",
                Err((6, "cannot create array with type arguments")),
            ),
            (
                "new <@A B>C[1];",
                Err((5, "cannot create array with type arguments")),
            ),
            (
                "new <a.B<C>.D>E[1];",
                Err((11, "cannot create array with type arguments")),
            ),
            (
                "new <int>A[1];",
                Err((5, "cannot create array with type arguments")),
            ),
            (
                "new <void>A[1];",
                Err((5, "cannot create array with type arguments")),
            ),
            (
                "new <@A void>A[1];",
                Err((5, "cannot create array with type arguments")),
            ),
            (
                "new A<B>[1]",
                Ok("(NewArray (ClassType (TypeArguments (ClassType))) (Dimension (Literal)))"),
            ),
            ("new A<>[1];", Err((5, "cannot create array with '<>'"))),
            (
                "new A<B>.C<>[1];",
                Err((10, "cannot create array with '<>'")),
            ),
            ("new int[] @A {};", Err((10, "illegal start of expression"))),
            (
                "new int[1] {};",
                Err((
                    11,
                    "array creation with both dimension expression and initialization is illegal",
                )),
            ),
            ("new A<>.()", Err((7, "illegal start of type"))),
            ("new A<B>.C<>.D()", Err((12, "illegal start of type"))),
            ("new A[1][] @B; }", Err((11, "illegal start of expression"))),
            ("new int[] @A(1 2) {}", Err((14, "')' expected"))),
            ("new A()", Ok("(NewClass (ClassType) (Arguments))")),
            (
                "new A<>()",
                Ok("(NewClass (ClassType (TypeArguments)) (Arguments))"),
            ),
            (
                "new <T>A<B>.C<D>(1) {}",
                Ok(
                    "(NewClass (TypeArguments (ClassType)) (ClassType (TypeArguments (ClassType)) (TypeArguments (ClassType))) (Arguments (Literal)) (ClassBody))",
                ),
            ),
            (
                "new @A int[1] @B [2][]",
                Ok(
                    "(NewArray (PrimitiveType (Annotation (QualifiedName))) (Dimension (Literal)) (Dimension (Annotation (QualifiedName)) (Literal)) (Dimension))",
                ),
            ),
            (
                "new A[] {1, {}, {,}, {2,}}",
                Ok(
                    "(NewArray (ArrayType (ClassType) (Dimension)) (ArrayInitializer (Literal) (ArrayInitializer) (ArrayInitializer) (ArrayInitializer (Literal))))",
                ),
            ),
            (
                "new int[] @A [] {}",
                Ok(
                    "(NewArray (ArrayType (PrimitiveType) (Dimension) (Dimension (Annotation (QualifiedName)))) (ArrayInitializer))",
                ),
            ),
            (
                "a.new <T>@A B<>() {}",
                Ok(
                    "(NewClass (Name) (TypeArguments (ClassType)) (ClassType (Annotation (QualifiedName)) (TypeArguments)) (Arguments) (ClassBody))",
                ),
            ),
            (
                "a.new B<C, void>()",
                Ok(
                    "(NewClass (Name) (ClassType (TypeArguments (ClassType) (VoidType))) (Arguments))",
                ),
            ),
            (
                "new A()[0]",
                Ok("(ArrayAccess (NewClass (ClassType) (Arguments)) (Literal))"),
            ),
            ("new <T>int[1]", Err((7, "<identifier> expected"))),
            ("new <T>A[1]", Err((5, "reached end of file while parsing"))),
            ("new A<>[1]", Err((5, "reached end of file while parsing"))),
            ("new A<>.B()", Err((7, "illegal start of type"))),
            ("new A;", Err((5, "'(' or '[' expected"))),
            ("new A.()", Err((6, "<identifier> expected"))),
            ("new int;", Err((7, "'[' expected"))),
            ("new int @A;", Err((10, "'[' expected"))),
            ("new int[];", Err((9, "array dimension missing"))),
            ("new int[] @A {}", Err((10, "illegal start of expression"))),
            (
                "new int[] @A",
                Err((10, "reached end of file while parsing")),
            ),
            (
                "new int[1] {}",
                Err((11, "reached end of file while parsing")),
            ),
            ("new A[][1]", Err((8, "']' expected"))),
            ("new A[1][][2]", Err((11, "']' expected"))),
            ("new A[1;", Err((7, "']' expected"))),
            ("new A[1] @B; }", Err((13, "illegal start of expression"))),
            (
                "new A[1] @B",
                Err((11, "reached end of file while parsing")),
            ),
            (
                "new A[1] @B [2] @C [] []",
                Ok(
                    "(NewArray (ClassType) (Dimension (Literal)) (Dimension (Annotation (QualifiedName)) (Literal)) (Dimension (Annotation (QualifiedName))) (Dimension))",
                ),
            ),
            ("new A[1][] @B [2]", Err((15, "']' expected"))),
            ("new int[] {1 2}", Err((12, "'}' expected"))),
            ("new int[] {,1}", Err((12, "'}' expected"))),
            ("a.new B[1]", Err((7, "'(' expected"))),
            ("a.new B.C()", Err((7, "'(' expected"))),
            ("a.new B<?>()", Err((8, "illegal start of type"))),
            ("a.new int()", Err((5, "<identifier> expected"))),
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
