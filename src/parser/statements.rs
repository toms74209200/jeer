use super::blocks::{ForInitGrammar, ForStart, ForUpdateGrammar, ResourceGrammar};
use super::declarations::{Modified, PatternModifiers};
use super::grammar::Cut;
use super::projection::{Construct, Tree, project};
use super::types::{Restriction, TYPE_OR_VOID, UNRESTRICTED_TYPE_OR_VOID};
use super::{Expected, ParseError, Parsed, Parser};
use crate::lexer::token::{Keyword, Punct, TokenKind};
use crate::parser::syntax::{Element, Node, NodeKind};

enum DefaultLabel {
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
    fn parenthesized(&mut self, out: &mut Vec<Element>) -> Result<(), ParseError> {
        let mut children = Vec::new();
        self.expect(Expected::LParen, &mut children)?;
        children.push(self.expression()?);
        self.expect(Expected::RParen, &mut children)?;
        out.push(Element::Node(Node {
            kind: NodeKind::Parenthesized,
            children,
        }));
        Ok(())
    }

    pub(super) fn statement(&mut self) -> Parsed {
        let mut children = Vec::new();
        let kind = match (self.kind(0), self.text(0), self.kind(1)) {
            (TokenKind::Punct(Punct::LBrace), _, _) => return self.block(),
            (TokenKind::Punct(Punct::Semicolon), _, _) => {
                self.bump(&mut children);
                NodeKind::EmptyStmt
            }
            (TokenKind::Keyword(Keyword::If), _, _) => {
                self.bump(&mut children);
                self.parenthesized(&mut children)?;
                children.extend(self.embedded()?);
                if self.kind(0) == TokenKind::Keyword(Keyword::Else) {
                    self.bump(&mut children);
                    children.extend(self.embedded()?);
                }
                NodeKind::IfStmt
            }
            (TokenKind::Keyword(Keyword::While), _, _) => {
                self.bump(&mut children);
                self.parenthesized(&mut children)?;
                children.extend(self.embedded()?);
                NodeKind::WhileStmt
            }
            (TokenKind::Keyword(Keyword::Do), _, _) => {
                self.bump(&mut children);
                children.extend(self.embedded()?);
                self.expect(Expected::While, &mut children)?;
                self.parenthesized(&mut children)?;
                self.expect(Expected::Semicolon, &mut children)?;
                NodeKind::DoStmt
            }
            (TokenKind::Keyword(Keyword::For), _, _) => return self.for_statement(),
            (TokenKind::Keyword(Keyword::Try), _, _) => return self.try_statement(),
            (TokenKind::Keyword(Keyword::Switch), _, _) => {
                self.bump(&mut children);
                self.parenthesized(&mut children)?;
                children.push(self.switch_block(Self::rule_body)?);
                NodeKind::SwitchStmt
            }
            (TokenKind::Keyword(Keyword::Return), _, _) => {
                self.bump(&mut children);
                if self.kind(0) != TokenKind::Punct(Punct::Semicolon) {
                    children.push(self.expression()?);
                }
                self.expect(Expected::Semicolon, &mut children)?;
                NodeKind::ReturnStmt
            }
            (TokenKind::Keyword(Keyword::Break | Keyword::Continue), _, _) => {
                let kind = match self.kind(0) {
                    TokenKind::Keyword(Keyword::Break) => NodeKind::BreakStmt,
                    _ => NodeKind::ContinueStmt,
                };
                self.bump(&mut children);
                if self.kind(0) == TokenKind::Identifier {
                    self.bump(&mut children);
                }
                self.expect(Expected::Semicolon, &mut children)?;
                kind
            }
            (TokenKind::Keyword(Keyword::Throw), _, _) => {
                self.bump(&mut children);
                children.push(self.expression()?);
                self.expect(Expected::Semicolon, &mut children)?;
                NodeKind::ThrowStmt
            }
            (TokenKind::Keyword(Keyword::Synchronized), _, _) => {
                self.bump(&mut children);
                self.parenthesized(&mut children)?;
                children.push(self.block()?);
                NodeKind::SynchronizedStmt
            }
            (TokenKind::Keyword(Keyword::Assert), _, _) => {
                self.bump(&mut children);
                children.push(self.expression()?);
                if self.kind(0) == TokenKind::Punct(Punct::Colon) {
                    self.bump(&mut children);
                    children.push(self.expression()?);
                }
                self.expect(Expected::Semicolon, &mut children)?;
                NodeKind::AssertStmt
            }
            (TokenKind::Keyword(Keyword::Case | Keyword::Default), _, _) => {
                return self.fail("orphaned case");
            }
            (TokenKind::Keyword(Keyword::Else), _, _) => return self.fail("'else' without 'if'"),
            (TokenKind::Identifier, "yield", next)
                if !matches!(
                    next,
                    TokenKind::Punct(
                        Punct::Assign
                            | Punct::PlusEq
                            | Punct::MinusEq
                            | Punct::StarEq
                            | Punct::SlashEq
                            | Punct::PercentEq
                            | Punct::AmpEq
                            | Punct::PipeEq
                            | Punct::CaretEq
                            | Punct::LtLtEq
                            | Punct::GtGtEq
                            | Punct::GtGtGtEq
                            | Punct::Dot
                            | Punct::LBracket
                            | Punct::PlusPlus
                            | Punct::MinusMinus
                            | Punct::ColonColon
                            | Punct::Semicolon
                            | Punct::Arrow
                    )
                ) =>
            {
                self.bump(&mut children);
                children.push(self.expression()?);
                self.expect(Expected::Semicolon, &mut children)?;
                NodeKind::YieldStmt
            }
            _ => return self.local_statement(),
        };
        Ok(Element::Node(Node { kind, children }))
    }

