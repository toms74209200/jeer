use super::creators::ARRAY_INITIALIZER;
use super::projection::Construct;
use super::types::{
    DeclaratorShape, Dimensions, NameKind, THROWN_TYPE, TYPE_OR_VOID, TypeName, TypeOrVoid,
    UNRESTRICTED_TYPE, UNRESTRICTED_UNCHECKED_TYPE_OR_VOID, shape,
};
use super::{Expected, ParseError, Parsed, Parser, TypeContext};
use crate::lexer::token::{Keyword, Punct, TokenKind};
use crate::parser::syntax::{Element, Node, NodeKind};

#[derive(Clone, Copy)]
pub(super) enum Arity {
    Fixed,
    Variable(usize),
}

pub(super) const VARARGS_NOT_LAST: &str = "varargs parameter must be the last parameter";

const ENUM_CONSTANT_EXPECTED: &str = "enum constant expected here";

enum AfterAnnotations {
    Constructor,
    Void,
    Other,
}

pub(super) enum VariableType {
    Explicit,
    Var(super::ParseError),
    VarArray(super::ParseError),
    Restricted(super::ParseError),
}

impl From<&TypeOrVoid> for VariableType {
    fn from(ty: &TypeOrVoid) -> Self {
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
}

#[derive(Clone, Copy)]
pub(super) enum Scope {
    Local,
    Member,
}

enum Name {
    Unnamed,
    Named,
}

#[derive(Clone, Copy)]
pub(super) enum Compound {
    Var(usize),
    Other,
}

enum Returns {
    Constructor,
    Void,
    Value,
}

impl Parser<'_> {
    pub(super) fn member(&mut self, context: TypeContext) -> Parsed {
        let mut children = Vec::new();
        if self.kind(0) == TokenKind::Punct(Punct::Semicolon) {
            self.bump(&mut children);
            return Ok(Element::Node(Node {
                kind: NodeKind::EmptyDecl,
                children,
            }));
        }
        self.modifiers(&mut children)?;
        match (self.kind(0), self.text(0), self.kind(1), self.kind(2)) {
            (TokenKind::Punct(Punct::LBrace), _, _, _) => {
                children.push(self.block()?);
                Ok(Element::Node(Node {
                    kind: NodeKind::Initializer,
                    children,
                }))
            }
            (
                TokenKind::Keyword(Keyword::Class | Keyword::Interface | Keyword::Enum)
                | TokenKind::Punct(Punct::At),
                _,
                _,
                _,
            )
            | (TokenKind::Identifier, "record", TokenKind::Identifier, _) => {
                self.type_declaration(children)
            }
            (TokenKind::Identifier, _, TokenKind::Punct(Punct::LBrace), _)
                if context == TypeContext::Record =>
            {
                self.bump(&mut children);
                children.push(self.block()?);
                Ok(Element::Node(Node {
                    kind: NodeKind::CompactConstructorDecl,
                    children,
                }))
            }
            _ => self.method_or_field(children, context),
        }
    }

