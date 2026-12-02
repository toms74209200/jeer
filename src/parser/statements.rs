use super::declarations::{Modified, PatternModifiers};
use super::projection::{Construct, project};
use super::types::{Restriction, TYPE_OR_VOID};
use super::{Expected, ParseError, Parsed, Parser};
use crate::lexer::token::{Keyword, Punct, TokenKind};
use crate::parser::syntax::{Element, Node, NodeKind};

pub(super) enum DefaultLabel {
    Allowed,
    NotAllowed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum CaseLabel {
    Pattern,
    Expression,
}

#[derive(Clone, Copy)]
pub(super) enum PatternPosition {
    Top,
    Component,
}

pub(super) const RECEIVER_THIS: &str =
    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)";

impl Parser<'_> {
    pub(super) fn case_labels(
        &mut self,
        children: &mut Vec<Element>,
        default: DefaultLabel,
    ) -> Result<CaseLabel, ParseError> {
        let next = match (self.kind(0), self.kind(1)) {
            (TokenKind::Null, TokenKind::Punct(Punct::Comma)) => DefaultLabel::Allowed,
            _ => DefaultLabel::NotAllowed,
        };
        let label = match (self.kind(0), default) {
            (TokenKind::Keyword(Keyword::Default), DefaultLabel::Allowed) => {
                self.bump(children);
                CaseLabel::Expression
            }
            (TokenKind::Keyword(Keyword::Default), DefaultLabel::NotAllowed) => {
                return self.fail("default label not allowed here");
            }
            _ => {
                let (label, element) = self.case_element()?;
                children.push(element);
                label
            }
        };
        match self.kind(0) {
            TokenKind::Punct(Punct::Comma) => {
                self.bump(children);
                self.case_labels(children, next)
            }
            _ => Ok(label),
        }
    }

    fn case_element(&mut self) -> Result<(CaseLabel, Element), ParseError> {
        let modified = self.probe(|p| {
            let mut ignored = Vec::new();
            p.modifiers(&mut ignored)
        });
        let label = match modified {
            Err(_) | Ok(Modified::Yes(_)) => CaseLabel::Pattern,
            Ok(Modified::No) => self.analyze_pattern(0, 0, 0, CaseLabel::Expression),
        };
        match label {
            CaseLabel::Pattern => Ok((label, self.pattern(PatternPosition::Top)?)),
            CaseLabel::Expression => Ok((label, self.case_constant()?)),
        }
    }

    pub(super) fn analyze_pattern(
        &self,
        at: usize,
        types: i32,
        parens: i32,
        pending: CaseLabel,
    ) -> CaseLabel {
        let lax = |n: usize| {
            matches!(
                self.kind(n),
                TokenKind::Identifier
                    | TokenKind::Keyword(Keyword::Underscore | Keyword::Assert | Keyword::Enum)
            )
        };
        match self.kind(at) {
            TokenKind::Keyword(
                Keyword::Byte
                | Keyword::Short
                | Keyword::Int
                | Keyword::Long
                | Keyword::Float
                | Keyword::Double
                | Keyword::Boolean
                | Keyword::Char
                | Keyword::Void
                | Keyword::Assert
                | Keyword::Enum,
            )
            | TokenKind::Identifier => match (types, parens, lax(at + 1), self.kind(at + 1)) {
                (0, 0, true, _) => CaseLabel::Pattern,
                (0, _, true, _) => self.analyze_pattern(at + 1, types, parens, CaseLabel::Pattern),
                (0, 0, false, TokenKind::Punct(Punct::Arrow | Punct::Comma)) => {
                    CaseLabel::Expression
                }
                _ => self.analyze_pattern(at + 1, types, parens, pending),
            },
            TokenKind::Keyword(Keyword::Underscore) => {
                match (types, parens, self.kind(at + 1), lax(at + 1)) {
                    (0, _, TokenKind::Punct(Punct::RParen | Punct::Comma), _) | (0, 0, _, true) => {
                        CaseLabel::Pattern
                    }
                    (0, _, _, true) => {
                        self.analyze_pattern(at + 1, types, parens, CaseLabel::Pattern)
                    }
                    _ => self.analyze_pattern(at + 1, types, parens, pending),
                }
            }
            TokenKind::Punct(Punct::Dot | Punct::Question | Punct::Comma)
            | TokenKind::Keyword(Keyword::Extends | Keyword::Super) => {
                self.analyze_pattern(at + 1, types, parens, pending)
            }
            TokenKind::Punct(Punct::Lt) => self.analyze_pattern(at + 1, types + 1, parens, pending),
            TokenKind::Punct(closing @ (Punct::Gt | Punct::GtGt | Punct::GtGtGt)) => {
                let closed = match closing {
                    Punct::GtGtGt => 3,
                    Punct::GtGt => 2,
                    _ => 1,
                };
                match (types - closed, self.kind(at + 1)) {
                    (0, TokenKind::Punct(Punct::Dot)) => {
                        self.analyze_pattern(at + 1, 0, parens, pending)
                    }
                    (0, next) => match (lax(at + 1), next) {
                        (true, _) | (false, TokenKind::Punct(Punct::LParen)) => CaseLabel::Pattern,
                        (false, _) => CaseLabel::Expression,
                    },
                    (depth, _) if depth < 0 => CaseLabel::Expression,
                    (depth, _) => self.analyze_pattern(at + 1, depth, parens, pending),
                }
            }
            TokenKind::Punct(Punct::At) => {
                self.analyze_pattern(self.annotation_end(at + 1) + 1, types, parens, pending)
            }
            TokenKind::Punct(Punct::LBracket) => match (self.kind(at + 1), lax(at + 2)) {
                (TokenKind::Punct(Punct::RBracket), true) => CaseLabel::Pattern,
                (TokenKind::Punct(Punct::RBracket), false) => {
                    self.analyze_pattern(at + 2, types, parens, pending)
                }
                _ => pending,
            },
            TokenKind::Punct(Punct::LParen) => match (self.kind(at + 1), self.kind(at + 2), parens)
            {
                (TokenKind::Punct(Punct::RParen), TokenKind::Punct(Punct::Arrow), ..=-1 | 1..) => {
                    CaseLabel::Expression
                }
                (TokenKind::Punct(Punct::RParen), _, _) => CaseLabel::Pattern,
                _ => self.analyze_pattern(at + 1, types, parens + 1, pending),
            },
            TokenKind::Punct(Punct::RParen) => {
                match (parens - 1, types, self.kind(at + 1), self.text(at + 1)) {
                    (0, 0, TokenKind::Identifier, "when") => CaseLabel::Pattern,
                    (depth, _, _, _) => self.analyze_pattern(at + 1, types, depth, pending),
                }
            }
            TokenKind::Punct(Punct::Arrow) => match parens {
                1.. => CaseLabel::Expression,
                _ => pending,
            },
            TokenKind::Keyword(Keyword::Final) => match parens {
                1.. => CaseLabel::Pattern,
                _ => pending,
            },
            _ => pending,
        }
    }

    pub(super) fn pattern(&mut self, position: PatternPosition) -> Parsed {
        if let (
            TokenKind::Keyword(Keyword::Underscore),
            TokenKind::Punct(Punct::Comma | Punct::RParen),
        ) = (self.kind(0), self.kind(1))
        {
            let mut children = Vec::new();
            self.bump(&mut children);
            return Ok(Element::Node(Node {
                kind: NodeKind::MatchAllPattern,
                children,
            }));
        }
        let start = self.token(0).map_or(self.scan.source.len(), |t| t.start);
        let mut children = Vec::new();
        let (modifiers, modifiers_node) = self.pattern_modifiers()?;
        children.push(modifiers_node);
        let ty = self.read(TYPE_OR_VOID)?;
        match (ty.restriction(), position) {
            (Restriction::Unrestricted, _) | (Restriction::Var(..), PatternPosition::Component) => {
            }
            (Restriction::Var(_, failure), PatternPosition::Top)
            | (Restriction::Restricted(failure), _) => {
                return Err(self.scan.error(failure));
            }
        }
        children.push(Element::Node(
            self.weave(project(Construct::TypeOrVoid(ty))),
        ));
        match self.kind(0) {
            TokenKind::Punct(Punct::LParen) => {
                self.bump(&mut children);
                while self.kind(0) != TokenKind::Punct(Punct::RParen) {
                    children.push(self.pattern(PatternPosition::Component)?);
                    match self.kind(0) {
                        TokenKind::Punct(Punct::Comma) => self.bump(&mut children),
                        _ => break,
                    }
                }
                self.expect(Expected::RParen, &mut children)?;
                match modifiers {
                    PatternModifiers::Annotated(offset, _) => Err(ParseError {
                        offset,
                        message: "annotations not allowed on record patterns".to_owned(),
                    }),
                    PatternModifiers::Final => Err(ParseError {
                        offset: start,
                        message: "modifier final not allowed here".to_owned(),
                    }),
                    PatternModifiers::None => Ok(Element::Node(Node {
                        kind: NodeKind::RecordPattern,
                        children,
                    })),
                }
            }
            _ => {
                self.expect_identifier(&mut children, Self::missing)?;
                Ok(Element::Node(Node {
                    kind: NodeKind::TypePattern,
                    children,
                }))
            }
        }
    }
}
