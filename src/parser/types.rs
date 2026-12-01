use super::{ParseError, Parsed, Parser};
use crate::lexer::token::{Keyword, Punct, Token, TokenClass, TokenKind};
use crate::parser::syntax::{Element, Node, NodeKind};

impl Parser<'_> {
    pub(super) fn ty(&mut self) -> Parsed {
        let ty = self.unchecked_type(Self::type_arguments)?;
        self.annotations_end(ty)
    }

    fn annotations_end(&mut self, ty: Element) -> Parsed {
        let end = self.probe(|p| {
            p.type_annotations()?;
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
            p.type_annotations()?;
            Ok(p.kind(0))
        })?;
        match start {
            TokenKind::Keyword(Keyword::Void) => Ok(TypeStart::Void),
            _ => Ok(TypeStart::Other),
        }
    }

    pub(super) fn void_type(&mut self) -> Parsed {
        let mut children = self.type_annotations()?;
        self.bump(&mut children);
        Ok(Element::Node(Node {
            kind: NodeKind::VoidType,
            children,
        }))
    }

    pub(super) fn unchecked_type(&mut self, arguments: fn(&mut Self) -> Parsed) -> Parsed {
        let base = self.type_base(arguments)?;
        self.array_type(base)
    }

    pub(super) fn type_base(&mut self, arguments: fn(&mut Self) -> Parsed) -> Parsed {
        let annotations = self.type_annotations()?;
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
                self.class_type_name(annotations, arguments)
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
        match (&self.source[name.start..name.end], shape) {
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

    pub(super) fn type_annotations(&mut self) -> Result<Vec<Element>, ParseError> {
        let mut annotations = Vec::new();
        while self.kind(0) == TokenKind::Punct(Punct::At) {
            annotations.push(self.annotation()?);
        }
        Ok(annotations)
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

    pub(super) fn dimensions(&mut self, out: &mut Vec<Element>) -> Result<Dimensions, ParseError> {
        let bracket = self.probe(|p| {
            let mut ignored = Vec::new();
            while p.kind(0) == TokenKind::Punct(Punct::At) {
                p.annotation()?;
            }
            p.bump(&mut ignored);
            Ok((ignored.last().cloned(), p.kind(0)))
        });
        match bracket {
            Ok((Some(Element::Token(open)), TokenKind::Punct(Punct::RBracket)))
                if open.kind == TokenKind::Punct(Punct::LBracket) =>
            {
                let mut dimension = Vec::new();
                while self.kind(0) == TokenKind::Punct(Punct::At) {
                    dimension.push(self.annotation()?);
                }
                let shape = match dimension.is_empty() {
                    true => Dimensions::Plain,
                    false => Dimensions::Annotated,
                };
                self.bump(&mut dimension);
                self.bump(&mut dimension);
                out.push(Element::Node(Node {
                    kind: NodeKind::Dimension,
                    children: dimension,
                }));
                Ok(shape.max(self.dimensions(out)?))
            }
            _ => Ok(Dimensions::Absent),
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

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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