    pub(super) fn method_or_field(
        &mut self,
        mut children: Vec<Element>,
        context: TypeContext,
    ) -> Parsed {
        if self.kind(0) == TokenKind::Punct(Punct::Lt) {
            children.push(self.type_parameters()?);
        }
        let after_annotations = match (
            self.probe(|p| {
                p.annotations()?;
                Ok((p.kind(0), p.kind(1)))
            })?,
            context,
        ) {
            (
                (TokenKind::Identifier, TokenKind::Punct(Punct::LParen)),
                TypeContext::Record | TypeContext::Other,
            )
            | ((TokenKind::Identifier, TokenKind::Punct(Punct::LBrace)), TypeContext::Record) => {
                AfterAnnotations::Constructor
            }
            ((TokenKind::Keyword(Keyword::Void), _), TypeContext::Record | TypeContext::Other) => {
                AfterAnnotations::Void
            }
            (_, TypeContext::Record | TypeContext::Other) => AfterAnnotations::Other,
        };
        match (self.kind(0), self.kind(1), after_annotations) {
            (
                TokenKind::Identifier,
                TokenKind::Punct(Punct::LParen),
                AfterAnnotations::Constructor | AfterAnnotations::Other,
            ) => {
                self.bump(&mut children);
                self.method_rest(children, Returns::Constructor)
            }
            (TokenKind::Punct(Punct::At), _, AfterAnnotations::Constructor) => {
                self.fail("illegal start of type")
            }
            (_, _, AfterAnnotations::Void) => {
                let mut void = self.annotations()?;
                self.bump(&mut void);
                children.push(Element::Node(Node {
                    kind: NodeKind::VoidType,
                    children: void,
                }));
                self.expect_identifier(&mut children, Self::missing)?;
                self.method_rest(children, Returns::Void)
            }
            (_, _, AfterAnnotations::Constructor | AfterAnnotations::Other) => {
                children.push(self.take(UNRESTRICTED_TYPE, Construct::from)?);
                match (self.kind(0), self.kind(1)) {
                    (TokenKind::Identifier, TokenKind::Punct(Punct::LParen)) => {
                        self.bump(&mut children);
                        self.method_rest(children, Returns::Value)
                    }
                    _ => {
                        self.variable_declarators(
                            &mut children,
                            VariableType::Explicit,
                            Scope::Member,
                        )?;
                        self.expect(Expected::Semicolon, &mut children)?;
                        Ok(Element::Node(Node {
                            kind: NodeKind::FieldDecl,
                            children,
                        }))
                    }
                }
            }
        }
    }

    fn method_rest(&mut self, mut children: Vec<Element>, returns: Returns) -> Parsed {
        children.push(self.formal_parameters()?);
        let kind = match (returns, self.kind(0)) {
            (Returns::Constructor | Returns::Void, TokenKind::Punct(Punct::LBracket)) => {
                return self.missing("'{' or ';' expected");
            }
            (Returns::Constructor, _) => NodeKind::ConstructorDecl,
            (Returns::Void, _) => NodeKind::MethodDecl,
            (Returns::Value, _) => {
                self.dimensions(&mut children)?;
                NodeKind::MethodDecl
            }
        };
        if self.kind(0) == TokenKind::Keyword(Keyword::Throws) {
            let mut throws = Vec::new();
            self.bump(&mut throws);
            throws.push(self.take(THROWN_TYPE, Construct::Type)?);
            while self.kind(0) == TokenKind::Punct(Punct::Comma) {
                self.bump(&mut throws);
                throws.push(self.take(THROWN_TYPE, Construct::Type)?);
            }
            children.push(Element::Node(Node {
                kind: NodeKind::ThrowsClause,
                children: throws,
            }));
        }
        match self.kind(0) {
            TokenKind::Punct(Punct::LBrace) => children.push(self.block()?),
            TokenKind::Keyword(Keyword::Default) => {
                let mut default = Vec::new();
                self.bump(&mut default);
                default.push(self.element_value()?);
                children.push(Element::Node(Node {
                    kind: NodeKind::DefaultValue,
                    children: default,
                }));
                self.expect(Expected::Semicolon, &mut children)?;
            }
            _ => self.expect(Expected::Semicolon, &mut children)?,
        }
        Ok(Element::Node(Node { kind, children }))
    }

    pub(super) fn variable_declarators(
        &mut self,
        out: &mut Vec<Element>,
        variable_type: VariableType,
        scope: Scope,
    ) -> Result<(), super::ParseError> {
        let shape = self.variable_declarator(out, scope)?;
        let compound = shape.declare(variable_type)?;
        while self.kind(0) == TokenKind::Punct(Punct::Comma) {
            self.bump(out);
            self.variable_declarator(out, scope)?;
            match compound {
                Compound::Var(offset) => {
                    return Err(super::ParseError {
                        offset,
                        message: "'var' is not allowed in a compound declaration".to_owned(),
                    });
                }
                Compound::Other => {}
            }
        }
        Ok(())
    }