    fn for_statement(&mut self) -> Parsed {
        let mut children = Vec::new();
        self.bump(&mut children);
        self.expect(Expected::LParen, &mut children)?;
        match self.read(Cut(ForInitGrammar))? {
            ForStart::Each(variable) => {
                children.push(Element::Node(self.weave(Tree::from(*variable))));
                self.bump(&mut children);
                children.push(self.expression()?);
                self.expect(Expected::RParen, &mut children)?;
                children.extend(self.embedded()?);
                return Ok(Element::Node(Node {
                    kind: NodeKind::ForEachStmt,
                    children,
                }));
            }
            ForStart::Init(init) => children.push(Element::Node(self.weave(Tree::from(init)))),
        }
        self.expect(Expected::Semicolon, &mut children)?;
        if self.kind(0) != TokenKind::Punct(Punct::Semicolon) {
            children.push(self.expression()?);
        }
        self.expect(Expected::Semicolon, &mut children)?;
        let update = self.read(Cut(ForUpdateGrammar))?;
        children.push(Element::Node(self.weave(Tree::from(update))));
        self.expect(Expected::RParen, &mut children)?;
        children.extend(self.embedded()?);
        Ok(Element::Node(Node {
            kind: NodeKind::ForStmt,
            children,
        }))
    }

    fn try_statement(&mut self) -> Parsed {
        let mut children = Vec::new();
        self.bump(&mut children);
        if self.kind(0) == TokenKind::Punct(Punct::LParen) {
            let mut resources = Vec::new();
            self.bump(&mut resources);
            while self.kind(0) != TokenKind::Punct(Punct::RParen) {
                let resource = self.read(Cut(ResourceGrammar))?;
                resources.push(Element::Node(self.weave(Tree::from(resource))));
                match self.kind(0) {
                    TokenKind::Punct(Punct::Semicolon) => self.bump(&mut resources),
                    _ => break,
                }
            }
            self.expect(Expected::RParen, &mut resources)?;
            children.push(Element::Node(Node {
                kind: NodeKind::ResourceSpecification,
                children: resources,
            }));
        }
        children.push(self.block()?);
        while self.kind(0) == TokenKind::Keyword(Keyword::Catch) {
            let mut catch = Vec::new();
            self.bump(&mut catch);
            self.expect(Expected::LParen, &mut catch)?;
            self.modifiers(&mut catch)?;
            let mut types = vec![self.take(UNRESTRICTED_TYPE_OR_VOID, Construct::from)?];
            while self.kind(0) == TokenKind::Punct(Punct::Pipe) {
                self.bump(&mut types);
                types.push(self.take(UNRESTRICTED_TYPE_OR_VOID, Construct::from)?);
            }
            catch.push(Element::Node(Node {
                kind: NodeKind::CatchType,
                children: types,
            }));
            self.expect_identifier(&mut catch, Self::missing)?;
            self.expect(Expected::RParen, &mut catch)?;
            catch.push(self.block()?);
            children.push(Element::Node(Node {
                kind: NodeKind::CatchClause,
                children: catch,
            }));
        }
        if self.kind(0) == TokenKind::Keyword(Keyword::Finally) {
            let mut finally = Vec::new();
            self.bump(&mut finally);
            finally.push(self.block()?);
            children.push(Element::Node(Node {
                kind: NodeKind::FinallyClause,
                children: finally,
            }));
        }
        Ok(Element::Node(Node {
            kind: NodeKind::TryStmt,
            children,
        }))
    }

