use super::creators::ARRAY_INITIALIZER;
use super::projection::{Construct, Tree};
use super::type_declarations::{TypeDeclarationGrammar, TypeParametersGrammar};
use super::types::{
    DeclaratorShape, Dimensions, NameKind, THROWN_TYPE, TypeName, TypeOrVoid, UNRESTRICTED_TYPE,
    UNRESTRICTED_UNCHECKED_TYPE_OR_VOID, shape,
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

enum Starts {
    Type,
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
        let starts = self.probe(|p| {
            p.modifiers(&mut Vec::new())?;
            Ok(match (p.kind(0), p.text(0), p.kind(1)) {
                (
                    TokenKind::Keyword(Keyword::Class | Keyword::Interface | Keyword::Enum)
                    | TokenKind::Punct(Punct::At),
                    _,
                    _,
                )
                | (TokenKind::Identifier, "record", TokenKind::Identifier) => Starts::Type,
                (_, _, _) => Starts::Other,
            })
        })?;
        if let Starts::Type = starts {
            let declaration = self.read(TypeDeclarationGrammar)?;
            return Ok(Element::Node(self.weave(Tree::from(declaration))));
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
        if let Some(parameters) = self.read(TypeParametersGrammar)? {
            children.push(Element::Node(self.weave(Tree::from(parameters))));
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