    fn variable_declarator(
        &mut self,
        out: &mut Vec<Element>,
        scope: Scope,
    ) -> Result<DeclaratorShape, super::ParseError> {
        let mut declarator = Vec::new();
        let name = match self.kind(0) {
            TokenKind::Keyword(Keyword::Underscore) => Name::Unnamed,
            _ => Name::Named,
        };
        self.expect_identifier(&mut declarator, Self::missing)?;
        let dimensions = self.declarator_dimensions(&mut declarator)?;
        match (self.kind(0), scope, name) {
            (TokenKind::Punct(Punct::Assign), _, _) => {
                self.bump(&mut declarator);
                declarator.push(self.variable_initializer()?);
            }
            (_, Scope::Member, _) | (_, _, Name::Named) => {}
            (_, Scope::Local, Name::Unnamed) => return self.fail("= expected"),
        }
        out.push(Element::Node(Node {
            kind: NodeKind::VariableDeclarator,
            children: declarator,
        }));
        Ok(dimensions)
    }

    pub(super) fn variable_initializer(&mut self) -> Parsed {
        match self.take_if(ARRAY_INITIALIZER, Construct::ArrayInitializer)? {
            Some(initializer) => Ok(initializer),
            None => self.expression(),
        }
    }

    pub(super) fn type_declaration(&mut self, mut children: Vec<Element>) -> Parsed {
        let (kind, context) = match (self.kind(0), self.text(0)) {
            (TokenKind::Keyword(Keyword::Class), _) => (NodeKind::ClassDecl, TypeContext::Other),
            (TokenKind::Keyword(Keyword::Interface), _) => {
                (NodeKind::InterfaceDecl, TypeContext::Other)
            }
            (TokenKind::Keyword(Keyword::Enum), _) => (NodeKind::EnumDecl, TypeContext::Other),
            (TokenKind::Punct(Punct::At), _) => {
                self.bump(&mut children);
                (NodeKind::AnnotationTypeDecl, TypeContext::Other)
            }
            (TokenKind::Identifier, "record") => (NodeKind::RecordDecl, TypeContext::Record),
            _ => {
                return self.fail(super::DECLARATION_EXPECTED);
            }
        };
        self.bump(&mut children);
        let name = self.text(0).to_owned();
        self.expect_identifier(&mut children, Self::missing)?;
        if self.kind(0) == TokenKind::Punct(Punct::Lt) {
            children.push(self.type_parameters()?);
        }
        if kind == NodeKind::RecordDecl {
            children.push(self.record_header()?);
        }
        loop {
            let (clause, read): (NodeKind, fn(&mut Self) -> Parsed) =
                match (self.kind(0), self.text(0)) {
                    (TokenKind::Keyword(Keyword::Extends), _) => (NodeKind::ExtendsClause, |p| {
                        p.take(TYPE_OR_VOID, Construct::TypeOrVoid)
                    }),
                    (TokenKind::Keyword(Keyword::Implements), _) => {
                        (NodeKind::ImplementsClause, |p| {
                            p.take(TYPE_OR_VOID, Construct::TypeOrVoid)
                        })
                    }
                    (TokenKind::Identifier, "permits") => (NodeKind::PermitsClause, |p| {
                        p.qualified_name(NodeKind::ClassType)
                    }),
                    _ => break,
                };
            let mut types = Vec::new();
            self.bump(&mut types);
            types.push(read(self)?);
            while self.kind(0) == TokenKind::Punct(Punct::Comma) {
                self.bump(&mut types);
                types.push(read(self)?);
            }
            children.push(Element::Node(Node {
                kind: clause,
                children: types,
            }));
        }
        match kind {
            NodeKind::EnumDecl => children.push(self.enum_body(&name)?),
            _ => children.push(self.class_body(context)?),
        }
        Ok(Element::Node(Node { kind, children }))
    }

    pub(super) fn class_body(&mut self, context: TypeContext) -> Parsed {
        let mut children = Vec::new();
        self.expect(Expected::LBrace, &mut children)?;
        loop {
            match self.kind(0) {
                TokenKind::Punct(Punct::RBrace) | TokenKind::Eof => break,
                _ => children.push(self.member(context)?),
            }
        }
        self.expect(Expected::RBrace, &mut children)?;
        Ok(Element::Node(Node {
            kind: NodeKind::ClassBody,
            children,
        }))
    }

