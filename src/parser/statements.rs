use super::declarations::{Flag, Modified, PatternModifiers};
use super::{ParseError, Parsed, Parser};
use crate::lexer::token::{Keyword, Punct, TokenClass, TokenKind};
use crate::parser::syntax::{Element, Node, NodeKind};

enum TypeEnd {
    Bare,
    Array(usize),
    Other,
}

const NOT_A_STATEMENT: &str = "not a statement";

pub(super) const RECEIVER_THIS: &str =
    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)";

const RESOURCE_NEEDS_VARIABLE: &str = "the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable";

enum Statement {
    LocalVariable,
    LocalClass,
    SealedClass,
    Other,
}

impl Parser<'_> {
    pub(super) fn block(&mut self) -> Parsed {
        let mut children = Vec::new();
        self.expect(TokenKind::Punct(Punct::LBrace), &mut children)?;
        loop {
            match self.kind(0) {
                TokenKind::Punct(Punct::RBrace) => break,
                TokenKind::Eof => return self.missing("'}' expected"),
                _ => children.push(self.block_statement()?),
            }
        }
        self.bump(&mut children);
        Ok(Element::Node(Node {
            kind: NodeKind::Block,
            children,
        }))
    }

    fn statement_kind(&mut self) -> Statement {
        let sealed = self
            .sealed_modifier()
            .map(|(next, flag)| (self.kind(next), self.kind(next + 1), flag));
        match sealed {
            Some((TokenKind::Punct(Punct::At), after, flag))
                if flag == Flag::NonSealed || after != TokenKind::Keyword(Keyword::Interface) =>
            {
                return Statement::SealedClass;
            }
            Some((
                TokenKind::Keyword(
                    Keyword::Abstract
                    | Keyword::Final
                    | Keyword::Strictfp
                    | Keyword::Class
                    | Keyword::Interface
                    | Keyword::Enum,
                ),
                _,
                _,
            )) => return Statement::SealedClass,
            _ => {}
        }
        if let (
            TokenKind::Identifier,
            "yield",
            TokenKind::Identifier | TokenKind::Keyword(Keyword::Underscore),
        ) = (self.kind(0), self.text(0), self.kind(1))
        {
            return Statement::Other;
        }
        let declaration = self.probe(|p| {
            let mut ignored = Vec::new();
            let by_first = match p.kind(0) {
                TokenKind::Keyword(Keyword::Abstract | Keyword::Strictfp) => {
                    Some(Statement::LocalClass)
                }
                TokenKind::Keyword(Keyword::Final) | TokenKind::Punct(Punct::At) => {
                    Some(Statement::LocalVariable)
                }
                _ => None,
            };
            if let Err(error) = p.local_modifiers(&mut ignored) {
                return by_first.ok_or(error);
            }
            match (p.kind(0), p.text(0), p.kind(1)) {
                (TokenKind::Keyword(Keyword::Class | Keyword::Interface | Keyword::Enum), _, _) => {
                    return Ok(Statement::LocalClass);
                }
                (TokenKind::Identifier, "record", TokenKind::Identifier) => {
                    return Ok(Statement::LocalClass);
                }
                (TokenKind::Punct(Punct::At), _, TokenKind::Keyword(Keyword::Interface)) => {
                    return Ok(Statement::LocalClass);
                }
                _ => {}
            }
            if let Some(statement) = by_first {
                return Ok(statement);
            }
            match (p.probe(Self::generic_start), p.ty().map(|_| p.kind(0))) {
                (Ok(()), Err(_))
                | (_, Ok(TokenKind::Identifier | TokenKind::Keyword(Keyword::Underscore))) => {
                    Ok(Statement::LocalVariable)
                }
                (Err(_), Err(error)) => Err(error),
                (_, Ok(_)) => Ok(Statement::Other),
            }
        });
        declaration.unwrap_or(Statement::Other)
    }

    fn bare_resource(&mut self) -> Result<Option<Element>, ParseError> {
        let ty = self.class_type_name(Vec::new(), |p| p.type_or_void(Self::ty))?;
        if let Element::Node(Node { children, .. }) = &ty
            && let Some(Element::Node(
                arguments @ Node {
                    kind: NodeKind::TypeArguments,
                    ..
                },
            )) = children.last()
            && let Some(open) = arguments
                .tokens()
                .into_iter()
                .find(|t| matches!(t.kind.class(), TokenClass::Significant))
        {
            return Err(ParseError {
                offset: open.start,
                message: RESOURCE_NEEDS_VARIABLE.to_owned(),
            });
        }
        Ok(Some(ty))
    }

    fn array_resource(&mut self) -> Result<(), ParseError> {
        let array = self.probe(|p| {
            let base = p.type_base(|p| p.type_or_void(Self::ty))?;
            if let Element::Node(Node {
                kind: NodeKind::PrimitiveType,
                ..
            }) = base
            {
                p.type_annotations()?;
            }
            let at = p.token(0).map_or(p.source.len(), |t| t.start);
            let mut dimensions = Vec::new();
            p.dimensions(&mut dimensions)?;
            Ok((at, dimensions, p.kind(0)))
        });
        match array {
            Ok((offset, dimensions, end)) => match (dimensions.as_slice(), end) {
                ([_, ..], TokenKind::Punct(Punct::RParen | Punct::Semicolon)) => Err(ParseError {
                    offset,
                    message: RESOURCE_NEEDS_VARIABLE.to_owned(),
                }),
                _ => Ok(()),
            },
            Err(_) => Ok(()),
        }
    }

    fn bare_type(
        &mut self,
        bare: fn(&mut Self) -> Result<Option<Element>, ParseError>,
        array: &str,
    ) -> Result<Option<Element>, ParseError> {
        let start = self.probe(Self::generic_start);
        let end =
            self.probe(
                |p| match p.class_type_name(Vec::new(), |p| p.type_or_void(Self::ty)) {
                    Ok(_) => p.type_end(),
                    Err(_) => Ok(TypeEnd::Other),
                },
            );
        match (start, end) {
            (Err(_), _) | (Ok(()), Ok(TypeEnd::Other)) => Ok(None),
            (Ok(()), Ok(TypeEnd::Bare)) => bare(self),
            (Ok(()), Ok(TypeEnd::Array(offset))) => Err(ParseError {
                offset,
                message: array.to_owned(),
            }),
            (Ok(()), Err(error)) => Err(error),
        }
    }

    fn type_end(&mut self) -> Result<TypeEnd, ParseError> {
        let mut ignored = Vec::new();
        match (self.kind(0), self.kind(1)) {
            (TokenKind::Identifier | TokenKind::Keyword(Keyword::Underscore), _) => {
                Ok(TypeEnd::Other)
            }
            (TokenKind::Punct(Punct::LBracket | Punct::At), _) => {
                let at = self.token(0).map_or(self.source.len(), |t| t.start);
                self.dimensions(&mut ignored)?;
                match self.kind(0) {
                    TokenKind::Punct(Punct::ColonColon) => Ok(TypeEnd::Other),
                    TokenKind::Punct(Punct::LBracket | Punct::At) => {
                        self.type_annotations()?;
                        match self.kind(0) {
                            TokenKind::Punct(Punct::LBracket) => {
                                self.bump(&mut ignored);
                                self.missing("']' expected")
                            }
                            _ => Ok(TypeEnd::Other),
                        }
                    }
                    _ => Ok(TypeEnd::Array(at)),
                }
            }
            (TokenKind::Punct(Punct::Dot), TokenKind::Punct(Punct::Lt)) => {
                self.bump(&mut ignored);
                self.fail("illegal start of type")
            }
            (TokenKind::Punct(Punct::Dot), TokenKind::Keyword(Keyword::This)) => {
                self.bump(&mut ignored);
                self.fail(RECEIVER_THIS)
            }
            (TokenKind::Punct(Punct::Dot), _) => {
                self.bump(&mut ignored);
                while self.kind(0) == TokenKind::Punct(Punct::At) {
                    self.annotation()?;
                }
                self.missing("<identifier> expected")
            }
            _ => Ok(TypeEnd::Bare),
        }
    }

    fn generic_start(&mut self) -> Result<(), ParseError> {
        let mut ignored = Vec::new();
        self.expect(TokenKind::Identifier, &mut ignored)?;
        while self.kind(0) == TokenKind::Punct(Punct::Dot) {
            self.bump(&mut ignored);
            while self.kind(0) == TokenKind::Punct(Punct::At) {
                self.annotation()?;
            }
            self.expect(TokenKind::Identifier, &mut ignored)?;
        }
        self.expect(TokenKind::Punct(Punct::Lt), &mut ignored)
    }

    pub(super) fn block_statement(&mut self) -> Parsed {
        match self.statement_kind() {
            Statement::LocalClass => {
                let mut children = Vec::new();
                self.modifiers(&mut children)?;
                let declaration = self.type_declaration(children)?;
                Ok(Element::Node(Node {
                    kind: NodeKind::LocalClassDecl,
                    children: vec![declaration],
                }))
            }
            Statement::LocalVariable => {
                let (mut children, restricted) = self.local_variable_head()?;
                self.variable_declarators(&mut children, restricted)?;
                self.expect(TokenKind::Punct(Punct::Semicolon), &mut children)?;
                Ok(Element::Node(Node {
                    kind: NodeKind::LocalVariableDecl,
                    children,
                }))
            }
            Statement::SealedClass => {
                self.fail("sealed or non-sealed local classes are not allowed")
            }
            Statement::Other => self.statement(),
        }
    }

    fn embedded(&mut self, other: fn(&mut Self) -> Parsed) -> Parsed {
        match self.statement_kind() {
            Statement::LocalVariable => {
                let (mut ignored, restricted) = self.local_variable_head()?;
                let declaration = self.fail("variable declaration not allowed here");
                self.variable_declarators(&mut ignored, restricted)?;
                self.expect(TokenKind::Punct(Punct::Semicolon), &mut ignored)?;
                declaration
            }
            Statement::LocalClass | Statement::SealedClass | Statement::Other => other(self),
        }
    }

    fn local_modifiers(&mut self, out: &mut Vec<Element>) -> Result<(), ParseError> {
        match self.kind(0) {
            TokenKind::Identifier => {
                out.push(Element::Node(Node {
                    kind: NodeKind::Modifiers,
                    children: Vec::new(),
                }));
                Ok(())
            }
            _ => self.modifiers(out).map(|_| ()),
        }
    }

    fn local_variable_head(
        &mut self,
    ) -> Result<(Vec<Element>, Result<(), ParseError>), ParseError> {
        let mut children = Vec::new();
        self.local_modifiers(&mut children)?;
        let ty = self.type_or_void(Self::ty)?;
        let restricted = self.restricted_type(&ty);
        children.push(ty);
        Ok((children, restricted))
    }

    fn restricted_type(&self, ty: &Element) -> Result<(), ParseError> {
        let (element, dimension) = match ty {
            Element::Node(Node {
                kind: NodeKind::ArrayType,
                children,
            }) => (children.first(), children.get(1)),
            other => (Some(other), None),
        };
        let Some(Element::Node(
            class @ Node {
                kind: NodeKind::ClassType,
                ..
            },
        )) = element
        else {
            return Ok(());
        };
        let tokens = class.tokens();
        let significant: Vec<_> = tokens
            .iter()
            .filter(|t| matches!(t.kind.class(), TokenClass::Significant))
            .collect();
        let [name] = significant.as_slice() else {
            return Ok(());
        };
        match (&self.source[name.start..name.end], dimension) {
            ("sealed", _) => Err(ParseError {
                offset: name.start,
                message: "'sealed' is not allowed here".to_owned(),
            }),
            ("var", Some(Element::Node(Node { children, .. })))
                if !children.iter().any(|element| {
                    matches!(
                        element,
                        Element::Node(Node {
                            kind: NodeKind::Annotation,
                            ..
                        })
                    )
                }) =>
            {
                Err(ParseError {
                    offset: name.start,
                    message: "'var' is not allowed as an element type of an array".to_owned(),
                })
            }
            _ => Ok(()),
        }
    }

    fn parenthesized(&mut self, out: &mut Vec<Element>) -> Result<(), ParseError> {
        let mut children = Vec::new();
        self.expect(TokenKind::Punct(Punct::LParen), &mut children)?;
        children.push(self.expression()?);
        self.expect(TokenKind::Punct(Punct::RParen), &mut children)?;
        out.push(Element::Node(Node {
            kind: NodeKind::Parenthesized,
            children,
        }));
        Ok(())
    }

    fn statement_expression(expression: &Element) -> Result<(), ParseError> {
        let (kind, tokens) = match expression {
            Element::Node(node) => (Some(node.kind), node.tokens()),
            Element::Token(token) => (None, vec![*token]),
        };
        let mut significant = tokens
            .iter()
            .filter(|t| matches!(t.kind.class(), TokenClass::Significant));
        let first = significant.next();
        match (kind, first.map(|t| t.kind)) {
            (
                Some(
                    NodeKind::Assignment
                    | NodeKind::Postfix
                    | NodeKind::MethodCall
                    | NodeKind::NewClass,
                ),
                _,
            )
            | (
                Some(NodeKind::Unary),
                Some(TokenKind::Punct(Punct::PlusPlus | Punct::MinusMinus)),
            ) => Ok(()),
            _ => Err(ParseError {
                offset: first.map_or(0, |t| t.start),
                message: NOT_A_STATEMENT.to_owned(),
            }),
        }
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
                children.push(self.embedded(Self::statement)?);
                if self.kind(0) == TokenKind::Keyword(Keyword::Else) {
                    self.bump(&mut children);
                    children.push(self.embedded(Self::statement)?);
                }
                NodeKind::IfStmt
            }
            (TokenKind::Keyword(Keyword::While), _, _) => {
                self.bump(&mut children);
                self.parenthesized(&mut children)?;
                children.push(self.embedded(Self::statement)?);
                NodeKind::WhileStmt
            }
            (TokenKind::Keyword(Keyword::Do), _, _) => {
                self.bump(&mut children);
                children.push(self.embedded(Self::statement)?);
                self.expect(TokenKind::Keyword(Keyword::While), &mut children)?;
                self.parenthesized(&mut children)?;
                self.expect(TokenKind::Punct(Punct::Semicolon), &mut children)?;
                NodeKind::DoStmt
            }
            (TokenKind::Keyword(Keyword::For), _, _) => return self.for_statement(),
            (TokenKind::Keyword(Keyword::Try), _, _) => return self.try_statement(),
            (TokenKind::Keyword(Keyword::Switch), _, _) => {
                self.bump(&mut children);
                self.parenthesized(&mut children)?;
                children.push(self.switch_block(|p| p.embedded(Self::expression_statement))?);
                NodeKind::SwitchStmt
            }
            (TokenKind::Keyword(Keyword::Return), _, _) => {
                self.bump(&mut children);
                if self.kind(0) != TokenKind::Punct(Punct::Semicolon) {
                    children.push(self.expression()?);
                }
                self.expect(TokenKind::Punct(Punct::Semicolon), &mut children)?;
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
                self.expect(TokenKind::Punct(Punct::Semicolon), &mut children)?;
                kind
            }
            (TokenKind::Keyword(Keyword::Throw), _, _) => {
                self.bump(&mut children);
                children.push(self.expression()?);
                self.expect(TokenKind::Punct(Punct::Semicolon), &mut children)?;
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
                self.expect(TokenKind::Punct(Punct::Semicolon), &mut children)?;
                NodeKind::AssertStmt
            }
            (TokenKind::Keyword(Keyword::Case | Keyword::Default), _, _) => {
                return self.fail("orphaned case");
            }
            (TokenKind::Keyword(Keyword::Else), _, _) => return self.fail("'else' without 'if'"),
            (TokenKind::Identifier, _, TokenKind::Punct(Punct::Colon)) => {
                self.bump(&mut children);
                self.bump(&mut children);
                children.push(self.embedded(Self::statement)?);
                NodeKind::LabeledStmt
            }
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
                self.expect(TokenKind::Punct(Punct::Semicolon), &mut children)?;
                NodeKind::YieldStmt
            }
            _ => return self.expression_statement(),
        };
        Ok(Element::Node(Node { kind, children }))
    }

    fn for_statement(&mut self) -> Parsed {
        let mut children = Vec::new();
        self.bump(&mut children);
        self.expect(TokenKind::Punct(Punct::LParen), &mut children)?;
        let each = self.probe(|p| {
            let (mut ignored, _) = p.local_variable_head()?;
            p.expect_identifier(&mut ignored, Self::missing)?;
            p.dimensions(&mut ignored)?;
            Ok(p.kind(0))
        });
        if let Ok(TokenKind::Punct(Punct::Colon)) = each {
            let (mut variable, restricted) = self.local_variable_head()?;
            self.expect_identifier(&mut variable, Self::missing)?;
            self.dimensions(&mut variable)?;
            restricted?;
            children.push(Element::Node(Node {
                kind: NodeKind::LocalVariableDecl,
                children: variable,
            }));
            self.bump(&mut children);
            children.push(self.expression()?);
            self.expect(TokenKind::Punct(Punct::RParen), &mut children)?;
            children.push(self.embedded(Self::statement)?);
            return Ok(Element::Node(Node {
                kind: NodeKind::ForEachStmt,
                children,
            }));
        }
        let mut init = Vec::new();
        match (self.kind(0), self.statement_kind()) {
            (TokenKind::Punct(Punct::Semicolon), _) => {}
            (_, Statement::LocalVariable) => {
                let (mut variable, restricted) = self.local_variable_head()?;
                self.variable_declarators(&mut variable, restricted)?;
                init.push(Element::Node(Node {
                    kind: NodeKind::LocalVariableDecl,
                    children: variable,
                }));
            }
            _ => {
                self.bare_type(|p| p.fail(NOT_A_STATEMENT), NOT_A_STATEMENT)?;
                self.expression_list(&mut init)?;
            }
        }
        children.push(Element::Node(Node {
            kind: NodeKind::ForInit,
            children: init,
        }));
        self.expect(TokenKind::Punct(Punct::Semicolon), &mut children)?;
        if self.kind(0) != TokenKind::Punct(Punct::Semicolon) {
            children.push(self.expression()?);
        }
        self.expect(TokenKind::Punct(Punct::Semicolon), &mut children)?;
        let mut update = Vec::new();
        if self.kind(0) != TokenKind::Punct(Punct::RParen) {
            self.expression_list(&mut update)?;
        }
        children.push(Element::Node(Node {
            kind: NodeKind::ForUpdate,
            children: update,
        }));
        self.expect(TokenKind::Punct(Punct::RParen), &mut children)?;
        children.push(self.embedded(Self::statement)?);
        Ok(Element::Node(Node {
            kind: NodeKind::ForStmt,
            children,
        }))
    }

    fn expression_list(&mut self, out: &mut Vec<Element>) -> Result<(), ParseError> {
        loop {
            let expression = self.expression()?;
            Self::statement_expression(&expression)?;
            out.push(expression);
            match self.kind(0) {
                TokenKind::Punct(Punct::Comma) => self.bump(out),
                _ => return Ok(()),
            }
        }
    }

    fn try_statement(&mut self) -> Parsed {
        let mut children = Vec::new();
        self.bump(&mut children);
        if self.kind(0) == TokenKind::Punct(Punct::LParen) {
            let mut resources = Vec::new();
            self.bump(&mut resources);
            while self.kind(0) != TokenKind::Punct(Punct::RParen) {
                let resource = match self.statement_kind() {
                    Statement::LocalVariable => {
                        let (mut resource, restricted) = self.local_variable_head()?;
                        self.expect_identifier(&mut resource, Self::missing)?;
                        self.expect(TokenKind::Punct(Punct::Assign), &mut resource)?;
                        resource.push(self.expression()?);
                        restricted?;
                        resource
                    }
                    Statement::LocalClass | Statement::SealedClass | Statement::Other => {
                        self.array_resource()?;
                        match self.bare_type(Self::bare_resource, RESOURCE_NEEDS_VARIABLE)? {
                            Some(ty) => vec![ty],
                            None => vec![self.expression()?],
                        }
                    }
                };
                resources.push(Element::Node(Node {
                    kind: NodeKind::Resource,
                    children: resource,
                }));
                match self.kind(0) {
                    TokenKind::Punct(Punct::Semicolon) => self.bump(&mut resources),
                    _ => break,
                }
            }
            self.expect(TokenKind::Punct(Punct::RParen), &mut resources)?;
            children.push(Element::Node(Node {
                kind: NodeKind::ResourceSpecification,
                children: resources,
            }));
        }
        children.push(self.block()?);
        while self.kind(0) == TokenKind::Keyword(Keyword::Catch) {
            let mut catch = Vec::new();
            self.bump(&mut catch);
            self.expect(TokenKind::Punct(Punct::LParen), &mut catch)?;
            self.modifiers(&mut catch)?;
            let mut types = vec![self.type_or_void(Self::ty)?];
            while self.kind(0) == TokenKind::Punct(Punct::Pipe) {
                self.bump(&mut types);
                types.push(self.type_or_void(Self::ty)?);
            }
            catch.push(Element::Node(Node {
                kind: NodeKind::CatchType,
                children: types,
            }));
            self.expect_identifier(&mut catch, Self::missing)?;
            self.expect(TokenKind::Punct(Punct::RParen), &mut catch)?;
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

    fn expression_statement(&mut self) -> Parsed {
        self.bare_type(|p| p.fail(NOT_A_STATEMENT), NOT_A_STATEMENT)?;
        let expression = self.expression_in_statement()?;
        Self::statement_expression(&expression)?;
        let mut children = vec![expression];
        self.expect(TokenKind::Punct(Punct::Semicolon), &mut children)?;
        Ok(Element::Node(Node {
            kind: NodeKind::ExpressionStmt,
            children,
        }))
    }

    pub(super) fn expression_rule(&mut self) -> Parsed {
        let mut children = vec![self.expression()?];
        self.expect(TokenKind::Punct(Punct::Semicolon), &mut children)?;
        Ok(Element::Node(Node {
            kind: NodeKind::ExpressionStmt,
            children,
        }))
    }

    pub(super) fn switch_block(&mut self, rule: fn(&mut Self) -> Parsed) -> Parsed {
        let mut children = Vec::new();
        self.expect(TokenKind::Punct(Punct::LBrace), &mut children)?;
        while self.kind(0) != TokenKind::Punct(Punct::RBrace) {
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
                            TokenKind::Keyword(Keyword::Case) | TokenKind::Punct(Punct::RBrace) => {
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
                            TokenKind::Eof => return self.missing("'}' expected"),
                            _ => entry.push(self.block_statement()?),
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
        self.bump(&mut children);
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
                loop {
                    match self.kind(0) {
                        TokenKind::Keyword(Keyword::Default) => self.bump(&mut children),
                        _ => children.push(self.case_element()?),
                    }
                    match self.kind(0) {
                        TokenKind::Punct(Punct::Comma) => self.bump(&mut children),
                        _ => break,
                    }
                }
                if self.text(0) == "when" && self.kind(0) == TokenKind::Identifier {
                    let mut guard = Vec::new();
                    self.bump(&mut guard);
                    guard.push(self.expression()?);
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

    fn case_element(&mut self) -> Parsed {
        let start = self.probe(|p| {
            let mut ignored = Vec::new();
            let modified = p.modifiers(&mut ignored)?;
            Ok((modified, p.ty().map(|_| p.kind(0))))
        });
        match start {
            Err(_)
            | Ok((Modified::Yes(_), _))
            | Ok((
                Modified::No,
                Ok(
                    TokenKind::Identifier
                    | TokenKind::Keyword(Keyword::Underscore)
                    | TokenKind::Punct(Punct::LParen),
                ),
            )) => self.pattern(Self::fail),
            _ => self.conditional_expression(),
        }
    }

    pub(super) fn pattern(&mut self, absent: fn(&Self, &str) -> Result<(), ParseError>) -> Parsed {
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
        let start = self.token(0).map_or(self.source.len(), |t| t.start);
        let mut children = Vec::new();
        let modifiers = self.pattern_modifiers(&mut children)?;
        children.push(self.type_or_void(Self::ty)?);
        match self.kind(0) {
            TokenKind::Punct(Punct::LParen) => {
                self.bump(&mut children);
                while self.kind(0) != TokenKind::Punct(Punct::RParen) {
                    children.push(self.pattern(absent)?);
                    match self.kind(0) {
                        TokenKind::Punct(Punct::Comma) => self.bump(&mut children),
                        _ => break,
                    }
                }
                self.expect(TokenKind::Punct(Punct::RParen), &mut children)?;
                match modifiers {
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
                self.expect_identifier(&mut children, absent)?;
                Ok(Element::Node(Node {
                    kind: NodeKind::TypePattern,
                    children,
                }))
            }
        }
    }
}
