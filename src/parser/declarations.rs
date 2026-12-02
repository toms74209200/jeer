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

pub(super) enum Modified {
    No,
    Yes(Vec<Flag>),
}

pub(super) enum PatternModifiers {
    None,
    Final,
    Annotated(usize, Finality),
}

pub(super) enum Finality {
    Final,
    NotFinal,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Flag {
    Keyword(Keyword),
    Sealed,
    NonSealed,
    Enum,
    Interface,
    Annotation(usize),
}

const JAVAC_FLAG_ORDER: [(Flag, &str); 16] = [
    (Flag::Keyword(Keyword::Public), "public"),
    (Flag::Keyword(Keyword::Private), "private"),
    (Flag::Keyword(Keyword::Protected), "protected"),
    (Flag::Keyword(Keyword::Static), "static"),
    (Flag::Keyword(Keyword::Final), "final"),
    (Flag::Keyword(Keyword::Synchronized), "synchronized"),
    (Flag::Keyword(Keyword::Volatile), "volatile"),
    (Flag::Keyword(Keyword::Transient), "transient"),
    (Flag::Keyword(Keyword::Native), "native"),
    (Flag::Interface, "interface"),
    (Flag::Keyword(Keyword::Abstract), "abstract"),
    (Flag::Keyword(Keyword::Strictfp), "strictfp"),
    (Flag::Enum, "enum"),
    (Flag::Keyword(Keyword::Default), "default"),
    (Flag::Sealed, "sealed"),
    (Flag::NonSealed, "non-sealed"),
];

impl Parser<'_> {
    pub(super) fn modifiers(
        &mut self,
        out: &mut Vec<Element>,
    ) -> Result<Modified, super::ParseError> {
        let (modified, node) = self.modifiers_node()?;
        out.push(node);
        Ok(modified)
    }

    pub(super) fn modifiers_node(&mut self) -> Result<(Modified, Element), super::ParseError> {
        let mut children = Vec::new();
        let flags = self.modifier_run(Vec::new(), &mut children)?;
        let modified = match children.is_empty() {
            true => Modified::No,
            false => Modified::Yes(flags),
        };
        Ok((
            modified,
            Element::Node(Node {
                kind: NodeKind::Modifiers,
                children,
            }),
        ))
    }

    pub(super) fn pattern_modifiers(
        &mut self,
    ) -> Result<(PatternModifiers, Element), super::ParseError> {
        let (modified, node) = self.modifiers_node()?;
        let read = match modified {
            Modified::No => Vec::new(),
            Modified::Yes(flags) => flags,
        };
        let marked = match self.kind(0) {
            TokenKind::Keyword(Keyword::Enum) => vec![Flag::Enum],
            TokenKind::Keyword(Keyword::Interface) => vec![Flag::Interface],
            _ => Vec::new(),
        };
        let flags = [read, marked].concat();
        let final_flag = Flag::Keyword(Keyword::Final);
        let annotation = flags.iter().find_map(|flag| match flag {
            Flag::Annotation(offset) => Some(*offset),
            Flag::Keyword(_) | Flag::Sealed | Flag::NonSealed | Flag::Enum | Flag::Interface => {
                None
            }
        });
        match (
            JAVAC_FLAG_ORDER
                .iter()
                .find(|(flag, _)| *flag != final_flag && flags.contains(flag)),
            annotation,
            flags.contains(&final_flag),
        ) {
            (Some((_, name)), _, _) => self.fail(&format!("modifier {name} not allowed here")),
            (None, Some(offset), true) => {
                Ok((PatternModifiers::Annotated(offset, Finality::Final), node))
            }
            (None, Some(offset), false) => Ok((
                PatternModifiers::Annotated(offset, Finality::NotFinal),
                node,
            )),
            (None, None, true) => Ok((PatternModifiers::Final, node)),
            (None, None, false) => Ok((PatternModifiers::None, node)),
        }
    }

    pub(super) fn sealed_modifier(&self) -> Option<(usize, Flag)> {
        match (
            self.kind(0),
            self.text(0),
            self.token(0),
            self.token(1),
            self.token(2),
        ) {
            (TokenKind::Identifier, "sealed", _, _, _) => Some((1, Flag::Sealed)),
            (TokenKind::Identifier, "non", Some(non), Some(minus), Some(sealed))
                if non.end == minus.start
                    && minus.end == sealed.start
                    && self.text(1) == "-"
                    && self.text(2) == "sealed" =>
            {
                Some((3, Flag::NonSealed))
            }
            _ => None,
        }
    }