    fn enum_body(&mut self, name: &str) -> Parsed {
        let mut children = Vec::new();
        self.expect(Expected::LBrace, &mut children)?;
        if self.kind(0) == TokenKind::Punct(Punct::Comma) {
            self.bump(&mut children);
            match self.kind(0) {
                TokenKind::Punct(Punct::Semicolon | Punct::RBrace) => {}
                _ => return self.missing("'}' or ';' expected"),
            }
        }
        loop {
            match self.kind(0) {
                TokenKind::Punct(Punct::Semicolon | Punct::RBrace) => break,
                _ => {
                    match (self.kind(0), self.text(0), self.kind(1)) {
                        (TokenKind::Identifier, "record", TokenKind::Identifier) => {
                            return self.fail(ENUM_CONSTANT_EXPECTED);
                        }
                        (
                            TokenKind::Identifier
                            | TokenKind::Punct(Punct::At | Punct::Lt)
                            | TokenKind::Keyword(Keyword::Underscore),
                            _,
                            _,
                        ) => {}
                        _ => return self.fail(ENUM_CONSTANT_EXPECTED),
                    }
                    let mut constant = Vec::new();
                    let unannotated = self.pos;
                    self.modifiers(&mut constant)?;
                    if self.kind(0) == TokenKind::Punct(Punct::Lt) {
                        return self.fail("illegal start of type");
                    }
                    let absent = match self.pos == unannotated {
                        true => Self::fail,
                        false => Self::missing,
                    };
                    self.expect_identifier(&mut constant, absent)?;
                    if self.kind(0) == TokenKind::Punct(Punct::LParen) {
                        constant.push(self.arguments()?);
                    }
                    if self.kind(0) == TokenKind::Punct(Punct::LBrace) {
                        constant.push(self.class_body(TypeContext::Other)?);
                    }
                    children.push(Element::Node(Node {
                        kind: NodeKind::EnumConstant,
                        children: constant,
                    }));
                    match self.kind(0) {
                        TokenKind::Punct(Punct::Comma) => self.bump(&mut children),
                        TokenKind::Punct(Punct::Semicolon | Punct::RBrace) | TokenKind::Eof => {}
                        _ => return self.missing("',', '}', or ';' expected"),
                    }
                }
            }
        }
        if self.kind(0) == TokenKind::Punct(Punct::Semicolon) {
            self.bump(&mut children);
            loop {
                match self.kind(0) {
                    TokenKind::Punct(Punct::RBrace) | TokenKind::Eof => break,
                    TokenKind::Identifier | TokenKind::Keyword(Keyword::Underscore)
                        if self.text(0) != name
                            && matches!(
                                self.kind(1),
                                TokenKind::Punct(
                                    Punct::LParen | Punct::LBrace | Punct::Comma | Punct::Semicolon
                                )
                            ) =>
                    {
                        return self.fail("enum constant not expected here");
                    }
                    _ => children.push(self.member(TypeContext::Other)?),
                }
            }
        }
        self.expect(Expected::RBrace, &mut children)?;
        Ok(Element::Node(Node {
            kind: NodeKind::EnumBody,
            children,
        }))
    }

    fn record_header(&mut self) -> Parsed {
        let mut children = Vec::new();
        self.expect(Expected::LParen, &mut children)?;
        while self.kind(0) != TokenKind::Punct(Punct::RParen) {
            let mut component = Vec::new();
            self.modifiers(&mut component)?;
            component.push(self.take(UNRESTRICTED_UNCHECKED_TYPE_OR_VOID, Construct::from)?);
            let arity = self.variable_arity(&mut component)?;
            self.expect_identifier(&mut component, Self::missing)?;
            children.push(Element::Node(Node {
                kind: NodeKind::RecordComponent,
                children: component,
            }));
            match (self.kind(0), arity) {
                (TokenKind::Punct(Punct::Comma), Arity::Variable(name)) => {
                    return Err(super::ParseError {
                        offset: name,
                        message: VARARGS_NOT_LAST.to_owned(),
                    });
                }
                (TokenKind::Punct(Punct::Comma), Arity::Fixed) => self.bump(&mut children),
                (_, Arity::Fixed | Arity::Variable(_)) => break,
            }
        }
        self.expect(Expected::RParen, &mut children)?;
        Ok(Element::Node(Node {
            kind: NodeKind::RecordHeader,
            children,
        }))
    }