    pub(super) fn expression_rule(&mut self) -> Parsed {
        let mut children = vec![self.expression()?];
        self.expect(Expected::Semicolon, &mut children)?;
        Ok(Element::Node(Node {
            kind: NodeKind::ExpressionStmt,
            children,
        }))
    }

    pub(super) fn switch_block(&mut self, rule: fn(&mut Self) -> Parsed) -> Parsed {
        let mut children = Vec::new();
        self.expect(Expected::LBrace, &mut children)?;
        while !matches!(
            self.kind(0),
            TokenKind::Punct(Punct::RBrace) | TokenKind::Eof
        ) {
            let mut entry = vec![self.switch_label()?];
            match self.kind(0) {
                TokenKind::Punct(Punct::Arrow) => {
                    self.bump(&mut entry);
                    match self.kind(0) {
                        TokenKind::Punct(Punct::LBrace) => entry.push(self.block()?),
                        TokenKind::Keyword(Keyword::Throw) => entry.push(self.statement()?),
                        _ => entry.push(rule(self)?),
                    }
                    children.push(Element::Node(Node {
                        kind: NodeKind::SwitchRule,
                        children: entry,
                    }));
                }
                TokenKind::Punct(Punct::Colon) => {
                    self.bump(&mut entry);
                    loop {
                        match self.kind(0) {
                            TokenKind::Keyword(Keyword::Case)
                            | TokenKind::Punct(Punct::RBrace)
                            | TokenKind::Eof => {
                                break;
                            }
                            TokenKind::Keyword(Keyword::Default)
                                if matches!(
                                    self.kind(1),
                                    TokenKind::Punct(Punct::Colon | Punct::Arrow)
                                ) =>
                            {
                                break;
                            }
                            _ => entry.extend(self.block_statement()?),
                        }
                    }
                    children.push(Element::Node(Node {
                        kind: NodeKind::SwitchGroup,
                        children: entry,
                    }));
                }
                _ => return self.missing(": or -> expected"),
            }
        }
        self.expect(Expected::RBrace, &mut children)?;
        Ok(Element::Node(Node {
            kind: NodeKind::SwitchBlock,
            children,
        }))
    }

    fn switch_label(&mut self) -> Parsed {
        let mut children = Vec::new();
        match self.kind(0) {
            TokenKind::Keyword(Keyword::Default) => self.bump(&mut children),
            TokenKind::Keyword(Keyword::Case) => {
                self.bump(&mut children);
                let last = self.case_labels(&mut children, DefaultLabel::NotAllowed)?;
                if self.text(0) == "when" && self.kind(0) == TokenKind::Identifier {
                    let at = self.token(0).map_or(self.scan.source.len(), |t| t.start);
                    let mut guard = Vec::new();
                    self.bump(&mut guard);
                    guard.push(self.guard()?);
                    if let CaseLabel::Expression = last {
                        return self
                            .syntax_error(at, "guards are only allowed for case with a pattern");
                    }
                    children.push(Element::Node(Node {
                        kind: NodeKind::Guard,
                        children: guard,
                    }));
                }
            }
            _ => return self.fail("case, default, or '}' expected"),
        }
        Ok(Element::Node(Node {
            kind: NodeKind::SwitchLabel,
            children,
        }))
    }

    fn case_labels(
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
