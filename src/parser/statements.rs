use super::declarations::{Flag, Modified, PatternModifiers, Scope, VariableType};
use super::projection::{Construct, project};
use super::types::{
    BaseKind, CLASS_TYPE, Dimensions, NameKind, Restriction, TYPE, TYPE_BASE, TYPE_OR_VOID,
    TypeName, TypeOrVoid, UNCHECKED_TYPE, UNRESTRICTED_TYPE_OR_VOID, shape,
};
use super::{Expected, ParseError, Parsed, Parser};
use crate::lexer::token::{Keyword, Punct, Token, TokenClass, TokenKind};
use crate::parser::syntax::{Element, Node, NodeKind};

enum ElementType {
    Plain,
    Generic,
}

enum ArrayResource {
    Other,
    Rejected(usize),
}

struct ResourceTerm(Element);

enum TypeEnd {
    Bare,
    Array(usize),
    Other,
}

const NOT_A_STATEMENT: &str = "not a statement";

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

const SEALED_LOCAL_CLASS: &str = "sealed or non-sealed local classes are not allowed";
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
        self.expect(Expected::LBrace, &mut children)?;
        loop {
            match self.kind(0) {
                TokenKind::Punct(Punct::RBrace) | TokenKind::Eof => break,
                _ => children.push(self.block_statement()?),
            }
        }
        self.expect(Expected::RBrace, &mut children)?;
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
        if let TokenKind::Keyword(
            Keyword::Public
            | Keyword::Protected
            | Keyword::Private
            | Keyword::Static
            | Keyword::Native
            | Keyword::Transient
            | Keyword::Volatile,
        ) = self.kind(0)
        {
            return Statement::Other;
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
            match (
                p.probe(Self::generic_start),
                p.read(TYPE).map(|_| p.kind(0)),
            ) {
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
        let class = self.read(CLASS_TYPE)?;
        let last = class
            .members
            .last()
            .map_or(&class.arguments, |member| &member.arguments);
        match last {
            Some(arguments) => Err(ParseError {
                offset: arguments.open.token.start,
                message: RESOURCE_NEEDS_VARIABLE.to_owned(),
            }),
            None => Ok(Some(Element::Node(
                self.weave(project(Construct::ClassType(class))),
            ))),
        }
    }

    fn array_resource(&mut self) -> ArrayResource {
        let start = self.token(0).map_or(self.scan.source.len(), |t| t.start);
        self.probe(|p| {
            let base = match p.read(TYPE_BASE)?.kind {
                BaseKind::Primitive(_) => {
                    p.annotations()?;
                    ElementType::Plain
                }
                BaseKind::Class(class)
                    if class.arguments.is_some()
                        || class
                            .members
                            .iter()
                            .any(|member| member.arguments.is_some()) =>
                {
                    ElementType::Generic
                }
                BaseKind::Class(_) => ElementType::Plain,
            };
            let at = p.token(0).map_or(p.scan.source.len(), |t| t.start);
            let mut ignored = Vec::new();
            Ok(
                match (p.dimensions(&mut ignored)?, p.kind(0), p.kind(1), base) {
                    (Dimensions::Absent, _, _, _)
                    | (
                        Dimensions::Plain | Dimensions::Annotated,
                        TokenKind::Punct(Punct::Dot),
                        TokenKind::Keyword(Keyword::Class),
                        ElementType::Plain,
                    ) => ArrayResource::Other,
                    (
                        Dimensions::Plain | Dimensions::Annotated,
                        TokenKind::Punct(Punct::ColonColon),
                        _,
                        _,
                    ) => ArrayResource::Rejected(start),
                    (Dimensions::Plain | Dimensions::Annotated, _, _, _) => {
                        ArrayResource::Rejected(at)
                    }
                },
            )
        })
        .unwrap_or(ArrayResource::Other)
    }

    fn resource_term(&mut self) -> Result<ResourceTerm, ParseError> {
        let rejected = |offset| ParseError {
            offset,
            message: RESOURCE_NEEDS_VARIABLE.to_owned(),
        };
        match self.array_resource() {
            ArrayResource::Rejected(offset) => return Err(rejected(offset)),
            ArrayResource::Other => {}
        }
        if let Some(ty) = self.bare_type(Self::bare_resource, RESOURCE_NEEDS_VARIABLE)? {
            return Ok(ResourceTerm(ty));
        }
        let start = self.token(0).map_or(self.scan.source.len(), |t| t.start);
        let expression = self.expression()?;
        let significant = |tokens: Vec<Token>| {
            tokens
                .into_iter()
                .find(|t| matches!(t.kind.class(), TokenClass::Significant))
                .map_or(start, |t| t.start)
        };
        let offset = match &expression {
            Element::Token(_)
            | Element::Node(Node {
                kind:
                    NodeKind::Name | NodeKind::FieldAccess | NodeKind::This | NodeKind::ClassLiteral,
                ..
            }) => return Ok(ResourceTerm(expression)),
            Element::Node(Node {
                kind: NodeKind::MethodCall,
                children,
            }) => significant(children.last().map(Element::tokens).unwrap_or_default()),
            Element::Node(Node {
                kind:
                    NodeKind::ArrayAccess
                    | NodeKind::Binary
                    | NodeKind::Assignment
                    | NodeKind::InstanceOf
                    | NodeKind::Conditional
                    | NodeKind::Postfix,
                children,
            }) => significant(
                children
                    .iter()
                    .filter_map(|child| match child {
                        Element::Token(token) => Some(*token),
                        Element::Node(_) => None,
                    })
                    .collect(),
            ),
            Element::Node(Node {
                kind:
                    NodeKind::CompilationUnit
                    | NodeKind::PackageDecl
                    | NodeKind::ImportDecl
                    | NodeKind::ModuleDecl
                    | NodeKind::ModuleDirective
                    | NodeKind::QualifiedName
                    | NodeKind::Modifiers
                    | NodeKind::Annotation
                    | NodeKind::AnnotationArguments
                    | NodeKind::ElementValuePair
                    | NodeKind::ElementValueArray
                    | NodeKind::ClassDecl
                    | NodeKind::InterfaceDecl
                    | NodeKind::EnumDecl
                    | NodeKind::RecordDecl
                    | NodeKind::AnnotationTypeDecl
                    | NodeKind::TypeParameters
                    | NodeKind::TypeParameter
                    | NodeKind::TypeBound
                    | NodeKind::ExtendsClause
                    | NodeKind::ImplementsClause
                    | NodeKind::PermitsClause
                    | NodeKind::ClassBody
                    | NodeKind::EnumBody
                    | NodeKind::EnumConstant
                    | NodeKind::RecordHeader
                    | NodeKind::RecordComponent
                    | NodeKind::FieldDecl
                    | NodeKind::VariableDeclarator
                    | NodeKind::MethodDecl
                    | NodeKind::ConstructorDecl
                    | NodeKind::CompactConstructorDecl
                    | NodeKind::FormalParameters
                    | NodeKind::FormalParameter
                    | NodeKind::ReceiverParameter
                    | NodeKind::ThrowsClause
                    | NodeKind::DefaultValue
                    | NodeKind::Initializer
                    | NodeKind::EmptyDecl
                    | NodeKind::PrimitiveType
                    | NodeKind::ClassType
                    | NodeKind::ArrayType
                    | NodeKind::Dimension
                    | NodeKind::TypeArguments
                    | NodeKind::Wildcard
                    | NodeKind::VoidType
                    | NodeKind::Block
                    | NodeKind::LocalVariableDecl
                    | NodeKind::LocalClassDecl
                    | NodeKind::ExpressionStmt
                    | NodeKind::IfStmt
                    | NodeKind::WhileStmt
                    | NodeKind::DoStmt
                    | NodeKind::ForStmt
                    | NodeKind::ForInit
                    | NodeKind::ForUpdate
                    | NodeKind::ForEachStmt
                    | NodeKind::TryStmt
                    | NodeKind::ResourceSpecification
                    | NodeKind::Resource
                    | NodeKind::CatchClause
                    | NodeKind::CatchType
                    | NodeKind::FinallyClause
                    | NodeKind::SwitchStmt
                    | NodeKind::SwitchBlock
                    | NodeKind::SwitchRule
                    | NodeKind::SwitchGroup
                    | NodeKind::SwitchLabel
                    | NodeKind::Guard
                    | NodeKind::ReturnStmt
                    | NodeKind::BreakStmt
                    | NodeKind::ContinueStmt
                    | NodeKind::ThrowStmt
                    | NodeKind::YieldStmt
                    | NodeKind::SynchronizedStmt
                    | NodeKind::LabeledStmt
                    | NodeKind::AssertStmt
                    | NodeKind::EmptyStmt
                    | NodeKind::Literal
                    | NodeKind::Arguments
                    | NodeKind::NewClass
                    | NodeKind::NewArray
                    | NodeKind::ArrayInitializer
                    | NodeKind::Unary
                    | NodeKind::Lambda
                    | NodeKind::LambdaParameters
                    | NodeKind::MethodReference
                    | NodeKind::Cast
                    | NodeKind::Parenthesized
                    | NodeKind::Super
                    | NodeKind::SwitchExpr
                    | NodeKind::TypePattern
                    | NodeKind::RecordPattern
                    | NodeKind::MatchAllPattern,
                ..
            }) => start,
        };
        Err(rejected(offset))
    }

    fn bare_type(
        &mut self,
        bare: fn(&mut Self) -> Result<Option<Element>, ParseError>,
        array: &str,
    ) -> Result<Option<Element>, ParseError> {
        let start = self.probe(Self::generic_start);
        let end = self.probe(|p| match p.read(CLASS_TYPE) {
            Ok(_) => p.type_end(),
            Err(_) => Ok(TypeEnd::Other),
        });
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
                let at = self.token(0).map_or(self.scan.source.len(), |t| t.start);
                self.dimensions(&mut ignored)?;
                match self.kind(0) {
                    TokenKind::Punct(Punct::ColonColon) => Ok(TypeEnd::Other),
                    TokenKind::Punct(Punct::LBracket | Punct::At) => {
                        self.annotations()?;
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
        self.expect(Expected::Identifier, &mut ignored)?;
        while self.kind(0) == TokenKind::Punct(Punct::Dot) {
            self.bump(&mut ignored);
            while self.kind(0) == TokenKind::Punct(Punct::At) {
                self.annotation()?;
            }
            self.expect(Expected::Identifier, &mut ignored)?;
        }
        self.expect(Expected::Lt, &mut ignored)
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
                let (mut children, variable_type) = self.local_variable_head()?;
                self.variable_declarators(&mut children, variable_type, Scope::Local)?;
                self.expect(Expected::Semicolon, &mut children)?;
                Ok(Element::Node(Node {
                    kind: NodeKind::LocalVariableDecl,
                    children,
                }))
            }
            Statement::SealedClass => self.fail(SEALED_LOCAL_CLASS),
            Statement::Other => self.statement(),
        }
    }

    fn embedded(&mut self, other: fn(&mut Self) -> Parsed) -> Parsed {
        match self.statement_kind() {
            Statement::LocalVariable => {
                let (mut ignored, variable_type) = self.local_variable_head()?;
                let declaration = self.fail("variable declaration not allowed here");
                self.variable_declarators(&mut ignored, variable_type, Scope::Local)?;
                self.expect(Expected::Semicolon, &mut ignored)?;
                declaration
            }
            Statement::LocalClass => {
                let mut ignored = Vec::new();
                self.modifiers(&mut ignored)?;
                let declaration =
                    self.fail("class, interface or enum declaration not allowed here");
                self.type_declaration(ignored)?;
                declaration
            }
            Statement::SealedClass => self.fail(SEALED_LOCAL_CLASS),
            Statement::Other => other(self),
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

    fn local_variable_head(&mut self) -> Result<(Vec<Element>, VariableType), ParseError> {
        let mut children = Vec::new();
        self.local_modifiers(&mut children)?;
        let ty = self.read(TYPE_OR_VOID)?;
        let variable_type = self.variable_type_of(&ty);
        children.push(Element::Node(
            self.weave(project(Construct::TypeOrVoid(ty))),
        ));
        Ok((children, variable_type))
    }

    fn variable_type_of(&self, ty: &TypeOrVoid) -> VariableType {
        let named = match ty {
            TypeOrVoid::Type(ty) => ty.named().map(|name| {
                let first = ty
                    .dimensions
                    .first()
                    .map_or(Dimensions::Absent, |dimension| {
                        shape(std::slice::from_ref(dimension))
                    });
                (name, first)
            }),
            TypeOrVoid::Void { .. } => None,
        };
        let error = |name: TypeName, message: String| ParseError {
            offset: name.lexeme.token.start,
            message,
        };
        let array = "'var' is not allowed as an element type of an array".to_owned();
        match named.map(|(name, first)| (name, name.kind, first)) {
            Some((name, NameKind::Var, Dimensions::Plain)) => {
                VariableType::VarArray(error(name, array))
            }
            Some((name, NameKind::Var, Dimensions::Absent | Dimensions::Annotated)) => {
                VariableType::Var(error(name, array))
            }
            Some((name, NameKind::Restricted(word), _)) => {
                VariableType::Restricted(error(name, format!("'{word}' is not allowed here")))
            }
            Some((_, NameKind::Plain, _)) | None => VariableType::Explicit,
        }
    }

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
                children.push(self.switch_block(|p| p.embedded(Self::expression_statement))?);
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
                self.expect(Expected::Semicolon, &mut children)?;
                NodeKind::YieldStmt
            }
            _ => return self.expression_statement(),
        };
        Ok(Element::Node(Node { kind, children }))
    }

    fn for_statement(&mut self) -> Parsed {
        let mut children = Vec::new();
        self.bump(&mut children);
        self.expect(Expected::LParen, &mut children)?;
        let each = self.probe(|p| {
            let (mut ignored, _) = p.local_variable_head()?;
            p.expect_identifier(&mut ignored, Self::missing)?;
            p.dimensions(&mut ignored)?;
            Ok(p.kind(0))
        });
        if let Ok(TokenKind::Punct(Punct::Colon)) = each {
            let (mut variable, variable_type) = self.local_variable_head()?;
            self.expect_identifier(&mut variable, Self::missing)?;
            let shape = self.declarator_dimensions(&mut variable)?;
            shape.declare(variable_type)?;
            children.push(Element::Node(Node {
                kind: NodeKind::LocalVariableDecl,
                children: variable,
            }));
            self.bump(&mut children);
            children.push(self.expression()?);
            self.expect(Expected::RParen, &mut children)?;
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
                let (mut variable, variable_type) = self.local_variable_head()?;
                self.variable_declarators(&mut variable, variable_type, Scope::Local)?;
                init.push(Element::Node(Node {
                    kind: NodeKind::LocalVariableDecl,
                    children: variable,
                }));
            }
            _ => {
                if let Ok(Some(next)) = self.probe(|p| match p.kind(0) {
                    TokenKind::Keyword(
                        Keyword::Boolean
                        | Keyword::Byte
                        | Keyword::Short
                        | Keyword::Int
                        | Keyword::Long
                        | Keyword::Char
                        | Keyword::Float
                        | Keyword::Double,
                    ) => {
                        p.read(UNCHECKED_TYPE)?;
                        Ok(Some(p.kind(0)))
                    }
                    _ => Ok(None),
                }) && !matches!(next, TokenKind::Punct(Punct::Dot | Punct::At))
                {
                    return self.fail(NOT_A_STATEMENT);
                }
                self.bare_type(|p| p.fail(NOT_A_STATEMENT), NOT_A_STATEMENT)?;
                self.expression_list(&mut init)?;
            }
        }
        children.push(Element::Node(Node {
            kind: NodeKind::ForInit,
            children: init,
        }));
        self.expect(Expected::Semicolon, &mut children)?;
        if self.kind(0) != TokenKind::Punct(Punct::Semicolon) {
            children.push(self.expression()?);
        }
        self.expect(Expected::Semicolon, &mut children)?;
        let mut update = Vec::new();
        if self.kind(0) != TokenKind::Punct(Punct::RParen) {
            self.expression_list(&mut update)?;
        }
        children.push(Element::Node(Node {
            kind: NodeKind::ForUpdate,
            children: update,
        }));
        self.expect(Expected::RParen, &mut children)?;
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
                        let (mut resource, variable_type) = self.local_variable_head()?;
                        self.expect_identifier(&mut resource, Self::missing)?;
                        let shape = self.declarator_dimensions(&mut resource)?;
                        self.expect(Expected::Assign, &mut resource)?;
                        resource.push(self.expression()?);
                        shape.declare(variable_type)?;
                        resource
                    }
                    Statement::LocalClass | Statement::SealedClass | Statement::Other => {
                        vec![self.resource_term()?.0]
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

    fn expression_statement(&mut self) -> Parsed {
        if let Ok(Some(next)) = self.probe(|p| match p.kind(0) {
            TokenKind::Keyword(
                Keyword::Boolean
                | Keyword::Byte
                | Keyword::Short
                | Keyword::Int
                | Keyword::Long
                | Keyword::Char
                | Keyword::Float
                | Keyword::Double,
            ) => {
                p.read(UNCHECKED_TYPE)?;
                Ok(Some(p.kind(0)))
            }
            _ => Ok(None),
        }) && !matches!(next, TokenKind::Punct(Punct::Dot | Punct::At))
        {
            return self.fail(NOT_A_STATEMENT);
        }
        self.bare_type(|p| p.fail(NOT_A_STATEMENT), NOT_A_STATEMENT)?;
        let expression = self.expression_in_statement()?;
        Self::statement_expression(&expression)?;
        let mut children = vec![expression];
        self.expect(Expected::Semicolon, &mut children)?;
        Ok(Element::Node(Node {
            kind: NodeKind::ExpressionStmt,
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