    pub(super) fn type_parameters(&mut self) -> Parsed {
        let mut children = Vec::new();
        self.bump(&mut children);
        loop {
            let mut parameter = Vec::new();
            self.modifiers(&mut parameter)?;
            self.expect_identifier(&mut parameter, Self::missing)?;
            if self.kind(0) == TokenKind::Keyword(Keyword::Extends) {
                let mut bound = Vec::new();
                self.bump(&mut bound);
                bound.push(self.take(TYPE_OR_VOID, Construct::TypeOrVoid)?);
                while self.kind(0) == TokenKind::Punct(Punct::Amp) {
                    self.bump(&mut bound);
                    bound.push(self.take(TYPE_OR_VOID, Construct::TypeOrVoid)?);
                }
                parameter.push(Element::Node(Node {
                    kind: NodeKind::TypeBound,
                    children: bound,
                }));
            }
            children.push(Element::Node(Node {
                kind: NodeKind::TypeParameter,
                children: parameter,
            }));
            match self.kind(0) {
                TokenKind::Punct(Punct::Comma) => self.bump(&mut children),
                _ => break,
            }
        }
        self.close_angle(&mut children, "'>' expected")?;
        Ok(Element::Node(Node {
            kind: NodeKind::TypeParameters,
            children,
        }))
    }

    pub(super) fn variable_arity(
        &mut self,
        out: &mut Vec<Element>,
    ) -> Result<Arity, super::ParseError> {
        let without_ellipsis = match self.kind(0) == TokenKind::Punct(Punct::At) {
            true => self.fail("illegal start of type"),
            false => Ok(Arity::Fixed),
        };
        while self.kind(0) == TokenKind::Punct(Punct::At) {
            out.push(self.annotation()?);
        }
        match self.kind(0) {
            TokenKind::Punct(Punct::Ellipsis) => {
                self.bump(out);
                Ok(Arity::Variable(
                    self.token(0).map_or(self.scan.source.len(), |t| t.start),
                ))
            }
            _ => without_ellipsis,
        }
    }

    fn formal_parameters(&mut self) -> Parsed {
        let mut children = Vec::new();
        self.expect(Expected::LParen, &mut children)?;
        while self.kind(0) != TokenKind::Punct(Punct::RParen) {
            let mut parameter = Vec::new();
            self.modifiers(&mut parameter)?;
            parameter.push(self.take(UNRESTRICTED_UNCHECKED_TYPE_OR_VOID, Construct::from)?);
            let (kind, arity) = match (self.kind(0), self.kind(1), self.kind(2)) {
                (TokenKind::Keyword(Keyword::This), _, _) => {
                    self.bump(&mut parameter);
                    (NodeKind::ReceiverParameter, Arity::Fixed)
                }
                (
                    TokenKind::Identifier,
                    TokenKind::Punct(Punct::Dot),
                    TokenKind::Keyword(Keyword::This),
                ) => {
                    self.bump(&mut parameter);
                    self.bump(&mut parameter);
                    self.bump(&mut parameter);
                    (NodeKind::ReceiverParameter, Arity::Fixed)
                }
                _ => {
                    let arity = self.variable_arity(&mut parameter)?;
                    self.expect_identifier(&mut parameter, Self::missing)?;
                    self.dimensions(&mut parameter)?;
                    (NodeKind::FormalParameter, arity)
                }
            };
            children.push(Element::Node(Node {
                kind,
                children: parameter,
            }));
            match (self.kind(0), arity) {
                (TokenKind::Punct(Punct::Comma), Arity::Variable(name)) => {
                    return Err(super::ParseError {
                        offset: name,
                        message: VARARGS_NOT_LAST.to_owned(),
                    });
                }
                (TokenKind::Punct(Punct::Comma), Arity::Fixed) => self.bump(&mut children),
                (_, Arity::Fixed | Arity::Variable(_)) => break,
            }
        }
        self.expect(Expected::RParen, &mut children)?;
        Ok(Element::Node(Node {
            kind: NodeKind::FormalParameters,
            children,
        }))
    }
}
