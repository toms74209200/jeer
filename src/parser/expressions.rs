use super::declarations::{Finality, PatternModifiers};
use super::projection::{Construct, project};
use super::selectors::{REST, TYPE_SELECTORS};
use super::types::{DIMENSIONS, TYPE_ARGUMENTS, UNCHECKED_TYPE};
use super::{Expected, ParseError, Parsed, Parser};
use crate::lexer::token::{Keyword, Punct, TokenKind};
use crate::parser::syntax::{Element, Node, NodeKind};

const CLASS_LITERAL_ANNOTATED: &str = "no annotations are allowed in the type of a class literal";

impl Parser<'_> {
    pub(super) fn type_test_modifiers(&mut self) -> Result<(Finality, Element), ParseError> {
        let (read, modifiers) = self.pattern_modifiers()?;
        match read {
            PatternModifiers::Final | PatternModifiers::Annotated(_, Finality::Final) => {
                Ok((Finality::Final, modifiers))
            }
            PatternModifiers::None | PatternModifiers::Annotated(_, Finality::NotFinal) => {
                Ok((Finality::NotFinal, modifiers))
            }
        }
    }

    pub(super) fn annotation_end(&self, at: usize) -> usize {
        match self.kind(at + 1) {
            TokenKind::Punct(Punct::Dot) => self.annotation_end(at + 2),
            TokenKind::Punct(Punct::LParen) => self
                .scan
                .closing
                .get(self.pos + at + 1)
                .copied()
                .flatten()
                .map_or(self.scan.significant.len() - self.pos, |close| {
                    close - self.pos
                }),
            _ => at,
        }
    }

    pub(super) fn expression_in_statement(&mut self) -> Parsed {
        match self.kind(0) == TokenKind::Identifier {
            true => match self.head_select(1) {
                HeadSelect::Annotated => self.annotated_assignment(),
                HeadSelect::Plain => self.expression(),
            },
            false => self.expression(),
        }
    }

    fn head_select(&self, at: usize) -> HeadSelect {
        match (
            self.kind(at) == TokenKind::Punct(Punct::Dot),
            self.kind(at + 1) == TokenKind::Punct(Punct::At),
            self.kind(at + 1) == TokenKind::Identifier,
        ) {
            (true, true, _) => HeadSelect::Annotated,
            (true, false, true) => self.head_select(at + 2),
            (true, false, false) | (false, _, _) => HeadSelect::Plain,
        }
    }

    pub(super) fn annotated_head(
        &mut self,
        mut children: Vec<Element>,
    ) -> Result<Node, ParseError> {
        match self.head_select(0) {
            HeadSelect::Annotated => {
                self.bump(&mut children);
                children.extend(self.annotations()?);
                self.name(&mut children)?;
                self.annotated_head(children)
            }
            HeadSelect::Plain => Ok(Node {
                kind: NodeKind::ClassType,
                children,
            }),
        }
    }

    pub(super) fn arguments(&mut self) -> Parsed {
        let mut children = Vec::new();
        self.expect(Expected::LParen, &mut children)?;
        match self.kind(0) {
            TokenKind::Punct(Punct::RParen) => {}
            _ => loop {
                children.push(self.expression()?);
                match self.kind(0) {
                    TokenKind::Punct(Punct::Comma) => self.bump(&mut children),
                    _ => break,
                }
            },
        }
        self.expect(Expected::RParen, &mut children)?;
        Ok(Element::Node(Node {
            kind: NodeKind::Arguments,
            children,
        }))
    }

    pub(super) fn primary(&mut self) -> Result<Node, ParseError> {
        let mut children = Vec::new();
        let base = match self.head()? {
            Some(term) => return Ok(term),
            None => match self.kind(0) {
                TokenKind::Punct(Punct::At) => {
                    let first = self.fail("illegal start of expression");
                    let annotations = std::iter::from_fn(|| {
                        (self.kind(0) == TokenKind::Punct(Punct::At)).then(|| self.annotation())
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                    match self.operand()? {
                        Element::Node(Node {
                            kind: NodeKind::MethodReference,
                            children,
                        }) => Node {
                            kind: NodeKind::MethodReference,
                            children: Self::annotated_reference(&children, &annotations),
                        },
                        Element::Node(Node {
                            kind: NodeKind::ClassLiteral,
                            ..
                        }) => {
                            return self.fail(CLASS_LITERAL_ANNOTATED);
                        }
                        Element::Node(Node {
                            kind: NodeKind::FieldAccess,
                            ..
                        }) => return self.fail("illegal start of expression"),
                        Element::Token(_)
                        | Element::Node(Node {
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
                                | NodeKind::Name
                                | NodeKind::MethodCall
                                | NodeKind::Arguments
                                | NodeKind::NewClass
                                | NodeKind::NewArray
                                | NodeKind::ArrayInitializer
                                | NodeKind::ArrayAccess
                                | NodeKind::Unary
                                | NodeKind::Postfix
                                | NodeKind::Binary
                                | NodeKind::InstanceOf
                                | NodeKind::Conditional
                                | NodeKind::Assignment
                                | NodeKind::Lambda
                                | NodeKind::LambdaParameters
                                | NodeKind::Cast
                                | NodeKind::Parenthesized
                                | NodeKind::This
                                | NodeKind::Super
                                | NodeKind::SwitchExpr
                                | NodeKind::TypePattern
                                | NodeKind::RecordPattern
                                | NodeKind::MatchAllPattern,
                            ..
                        }) => return first,
                    }
                }
                TokenKind::Keyword(Keyword::Switch) => {
                    self.bump(&mut children);
                    self.expect(Expected::LParen, &mut children)?;
                    children.push(self.expression()?);
                    self.expect(Expected::RParen, &mut children)?;
                    children.push(self.switch_block(Self::expression_rule)?);
                    Node {
                        kind: NodeKind::SwitchExpr,
                        children,
                    }
                }
                TokenKind::Keyword(Keyword::Void) => match self.kind(1) {
                    TokenKind::Punct(Punct::Dot) => {
                        self.bump(&mut children);
                        let void = Node {
                            kind: NodeKind::VoidType,
                            children,
                        };
                        return self.select(void, TYPE_SELECTORS);
                    }
                    _ => return self.fail("illegal start of expression"),
                },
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
                    let ty = self.expression_type()?;
                    match self.kind(0) {
                        TokenKind::Punct(Punct::Dot | Punct::ColonColon) => {
                            return self.select(ty, TYPE_SELECTORS);
                        }
                        _ => return self.fail("'.class' expected"),
                    }
                }
                TokenKind::Keyword(Keyword::Underscore) => {
                    return self.fail("underscore not allowed here");
                }
                TokenKind::Keyword(Keyword::Assert) => return self.fail(super::ASSERT_KEYWORD),
                TokenKind::Keyword(Keyword::Enum) => return self.fail(super::ENUM_KEYWORD),
                TokenKind::Identifier => {
                    let end = self.name_end(0);
                    let read = match (self.kind(end), self.kind(end + 1)) {
                        (TokenKind::Punct(Punct::Lt), _) => match self.member_ref(end, 0) {
                            MemberRef::Type(illegal) => NameRead::MemberRef(illegal),
                            MemberRef::Expression => NameRead::Name,
                        },
                        (TokenKind::Punct(Punct::Dot), TokenKind::Punct(Punct::At)) => {
                            NameRead::Name
                        }
                        (bracket, closing) => match self.probe(|p| {
                            p.read(UNCHECKED_TYPE)?;
                            Ok((p.kind(0), p.kind(1)))
                        }) {
                            Ok((TokenKind::Punct(Punct::ColonColon | Punct::At), _))
                            | Ok((
                                TokenKind::Punct(Punct::Dot),
                                TokenKind::Keyword(Keyword::Class),
                            )) => NameRead::ExpressionType,
                            _ => match (bracket, closing) {
                                (
                                    TokenKind::Punct(Punct::LBracket),
                                    TokenKind::Punct(Punct::RBracket),
                                ) => NameRead::ArrayType,
                                _ => NameRead::Name,
                            },
                        },
                    };
                    match read {
                        NameRead::MemberRef(illegal) => {
                            let ty = self.member_ref_type(illegal)?;
                            return self.select(ty, TYPE_SELECTORS);
                        }
                        NameRead::ExpressionType => {
                            let ty = self.expression_type()?;
                            return self.select(ty, TYPE_SELECTORS);
                        }
                        NameRead::ArrayType => {
                            self.read(UNCHECKED_TYPE)?;
                            return match self.kind(0) {
                                TokenKind::Punct(Punct::Dot) => {
                                    self.bump(&mut children);
                                    self.missing("class expected")
                                }
                                _ => self.fail("'.class' expected"),
                            };
                        }
                        NameRead::Name => return self.named(),
                    }
                }
                _ => return self.fail("illegal start of expression"),
            },
        };
        self.select(base, REST)
    }

    fn annotated_reference(reference: &[Element], annotations: &[Element]) -> Vec<Element> {
        match reference {
            [
                Element::Node(
                    ty @ Node {
                        kind: NodeKind::ClassType | NodeKind::PrimitiveType,
                        ..
                    },
                ),
                rest @ ..,
            ] => std::iter::once(Element::Node(Node {
                kind: ty.kind,
                children: annotations
                    .iter()
                    .chain(ty.children.iter())
                    .cloned()
                    .collect(),
            }))
            .chain(rest.iter().cloned())
            .collect(),
            [
                Element::Node(Node {
                    kind: NodeKind::ArrayType,
                    children,
                }),
                rest @ ..,
            ] => std::iter::once(Element::Node(Node {
                kind: NodeKind::ArrayType,
                children: Self::annotated_reference(children, annotations),
            }))
            .chain(rest.iter().cloned())
            .collect(),
            []
            | [Element::Token(_), ..]
            | [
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
                        | NodeKind::Name
                        | NodeKind::FieldAccess
                        | NodeKind::MethodCall
                        | NodeKind::Arguments
                        | NodeKind::NewClass
                        | NodeKind::NewArray
                        | NodeKind::ArrayInitializer
                        | NodeKind::ArrayAccess
                        | NodeKind::Unary
                        | NodeKind::Postfix
                        | NodeKind::Binary
                        | NodeKind::InstanceOf
                        | NodeKind::Conditional
                        | NodeKind::Assignment
                        | NodeKind::Lambda
                        | NodeKind::LambdaParameters
                        | NodeKind::MethodReference
                        | NodeKind::Cast
                        | NodeKind::Parenthesized
                        | NodeKind::ClassLiteral
                        | NodeKind::This
                        | NodeKind::Super
                        | NodeKind::SwitchExpr
                        | NodeKind::TypePattern
                        | NodeKind::RecordPattern
                        | NodeKind::MatchAllPattern,
                    ..
                }),
                ..,
            ] => annotations
                .iter()
                .chain(reference.iter())
                .cloned()
                .collect(),
        }
    }

    fn name_end(&self, at: usize) -> usize {
        match (self.kind(at + 1), self.kind(at + 2)) {
            (
                TokenKind::Punct(Punct::Dot),
                TokenKind::Identifier | TokenKind::Keyword(Keyword::Underscore),
            ) => self.name_end(at + 2),
            _ => at + 1,
        }
    }

    fn member_ref(&self, at: usize, depth: isize) -> MemberRef {
        match self.kind(at) {
            TokenKind::Identifier
            | TokenKind::Keyword(
                Keyword::Underscore
                | Keyword::Extends
                | Keyword::Super
                | Keyword::Byte
                | Keyword::Short
                | Keyword::Int
                | Keyword::Long
                | Keyword::Float
                | Keyword::Double
                | Keyword::Boolean
                | Keyword::Char,
            )
            | TokenKind::Punct(
                Punct::Question
                | Punct::Dot
                | Punct::RBracket
                | Punct::LBracket
                | Punct::Comma
                | Punct::At,
            ) => self.member_ref(at + 1, depth),
            TokenKind::Punct(Punct::LParen) => match self.annotation_values_end(at, 0) {
                Some(close) => self.member_ref(close + 1, depth),
                None => MemberRef::Expression,
            },
            TokenKind::Punct(Punct::Lt) => self.member_ref(at + 1, depth + 1),
            TokenKind::Punct(Punct::Gt) => self.member_ref_close(at, depth - 1),
            TokenKind::Punct(Punct::GtGt) => self.member_ref_close(at, depth - 2),
            TokenKind::Punct(Punct::GtGtGt) => self.member_ref_close(at, depth - 3),
            _ => MemberRef::Expression,
        }
    }

    fn member_ref_close(&self, at: usize, depth: isize) -> MemberRef {
        match (depth, self.kind(at + 1)) {
            (0, TokenKind::Punct(Punct::Dot)) => MemberRef::Type("illegal start of type"),
            (0, TokenKind::Punct(Punct::LBracket | Punct::ColonColon)) => {
                MemberRef::Type("illegal start of expression")
            }
            (0, _) => MemberRef::Expression,
            _ => self.member_ref(at + 1, depth),
        }
    }

    fn annotation_values_end(&self, at: usize, nesting: usize) -> Option<usize> {
        match (self.kind(at), nesting) {
            (TokenKind::Eof, _) => None,
            (TokenKind::Punct(Punct::LParen), _) => self.annotation_values_end(at + 1, nesting + 1),
            (TokenKind::Punct(Punct::RParen), 1) => Some(at),
            (TokenKind::Punct(Punct::RParen), _) => {
                self.annotation_values_end(at + 1, nesting.saturating_sub(1))
            }
            _ => self.annotation_values_end(at + 1, nesting),
        }
    }

    fn member_ref_type(&mut self, illegal: &str) -> Result<Node, ParseError> {
        let mut children = Vec::new();
        self.name(&mut children)?;
        while self.kind(0) == TokenKind::Punct(Punct::Dot) {
            self.bump(&mut children);
            self.name(&mut children)?;
        }
        children.extend(self.take_if(TYPE_ARGUMENTS, Construct::TypeArguments)?);
        while self.kind(0) == TokenKind::Punct(Punct::Dot) {
            self.bump(&mut children);
            self.name(&mut children)?;
            children.extend(self.take_if(TYPE_ARGUMENTS, Construct::TypeArguments)?);
        }
        let class = Node {
            kind: NodeKind::ClassType,
            children,
        };
        let ty = match self.read(DIMENSIONS)? {
            dimensions if dimensions.is_empty() => class,
            dimensions => Node {
                kind: NodeKind::ArrayType,
                children: std::iter::once(Element::Node(class))
                    .chain(dimensions.into_iter().map(|dimension| {
                        Element::Node(self.weave(project(Construct::Dimension(dimension))))
                    }))
                    .collect(),
            },
        };
        let bracket = self.probe(|p| {
            p.annotations()?;
            Ok(p.kind(0))
        })?;
        match (self.kind(0), bracket) {
            (TokenKind::Punct(Punct::ColonColon), _) => Ok(ty),
            (_, TokenKind::Punct(Punct::LBracket)) => {
                let mut ignored = self.annotations()?;
                self.bump(&mut ignored);
                self.missing("']' expected")
            }
            _ => self.fail(illegal),
        }
    }

    fn expression_type(&mut self) -> Result<Node, ParseError> {
        let typed = self.read(UNCHECKED_TYPE)?;
        let annotation = typed
            .dimensions
            .iter()
            .find_map(|dimension| dimension.annotations.first())
            .map(|annotation| self.scan.tokens[annotation.start]);
        let ty = self.weave(project(Construct::Type(typed)));
        self.probe(|p| {
            while p.kind(0) == TokenKind::Punct(Punct::At) {
                p.annotation()?;
            }
            Ok(())
        })?;
        match (self.kind(0), self.kind(1), annotation) {
            (TokenKind::Punct(Punct::At), _, _) => self.fail("illegal start of expression"),
            (TokenKind::Punct(Punct::Dot), TokenKind::Keyword(Keyword::Class), Some(at)) => {
                Err(ParseError {
                    offset: at.start,
                    message: CLASS_LITERAL_ANNOTATED.to_owned(),
                })
            }
            _ => Ok(ty),
        }
    }
}

enum NameRead {
    MemberRef(&'static str),
    ExpressionType,
    ArrayType,
    Name,
}

enum HeadSelect {
    Annotated,
    Plain,
}

enum MemberRef {
    Type(&'static str),
    Expression,
}