    fn modifier_run(
        &mut self,
        seen: Vec<Flag>,
        children: &mut Vec<Element>,
    ) -> Result<Vec<Flag>, super::ParseError> {
        let continues_declaration = |next: TokenKind, text: &str| {
            matches!(
                next,
                TokenKind::Keyword(
                    Keyword::Class
                        | Keyword::Interface
                        | Keyword::Abstract
                        | Keyword::Final
                        | Keyword::Static
                        | Keyword::Strictfp
                        | Keyword::Public
                        | Keyword::Protected
                        | Keyword::Private
                ) | TokenKind::Punct(Punct::At)
            ) || (next == TokenKind::Identifier && matches!(text, "sealed" | "non" | "record"))
        };
        let (flag, length) = match (self.kind(0), self.kind(1)) {
            (TokenKind::Punct(Punct::At), TokenKind::Keyword(Keyword::Interface)) => {
                return Ok(seen);
            }
            (TokenKind::Punct(Punct::At), _) => {
                let at =
                    Flag::Annotation(self.token(0).map_or(self.scan.source.len(), |t| t.start));
                children.push(self.annotation()?);
                return self.modifier_run([seen, vec![at]].concat(), children);
            }
            (
                TokenKind::Keyword(
                    keyword @ (Keyword::Public
                    | Keyword::Protected
                    | Keyword::Private
                    | Keyword::Static
                    | Keyword::Abstract
                    | Keyword::Final
                    | Keyword::Native
                    | Keyword::Synchronized
                    | Keyword::Transient
                    | Keyword::Volatile
                    | Keyword::Strictfp),
                ),
                _,
            ) => (Flag::Keyword(keyword), 1),
            (TokenKind::Keyword(Keyword::Default), next)
                if !matches!(next, TokenKind::Punct(Punct::Colon | Punct::Arrow)) =>
            {
                (Flag::Keyword(Keyword::Default), 1)
            }
            (TokenKind::Identifier, _) => match self.sealed_modifier() {
                Some((length, flag))
                    if continues_declaration(self.kind(length), self.text(length)) =>
                {
                    (flag, length)
                }
                _ => return Ok(seen),
            },
            _ => return Ok(seen),
        };
        match seen.contains(&flag) {
            true => self.fail("repeated modifier"),
            false => {
                for _ in 0..length {
                    self.bump(children);
                }
                self.modifier_run([seen, vec![flag]].concat(), children)
            }
        }
    }

    pub(super) fn annotation(&mut self) -> Parsed {
        let mut children = Vec::new();
        self.bump(&mut children);
        children.push(self.qualified_name(NodeKind::QualifiedName)?);
        if self.kind(0) == TokenKind::Punct(Punct::LParen) {
            let mut arguments = Vec::new();
            self.bump(&mut arguments);
            while self.kind(0) != TokenKind::Punct(Punct::RParen) {
                match (self.kind(0), self.kind(1)) {
                    (TokenKind::Identifier, TokenKind::Punct(Punct::Assign)) => {
                        let mut pair = Vec::new();
                        self.bump(&mut pair);
                        self.bump(&mut pair);
                        pair.push(self.element_value()?);
                        arguments.push(Element::Node(Node {
                            kind: NodeKind::ElementValuePair,
                            children: pair,
                        }));
                    }
                    _ => arguments.push(self.element_value()?),
                }
                match self.kind(0) {
                    TokenKind::Punct(Punct::Comma) => self.bump(&mut arguments),
                    _ => break,
                }
            }
            self.expect(Expected::RParen, &mut arguments)?;
            children.push(Element::Node(Node {
                kind: NodeKind::AnnotationArguments,
                children: arguments,
            }));
        }
        Ok(Element::Node(Node {
            kind: NodeKind::Annotation,
            children,
        }))
    }

    pub(super) fn element_value(&mut self) -> Parsed {
        match self.kind(0) {
            TokenKind::Punct(Punct::At) => self.annotation(),
            TokenKind::Punct(Punct::LBrace) => {
                let mut children = Vec::new();
                self.bump(&mut children);
                loop {
                    match self.kind(0) {
                        TokenKind::Punct(Punct::RBrace) => break,
                        TokenKind::Punct(Punct::Comma) => self.bump(&mut children),
                        _ => children.push(self.element_value()?),
                    }
                }
                self.bump(&mut children);
                Ok(Element::Node(Node {
                    kind: NodeKind::ElementValueArray,
                    children,
                }))
            }
            _ => self.conditional(),
        }
    }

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
