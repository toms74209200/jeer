use super::grammar::{
    AT, Is, LEFT_BRACKET, Legacy, Lexeme, Many, Map, Peek, RIGHT_BRACKET, Seq, Woven,
};
use super::projection::{Construct, Piece, project};
use super::{ParseError, Parsed, Parser};
use crate::lexer::token::{Keyword, Punct, Token, TokenClass, TokenKind};
use crate::parser::syntax::{Element, Node, NodeKind};

impl Parser<'_> {
    pub(super) fn annotations(&mut self) -> Result<Vec<Element>, ParseError> {
        let annotations = self.read(ANNOTATIONS)?;
        Ok(annotations
            .into_iter()
            .flat_map(|annotation| self.thread(Piece::Woven(annotation)))
            .collect())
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

    pub(super) fn ty(&mut self) -> Parsed {
        let ty = self.unchecked_type()?;
        self.annotations_end(ty)
    }

    fn annotations_end(&mut self, ty: Element) -> Parsed {
        let end = self.probe(|p| {
            p.annotations()?;
            Ok(p.kind(0))
        })?;
        match (self.kind(0), end) {
            (TokenKind::Punct(Punct::At), TokenKind::Punct(Punct::LBracket | Punct::At)) => Ok(ty),
            (TokenKind::Punct(Punct::At), _) => self.fail("illegal start of type"),
            _ => Ok(ty),
        }
    }

    pub(super) fn type_or_void(&mut self, other: fn(&mut Self) -> Parsed) -> Parsed {
        match self.type_start()? {
            TypeStart::Void => self.void_type(),
            TypeStart::Other => other(self),
        }
    }

    pub(super) fn type_start(&mut self) -> Result<TypeStart, ParseError> {
        let start = self.probe(|p| {
            p.annotations()?;
            Ok(p.kind(0))
        })?;
        match start {
            TokenKind::Keyword(Keyword::Void) => Ok(TypeStart::Void),
            _ => Ok(TypeStart::Other),
        }
    }

    pub(super) fn void_type(&mut self) -> Parsed {
        let mut children = self.annotations()?;
        self.bump(&mut children);
        Ok(Element::Node(Node {
            kind: NodeKind::VoidType,
            children,
        }))
    }

    pub(super) fn unchecked_type(&mut self) -> Parsed {
        let base = self.type_base()?;
        self.array_type(base)
    }

    pub(super) fn type_base(&mut self) -> Parsed {
        let annotations = self.annotations()?;
        match self.kind(0) {
            TokenKind::Keyword(
                Keyword::Boolean
                | Keyword::Byte
                | Keyword::Short
                | Keyword::Int
                | Keyword::Long
                | Keyword::Char
                | Keyword::Float
                | Keyword::Double,
            ) => Ok(self.primitive(annotations)),
            TokenKind::Identifier
            | TokenKind::Keyword(Keyword::Underscore | Keyword::Assert | Keyword::Enum) => {
                self.class_type_name(annotations, Self::type_arguments)
            }
            _ => self.fail("illegal start of type"),
        }
    }

    pub(super) fn restriction(&self, ty: &Element) -> Restriction {
        let Some((name, dimensions)) = Self::single_name(ty) else {
            return Restriction::Unrestricted;
        };
        let shape = dimensions
            .iter()
            .map(|(_, shape)| *shape)
            .max()
            .unwrap_or(Dimensions::Absent);
        let offset = dimensions
            .first()
            .and_then(|(dimension, _)| {
                dimension
                    .tokens()
                    .into_iter()
                    .find(|token| token.kind == TokenKind::Punct(Punct::LBracket))
            })
            .map_or(name.start, |token| token.start);
        let error = |restricted: &str| ParseError {
            offset,
            message: format!("'{restricted}' is not allowed here"),
        };
        match (&self.scan.source[name.start..name.end], shape) {
            (_, Dimensions::Annotated) => Restriction::Unrestricted,
            ("var", Dimensions::Absent) => Restriction::Var(Arrayed::No, error("var")),
            ("var", Dimensions::Plain) => Restriction::Var(Arrayed::Yes, error("var")),
            (restricted, _) if RESTRICTED_TYPE_NAMES.contains(&restricted) => {
                Restriction::Restricted(error(restricted))
            }
            _ => Restriction::Unrestricted,
        }
    }

    pub(super) fn unannotated_type(&mut self, read: fn(&mut Self) -> Parsed) -> Parsed {
        let ty = read(self)?;
        match self.restriction(&ty) {
            Restriction::Unrestricted => Ok(ty),
            Restriction::Var(_, error) | Restriction::Restricted(error) => Err(error),
        }
    }

    pub(super) fn dimensions_of(ty: &Element) -> Vec<(&Node, Shape)> {
        match ty {
            Element::Node(Node {
                kind: NodeKind::ArrayType,
                children,
            }) => children
                .iter()
                .filter_map(|child| match child {
                    Element::Node(
                        dimension @ Node {
                            kind: NodeKind::Dimension,
                            ..
                        },
                    ) => Some((
                        dimension,
                        match dimension.children.iter().find_map(|element| match element {
                            Element::Node(
                                annotation @ Node {
                                    kind: NodeKind::Annotation,
                                    ..
                                },
                            ) => annotation.tokens().into_iter().find(|token| {
                                matches!(token.kind.class(), TokenClass::Significant)
                            }),
                            Element::Node(_) | Element::Token(_) => None,
                        }) {
                            Some(at) => Shape::Annotated(at),
                            None => Shape::Plain,
                        },
                    )),
                    Element::Node(_) | Element::Token(_) => None,
                })
                .collect(),
            Element::Node(_) | Element::Token(_) => Vec::new(),
        }
    }

    pub(super) fn single_name(ty: &Element) -> Option<(Token, Vec<(&Node, Dimensions)>)> {
        let element = match ty {
            Element::Node(Node {
                kind: NodeKind::ArrayType,
                children,
            }) => children.first(),
            other => Some(other),
        };
        let dimension = Self::dimensions_of(ty)
            .into_iter()
            .map(|(node, shape)| {
                (
                    node,
                    match shape {
                        Shape::Plain => Dimensions::Plain,
                        Shape::Annotated(_) => Dimensions::Annotated,
                    },
                )
            })
            .collect();
        let Some(Element::Node(
            class @ Node {
                kind: NodeKind::ClassType,
                ..
            },
        )) = element
        else {
            return None;
        };
        let tokens = class.tokens();
        let significant: Vec<_> = tokens
            .iter()
            .filter(|t| matches!(t.kind.class(), TokenClass::Significant))
            .collect();
        match significant.as_slice() {
            [name] => Some((**name, dimension)),
            _ => None,
        }
    }

    pub(super) fn primitive_type(&mut self, annotations: Vec<Element>) -> Parsed {
        let base = self.primitive(annotations);
        self.array_type(base)
    }

    fn primitive(&mut self, annotations: Vec<Element>) -> Element {
        let mut children = annotations;
        self.bump(&mut children);
        Element::Node(Node {
            kind: NodeKind::PrimitiveType,
            children,
        })
    }

    fn type_name(&mut self) -> Result<Vec<Element>, ParseError> {
        let mut name = Vec::new();
        self.name(&mut name)?;
        Ok(name)
    }

    pub(super) fn class_type(
        &mut self,
        annotations: Vec<Element>,
        arguments: fn(&mut Self) -> Parsed,
    ) -> Parsed {
        let base = self.class_type_name(annotations, arguments)?;
        self.array_type(base)
    }

    pub(super) fn class_type_name(
        &mut self,
        annotations: Vec<Element>,
        arguments: fn(&mut Self) -> Parsed,
    ) -> Parsed {
        let mut children = annotations;
        children.extend(self.type_name()?);
        loop {
            if self.kind(0) == TokenKind::Punct(Punct::Lt) {
                children.push(arguments(self)?);
            }
            let annotated = self.probe(|p| {
                let mut ignored = Vec::new();
                p.bump(&mut ignored);
                while p.kind(0) == TokenKind::Punct(Punct::At) {
                    p.annotation()?;
                }
                Ok(p.kind(0))
            });
            match (self.kind(0), annotated) {
                (
                    TokenKind::Punct(Punct::Dot),
                    Ok(
                        TokenKind::Identifier
                        | TokenKind::Keyword(
                            Keyword::Underscore | Keyword::Assert | Keyword::Enum | Keyword::This,
                        ),
                    ),
                ) => {
                    self.bump(&mut children);
                    while self.kind(0) == TokenKind::Punct(Punct::At) {
                        children.push(self.annotation()?);
                    }
                    children.extend(self.type_name()?);
                }
                _ => break,
            }
        }
        Ok(Element::Node(Node {
            kind: NodeKind::ClassType,
            children,
        }))
    }

    pub(super) fn array_type(&mut self, base: Element) -> Parsed {
        let mut dimensions = Vec::new();
        match self.dimensions(&mut dimensions)? {
            Dimensions::Absent => Ok(base),
            Dimensions::Plain | Dimensions::Annotated => {
                let mut children = vec![base];
                children.extend(dimensions);
                Ok(Element::Node(Node {
                    kind: NodeKind::ArrayType,
                    children,
                }))
            }
        }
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
                            argument.push(self.type_or_void(Self::ty)?);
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
                _ => children.push(self.type_or_void(Self::ty)?),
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

pub(super) enum Shape {
    Plain,
    Annotated(Token),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Dimensions {
    Absent,
    Plain,
    Annotated,
}

pub(super) enum Restriction {
    Unrestricted,
    Var(Arrayed, ParseError),
    Restricted(ParseError),
}

pub(super) enum Arrayed {
    No,
    Yes,
}

pub(super) const RESTRICTED_TYPE_NAMES: [&str; 5] = ["var", "yield", "record", "sealed", "permits"];

pub(super) enum TypeStart {
    Void,
    Other,
}

pub(super) struct Dimension {
    pub(super) annotations: Vec<Woven>,
    pub(super) open: Lexeme,
    pub(super) close: Lexeme,
}

fn shape(dimensions: &[Dimension]) -> Dimensions {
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

const DIMENSIONS: DimensionsGrammar =
    Many(Map(Seq(Peek(DIMENSION), DIMENSION), |((), dimension)| {
        dimension
    }));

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
}
