use std::marker::PhantomData;

use super::declarations::{Compound, VariableType};
use super::grammar::{
    AT, Accept, Ahead, Alt, Check, Cut, DOT, Fail, Failure, Grammar, Input, Is, LEFT_BRACKET,
    Legacy, Lexeme, Many, Map, Message, Name, OneOf, Opt, Peek, Probe, Proposition, RIGHT_BRACKET,
    Ran, Reason, Rule, Seq, Woven,
};
use super::projection::{Construct, Piece, project};
use super::{ParseError, Parsed, Parser};
use crate::lexer::token::{Keyword, Punct, TokenKind};
use crate::parser::syntax::{Element, Node, NodeKind};

impl Parser<'_> {
    pub(super) fn annotations(&mut self) -> Result<Vec<Element>, ParseError> {
        let annotations = self.read(ANNOTATIONS)?;
        Ok(annotations
            .into_iter()
            .flat_map(|annotation| self.thread(Piece::Woven(annotation)))
            .collect())
    }

    pub(super) fn declarator_dimensions(
        &mut self,
        out: &mut Vec<Element>,
    ) -> Result<DeclaratorShape, ParseError> {
        let dimensions = self.read(DIMENSIONS)?;
        let first = dimensions.first().map_or(Dimensions::Absent, |first| {
            shape(std::slice::from_ref(first))
        });
        out.extend(
            dimensions
                .into_iter()
                .map(|dimension| self.weave(project(Construct::Dimension(dimension)))),
        );
        Ok(DeclaratorShape(first))
    }

    pub(super) fn dimensions(&mut self, out: &mut Vec<Element>) -> Result<Dimensions, ParseError> {
        let dimensions = self.read(DIMENSIONS)?;
        let shape = shape(&dimensions);
        out.extend(
            dimensions
                .into_iter()
                .map(|dimension| self.weave(project(Construct::Dimension(dimension)))),
        );
        Ok(shape)
    }

    pub(super) fn creator_type_arguments(&mut self) -> Parsed {
        match self.kind(1) {
            TokenKind::Punct(Punct::Gt) => {
                let mut children = Vec::new();
                self.bump(&mut children);
                self.bump(&mut children);
                Ok(Element::Node(Node {
                    kind: NodeKind::TypeArguments,
                    children,
                }))
            }
            _ => self.type_arguments(),
        }
    }

    pub(super) fn type_arguments(&mut self) -> Parsed {
        let mut children = Vec::new();
        self.bump(&mut children);
        loop {
            let wildcard = self.probe(|p| {
                let mut ignored = Vec::new();
                while p.kind(0) == TokenKind::Punct(Punct::At) {
                    p.annotation()?;
                }
                p.bump(&mut ignored);
                Ok(ignored.last().cloned())
            });
            match wildcard {
                Ok(Some(Element::Token(question)))
                    if question.kind == TokenKind::Punct(Punct::Question) =>
                {
                    let mut argument = Vec::new();
                    while self.kind(0) == TokenKind::Punct(Punct::At) {
                        argument.push(self.annotation()?);
                    }
                    if self.kind(1) == TokenKind::Identifier {
                        return self.fail(">, extends, or super expected");
                    }
                    self.bump(&mut argument);
                    match self.kind(0) {
                        TokenKind::Keyword(Keyword::Extends | Keyword::Super) => {
                            self.bump(&mut argument);
                            argument.push(self.take(TYPE_OR_VOID, Construct::TypeOrVoid)?);
                        }
                        TokenKind::Keyword(
                            Keyword::Underscore | Keyword::Assert | Keyword::Enum,
                        ) => self.name(&mut argument)?,
                        _ => {}
                    }
                    children.push(Element::Node(Node {
                        kind: NodeKind::Wildcard,
                        children: argument,
                    }));
                }
                _ => children.push(self.take(TYPE_OR_VOID, Construct::TypeOrVoid)?),
            }
            match self.kind(0) {
                TokenKind::Punct(Punct::Comma) => self.bump(&mut children),
                _ => break,
            }
        }
        self.close_angle(&mut children, "> or ',' expected")?;
        Ok(Element::Node(Node {
            kind: NodeKind::TypeArguments,
            children,
        }))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Dimensions {
    Absent,
    Plain,
    Annotated,
}

pub(super) struct DeclaratorShape(Dimensions);

impl DeclaratorShape {
    pub(super) fn declare(self, ty: VariableType) -> Result<Compound, ParseError> {
        match (ty, self.0) {
            (VariableType::Restricted(error), _)
            | (VariableType::Var(error), Dimensions::Plain)
            | (VariableType::VarArray(error), Dimensions::Absent | Dimensions::Plain) => Err(error),
            (VariableType::Var(error), Dimensions::Absent | Dimensions::Annotated)
            | (VariableType::VarArray(error), Dimensions::Annotated) => {
                Ok(Compound::Var(error.offset))
            }
            (VariableType::Explicit, _) => Ok(Compound::Other),
        }
    }
}

pub(super) enum Restriction {
    Unrestricted,
    Var(Arrayed, Failure),
    Restricted(Failure),
}

pub(super) enum Arrayed {
    No,
    Yes,
}

#[derive(Clone, Copy)]
pub(super) enum NameKind {
    Plain,
    Var,
    Restricted(&'static str),
}

#[derive(Clone, Copy)]
pub(super) struct TypeName {
    pub(super) lexeme: Lexeme,
    pub(super) kind: NameKind,
}

pub(super) struct Member {
    pub(super) dot: Lexeme,
    pub(super) annotations: Vec<Woven>,
    pub(super) name: Lexeme,
    pub(super) arguments: Option<Woven>,
}

pub(super) struct ClassType {
    pub(super) name: TypeName,
    pub(super) arguments: Option<Woven>,
    pub(super) members: Vec<Member>,
}

pub(super) enum BaseKind {
    Primitive(Lexeme),
    Class(ClassType),
}

pub(super) struct Base {
    pub(super) annotations: Vec<Woven>,
    pub(super) kind: BaseKind,
}

pub(super) struct Type {
    pub(super) base: Base,
    pub(super) dimensions: Vec<Dimension>,
}

pub(super) enum TypeOrVoid {
    Void {
        annotations: Vec<Woven>,
        keyword: Lexeme,
    },
    Type(Type),
}

pub(super) struct Unrestricted<T>(T);

const RESTRICTED_TYPE_NAMES: [&str; 5] = ["var", "yield", "record", "sealed", "permits"];

impl Type {
    pub(super) fn named(&self) -> Option<TypeName> {
        match &self.base {
            Base {
                annotations,
                kind:
                    BaseKind::Class(ClassType {
                        name,
                        arguments: None,
                        members,
                    }),
            } if annotations.is_empty() && members.is_empty() => Some(*name),
            Base { .. } => None,
        }
    }

    pub(super) fn restriction(&self) -> Restriction {
        let at = |name: Lexeme| {
            self.dimensions
                .first()
                .map_or(name.at, |dimension| dimension.open.at)
        };
        let failure = |word: &'static str, name: Lexeme| Failure {
            reason: Reason::Failed(Proposition {
                message: Message::NotAllowedHere(word),
                rule: Rule::Current,
                at: at(name),
                split: None,
            }),
            committed: true,
        };
        match (self.named(), shape(&self.dimensions)) {
            (
                None
                | Some(TypeName {
                    kind: NameKind::Plain,
                    ..
                }),
                _,
            )
            | (
                Some(TypeName {
                    kind: NameKind::Var | NameKind::Restricted(_),
                    ..
                }),
                Dimensions::Annotated,
            ) => Restriction::Unrestricted,
            (
                Some(TypeName {
                    lexeme,
                    kind: NameKind::Var,
                }),
                Dimensions::Absent,
            ) => Restriction::Var(Arrayed::No, failure("var", lexeme)),
            (
                Some(TypeName {
                    lexeme,
                    kind: NameKind::Var,
                }),
                Dimensions::Plain,
            ) => Restriction::Var(Arrayed::Yes, failure("var", lexeme)),
            (
                Some(TypeName {
                    lexeme,
                    kind: NameKind::Restricted(word),
                }),
                Dimensions::Absent | Dimensions::Plain,
            ) => Restriction::Restricted(failure(word, lexeme)),
        }
    }
}

impl TypeOrVoid {
    pub(super) fn restriction(&self) -> Restriction {
        match self {
            TypeOrVoid::Void { .. } => Restriction::Unrestricted,
            TypeOrVoid::Type(ty) => ty.restriction(),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct SimpleName;

impl Grammar for SimpleName {
    type Output = TypeName;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, TypeName> {
        let (name, rest) = Name.run(input)?;
        let spelled = &input.scan.source[name.token.start..name.token.end];
        let kind = match RESTRICTED_TYPE_NAMES.iter().find(|word| **word == spelled) {
            Some(&"var") => NameKind::Var,
            Some(word) => NameKind::Restricted(word),
            None => NameKind::Plain,
        };
        Ok((TypeName { lexeme: name, kind }, rest))
    }
}

pub(super) struct Dimension {
    pub(super) annotations: Vec<Woven>,
    pub(super) open: Lexeme,
    pub(super) close: Lexeme,
}

pub(super) fn shape(dimensions: &[Dimension]) -> Dimensions {
    match (
        dimensions.is_empty(),
        dimensions
            .iter()
            .any(|dimension| !dimension.annotations.is_empty()),
    ) {
        (true, _) => Dimensions::Absent,
        (false, false) => Dimensions::Plain,
        (false, true) => Dimensions::Annotated,
    }
}

type AnnotationsGrammar = Many<Map<Seq<Peek<Is>, Legacy>, fn(((), Woven)) -> Woven>>;

const ANNOTATIONS: AnnotationsGrammar = Many(Map(
    Seq(Peek(AT), Legacy(|parser| parser.annotation())),
    |((), woven)| woven,
));

type DimensionGrammar =
    Map<Seq<AnnotationsGrammar, Seq<Is, Is>>, fn((Vec<Woven>, (Lexeme, Lexeme))) -> Dimension>;

const DIMENSION: DimensionGrammar = Map(
    Seq(ANNOTATIONS, Seq(LEFT_BRACKET, RIGHT_BRACKET)),
    |(annotations, (open, close))| Dimension {
        annotations,
        open,
        close,
    },
);

type DimensionsGrammar =
    Many<Map<Seq<Peek<DimensionGrammar>, DimensionGrammar>, fn(((), Dimension)) -> Dimension>>;

pub(super) const DIMENSIONS: DimensionsGrammar =
    Many(Map(Seq(Peek(DIMENSION), DIMENSION), |((), dimension)| {
        dimension
    }));

const PRIMITIVE: OneOf = OneOf(&[
    TokenKind::Keyword(Keyword::Boolean),
    TokenKind::Keyword(Keyword::Byte),
    TokenKind::Keyword(Keyword::Short),
    TokenKind::Keyword(Keyword::Int),
    TokenKind::Keyword(Keyword::Long),
    TokenKind::Keyword(Keyword::Char),
    TokenKind::Keyword(Keyword::Float),
    TokenKind::Keyword(Keyword::Double),
]);

const NAME_START: OneOf = OneOf(&[
    TokenKind::Identifier,
    TokenKind::Keyword(Keyword::Underscore),
    TokenKind::Keyword(Keyword::Assert),
    TokenKind::Keyword(Keyword::Enum),
]);

const MEMBER_START: Alt<OneOf, OneOf> =
    Alt(NAME_START, OneOf(&[TokenKind::Keyword(Keyword::This)]));

const LESS_THAN: OneOf = OneOf(&[TokenKind::Punct(Punct::Lt)]);

type ArgumentsGrammar = Map<Seq<Peek<OneOf>, Legacy>, fn(((), Woven)) -> Woven>;

const ARGUMENTS: ArgumentsGrammar = Map(
    Seq(Peek(LESS_THAN), Legacy(|parser| parser.type_arguments())),
    |((), arguments)| arguments,
);

const CREATOR_ARGUMENTS: ArgumentsGrammar = Map(
    Seq(
        Peek(LESS_THAN),
        Legacy(|parser| parser.creator_type_arguments()),
    ),
    |((), arguments)| arguments,
);

type MemberGrammar = Map<
    Seq<
        Peek<Ahead<Seq<Is, AnnotationsGrammar>, Alt<OneOf, OneOf>>>,
        Seq<Is, Seq<AnnotationsGrammar, Seq<Name, Opt<ArgumentsGrammar>>>>,
    >,
    fn(((), (Lexeme, (Vec<Woven>, (Lexeme, Option<Woven>))))) -> Member,
>;

type ClassTypeGrammar = Map<
    Seq<SimpleName, Seq<Opt<ArgumentsGrammar>, Many<MemberGrammar>>>,
    fn((TypeName, (Option<Woven>, Vec<Member>))) -> ClassType,
>;

macro_rules! class_type {
    ($arguments:expr) => {
        Map(
            Seq(
                SimpleName,
                Seq(
                    Opt($arguments),
                    Many(Map(
                        Seq(
                            Peek(Ahead(Seq(DOT, ANNOTATIONS), MEMBER_START)),
                            Seq(DOT, Seq(ANNOTATIONS, Seq(Name, Opt($arguments)))),
                        ),
                        |((), (dot, (annotations, (name, arguments))))| Member {
                            dot,
                            annotations,
                            name,
                            arguments,
                        },
                    )),
                ),
            ),
            |(name, (arguments, members))| ClassType {
                name,
                arguments,
                members,
            },
        )
    };
}

pub(super) const CLASS_TYPE: ClassTypeGrammar = class_type!(ARGUMENTS);

const CREATED_CLASS_TYPE: ClassTypeGrammar = class_type!(CREATOR_ARGUMENTS);

type BaseGrammar = Map<
    Seq<
        AnnotationsGrammar,
        Alt<
            Map<OneOf, fn(Lexeme) -> BaseKind>,
            Alt<
                Map<Seq<Peek<OneOf>, Cut<ClassTypeGrammar>>, fn(((), ClassType)) -> BaseKind>,
                Fail<BaseKind>,
            >,
        >,
    >,
    fn((Vec<Woven>, BaseKind)) -> Base,
>;

macro_rules! base {
    ($class:expr, $fallback:expr) => {
        Map(
            Seq(
                ANNOTATIONS,
                Alt(
                    Map(PRIMITIVE, BaseKind::Primitive),
                    Alt(
                        Map(Seq(Peek(NAME_START), Cut($class)), |((), class)| {
                            BaseKind::Class(class)
                        }),
                        $fallback,
                    ),
                ),
            ),
            |(annotations, kind)| Base { annotations, kind },
        )
    };
}

pub(super) const TYPE_BASE: BaseGrammar = base!(
    CLASS_TYPE,
    Fail(Message::IllegalStartOfType, Rule::Current, PhantomData)
);

type UncheckedGrammar =
    Map<Seq<BaseGrammar, DimensionsGrammar>, fn((Base, Vec<Dimension>)) -> Type>;

pub(super) const UNCHECKED_TYPE: UncheckedGrammar =
    Map(Seq(TYPE_BASE, DIMENSIONS), |(base, dimensions)| Type {
        base,
        dimensions,
    });

pub(super) const CREATED_TYPE: UncheckedGrammar = Map(
    Seq(
        base!(
            CREATED_CLASS_TYPE,
            Fail(
                Message::Expected(Accept::Identifier),
                Rule::PreviousEnd,
                PhantomData
            )
        ),
        DIMENSIONS,
    ),
    |(base, dimensions)| Type { base, dimensions },
);

type ThrownGrammar = Map<
    Seq<Seq<AnnotationsGrammar, ClassTypeGrammar>, DimensionsGrammar>,
    fn(((Vec<Woven>, ClassType), Vec<Dimension>)) -> Type,
>;

pub(super) const THROWN_TYPE: ThrownGrammar = Map(
    Seq(Seq(ANNOTATIONS, CLASS_TYPE), DIMENSIONS),
    |((annotations, class), dimensions)| Type {
        base: Base {
            annotations,
            kind: BaseKind::Class(class),
        },
        dimensions,
    },
);

type TypeGrammar = Map<
    Seq<UncheckedGrammar, Opt<Seq<Peek<Is>, Alt<Probe<AnnotationsGrammar, Is>, Cut<Fail<()>>>>>>,
    fn((Type, Option<((), ())>)) -> Type,
>;

pub(super) const TYPE: TypeGrammar = Map(
    Seq(
        UNCHECKED_TYPE,
        Opt(Seq(
            Peek(AT),
            Alt(
                Probe(ANNOTATIONS, LEFT_BRACKET),
                Cut(Fail(
                    Message::IllegalStartOfType,
                    Rule::Current,
                    PhantomData,
                )),
            ),
        )),
    ),
    |(ty, _)| ty,
);

const VOID: OneOf = OneOf(&[TokenKind::Keyword(Keyword::Void)]);

const ANNOTATED: fn((Vec<Woven>, TypeOrVoid)) -> TypeOrVoid = |(annotations, read)| match read {
    TypeOrVoid::Void { keyword, .. } => TypeOrVoid::Void {
        annotations,
        keyword,
    },
    TypeOrVoid::Type(Type { base, dimensions }) => TypeOrVoid::Type(Type {
        base: Base {
            annotations: annotations.into_iter().chain(base.annotations).collect(),
            kind: base.kind,
        },
        dimensions,
    }),
};

type TypeOrVoidGrammar<G> = Map<
    Seq<
        AnnotationsGrammar,
        Alt<Map<OneOf, fn(Lexeme) -> TypeOrVoid>, Map<G, fn(Type) -> TypeOrVoid>>,
    >,
    fn((Vec<Woven>, TypeOrVoid)) -> TypeOrVoid,
>;

macro_rules! type_or_void {
    ($ty:expr) => {
        Map(
            Seq(
                ANNOTATIONS,
                Alt(
                    Map(VOID, |keyword| TypeOrVoid::Void {
                        annotations: Vec::new(),
                        keyword,
                    }),
                    Map($ty, TypeOrVoid::Type),
                ),
            ),
            ANNOTATED,
        )
    };
}

pub(super) const TYPE_OR_VOID: TypeOrVoidGrammar<TypeGrammar> = type_or_void!(TYPE);

pub(super) const UNCHECKED_TYPE_OR_VOID: TypeOrVoidGrammar<UncheckedGrammar> =
    type_or_void!(UNCHECKED_TYPE);

type UnrestrictedGrammar<G, T> = Check<G, fn(T) -> Result<Unrestricted<T>, Failure>>;

pub(super) const UNRESTRICTED_TYPE: UnrestrictedGrammar<TypeGrammar, Type> =
    Check(TYPE, |ty| match ty.restriction() {
        Restriction::Unrestricted => Ok(Unrestricted(ty)),
        Restriction::Var(_, failure) | Restriction::Restricted(failure) => Err(failure),
    });

const UNRESTRICTED: fn(TypeOrVoid) -> Result<Unrestricted<TypeOrVoid>, Failure> =
    |ty| match ty.restriction() {
        Restriction::Unrestricted => Ok(Unrestricted(ty)),
        Restriction::Var(_, failure) | Restriction::Restricted(failure) => Err(failure),
    };

pub(super) const UNRESTRICTED_TYPE_OR_VOID: UnrestrictedGrammar<
    TypeOrVoidGrammar<TypeGrammar>,
    TypeOrVoid,
> = Check(TYPE_OR_VOID, UNRESTRICTED);

pub(super) const UNRESTRICTED_UNCHECKED_TYPE_OR_VOID: UnrestrictedGrammar<
    TypeOrVoidGrammar<UncheckedGrammar>,
    TypeOrVoid,
> = Check(UNCHECKED_TYPE_OR_VOID, UNRESTRICTED);

impl From<Unrestricted<Type>> for Construct {
    fn from(Unrestricted(ty): Unrestricted<Type>) -> Self {
        Construct::Type(ty)
    }
}

impl From<Unrestricted<TypeOrVoid>> for Construct {
    fn from(Unrestricted(ty): Unrestricted<TypeOrVoid>) -> Self {
        Construct::TypeOrVoid(ty)
    }
}

#[cfg(test)]
mod tests {
    use super::Dimensions;
    use crate::parser::syntax::Element;
    use crate::parser::{Parser, Scanned};

    #[test]
    fn when_annotations_with_each_source_then_returns_the_annotations_read() {
        let cases = [
            (
                "@A @B(1) x",
                "(Annotation (QualifiedName))(Annotation (QualifiedName) (AnnotationArguments (Literal)))",
                "@A @B(1)",
            ),
            ("@A x", "(Annotation (QualifiedName))", "@A"),
            ("x", "", ""),
        ];
        for (source, trees, text) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let annotations = parser.annotations().expect("the annotations read");

            let shown: String = annotations
                .iter()
                .map(|element| match element {
                    Element::Node(node) => node.to_string(),
                    Element::Token(_) => String::new(),
                })
                .collect();
            let read: String = annotations
                .iter()
                .flat_map(Element::tokens)
                .map(|token| &source[token.start..token.end])
                .collect();
            assert_eq!((shown.as_str(), read.as_str()), (trees, text), "{source}");
        }
    }

    #[test]
    fn when_dimensions_with_each_shape_then_returns_the_dimensions_read_and_their_shape() {
        let cases = [
            (
                "[] [] x",
                "(Dimension)(Dimension)",
                "[] []",
                Dimensions::Plain,
            ),
            (
                "[] @A [] x",
                "(Dimension)(Dimension (Annotation (QualifiedName)))",
                "[] @A []",
                Dimensions::Annotated,
            ),
            ("@A x", "", "", Dimensions::Absent),
            ("[ x", "", "", Dimensions::Absent),
        ];
        for (source, trees, text, shape) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);
            let mut dimensions = Vec::new();

            let read_shape = parser
                .dimensions(&mut dimensions)
                .expect("the dimensions read");

            let shown: String = dimensions
                .iter()
                .map(|element| match element {
                    Element::Node(node) => node.to_string(),
                    Element::Token(_) => String::new(),
                })
                .collect();
            let read: String = dimensions
                .iter()
                .flat_map(Element::tokens)
                .map(|token| &source[token.start..token.end])
                .collect();
            assert_eq!(
                (shown.as_str(), read.as_str(), read_shape),
                (trees, text, shape),
                "{source}"
            );
        }
    }

    type Take<'c> = &'c dyn Fn(&mut Parser) -> crate::parser::Parsed;

    type Case<'c> = (
        &'c str,
        Take<'c>,
        Result<(&'c str, &'c str), (usize, &'c str)>,
    );

    #[test]
    fn when_take_with_each_type_construct_then_returns_its_tree_or_javac_s_error() {
        let ty: Take = &|p| p.take(super::TYPE, super::super::projection::Construct::Type);
        let unchecked: Take = &|p| {
            p.take(
                super::UNCHECKED_TYPE,
                super::super::projection::Construct::Type,
            )
        };
        let created: Take = &|p| {
            p.take(
                super::CREATED_TYPE,
                super::super::projection::Construct::Type,
            )
        };
        let type_or_void: Take = &|p| {
            p.take(
                super::TYPE_OR_VOID,
                super::super::projection::Construct::TypeOrVoid,
            )
        };
        let unrestricted: Take = &|p| {
            p.take(
                super::UNRESTRICTED_TYPE,
                super::super::projection::Construct::from,
            )
        };
        let thrown: Take = &|p| {
            p.take(
                super::THROWN_TYPE,
                super::super::projection::Construct::Type,
            )
        };
        let base: Take = &|p| p.take(super::TYPE_BASE, super::super::projection::Construct::Base);
        let class: Take = &|p| {
            p.take(
                super::CLASS_TYPE,
                super::super::projection::Construct::ClassType,
            )
        };
        let cases: [Case; 24] = [
            ("int", ty, Ok(("(PrimitiveType)", "int"))),
            (
                "@A int",
                ty,
                Ok(("(PrimitiveType (Annotation (QualifiedName)))", "@A int")),
            ),
            ("a.b", ty, Ok(("(ClassType)", "a.b"))),
            (
                "a. @A b",
                ty,
                Ok(("(ClassType (Annotation (QualifiedName)))", "a. @A b")),
            ),
            (
                "a<b>.c<d>",
                ty,
                Ok((
                    "(ClassType (TypeArguments (ClassType)) (TypeArguments (ClassType)))",
                    "a<b>.c<d>",
                )),
            ),
            (
                "a.this",
                ty,
                Err((2, crate::parser::statements::RECEIVER_THIS)),
            ),
            (
                "int[] @A []",
                ty,
                Ok((
                    "(ArrayType (PrimitiveType) (Dimension) (Dimension (Annotation (QualifiedName))))",
                    "int[] @A []",
                )),
            ),
            ("1", ty, Err((0, "illegal start of type"))),
            ("_", ty, Err((0, "underscore not allowed here"))),
            ("enum", ty, Err((0, crate::parser::ENUM_KEYWORD))),
            ("assert", ty, Err((0, crate::parser::ASSERT_KEYWORD))),
            ("int @A x", ty, Err((4, "illegal start of type"))),
            ("int @A x", unchecked, Ok(("(PrimitiveType)", "int"))),
            ("a<>", created, Ok(("(ClassType (TypeArguments))", "a<>"))),
            (
                "@A e",
                thrown,
                Ok(("(ClassType (Annotation (QualifiedName)))", "@A e")),
            ),
            (
                "@A int[]",
                base,
                Ok(("(PrimitiveType (Annotation (QualifiedName)))", "@A int")),
            ),
            (
                "a<b>.c",
                class,
                Ok(("(ClassType (TypeArguments (ClassType)))", "a<b>.c")),
            ),
            ("void", type_or_void, Ok(("(VoidType)", "void"))),
            (
                "@A void",
                type_or_void,
                Ok(("(VoidType (Annotation (QualifiedName)))", "@A void")),
            ),
            ("int", type_or_void, Ok(("(PrimitiveType)", "int"))),
            ("var", unrestricted, Err((0, "'var' is not allowed here"))),
            (
                "yield[]",
                unrestricted,
                Err((5, "'yield' is not allowed here")),
            ),
            (
                "var @A []",
                unrestricted,
                Ok((
                    "(ArrayType (ClassType) (Dimension (Annotation (QualifiedName))))",
                    "var @A []",
                )),
            ),
            ("a.var", unrestricted, Ok(("(ClassType)", "a.var"))),
        ];
        for (source, take, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);

            let result = take(&mut parser).map(|element| {
                let text: String = element
                    .tokens()
                    .iter()
                    .map(|token| &source[token.start..token.end])
                    .collect();
                let tree = match element {
                    Element::Node(node) => node.to_string(),
                    Element::Token(_) => String::new(),
                };
                (tree, text)
            });

            assert_eq!(
                result.map_err(|error| (error.offset, error.message)),
                expected
                    .map(|(tree, text)| (tree.to_owned(), text.to_owned()))
                    .map_err(|(offset, message)| (offset, message.to_owned())),
                "{source}"
            );
        }
    }

    #[test]
    fn when_restriction_with_each_named_type_then_returns_javac_s_restriction() {
        let cases = [
            ("var", "var unarrayed"),
            ("var[]", "var arrayed"),
            ("var @A []", "unrestricted"),
            ("record", "restricted"),
            ("permits[]", "restricted"),
            ("a.var", "unrestricted"),
            ("var<a>", "unrestricted"),
            ("@A var", "unrestricted"),
            ("int", "unrestricted"),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let mut parser = Parser::from(&scanned);
            let ty = parser.read(super::UNCHECKED_TYPE).expect("the type reads");

            let restriction = match ty.restriction() {
                super::Restriction::Unrestricted => "unrestricted",
                super::Restriction::Var(super::Arrayed::No, _) => "var unarrayed",
                super::Restriction::Var(super::Arrayed::Yes, _) => "var arrayed",
                super::Restriction::Restricted(_) => "restricted",
            };

            assert_eq!(restriction, expected, "{source}");
        }
    }
}
