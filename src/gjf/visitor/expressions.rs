use super::super::builder::{Op, Unformatted};
use super::super::doc::{BreakMode, Indent};
use super::super::output::BlankLine;
use super::declarations::{Declaration, NODE, field_annotation_direction};
use super::primaries::{Class, Ended, Innermost, Parameterized, Primary};
use super::selectors::{Enclosed, Referenced};
use super::statements::Collapse;
use super::{
    BREAK, CLOSE, Direction, FILL, FILL_SPACE, FORCED, MINUS_TWO, OPEN_PLUS_FOUR, OPEN_PLUS_TWO,
    OPEN_ZERO, PLUS_FOUR, PLUS_TWO, SPACE, SPACE_BREAK, Visitor, ZERO,
};
use crate::lexer::token::{Punct, Token, TokenKind};
use crate::parser::creators::{ArrayInitializer, Created, Creator, Elements, Inner, Instance};
use crate::parser::declarations::Initializer;
use crate::parser::lambdas::{Body, Parameters};
use crate::parser::names::{BasicTerm, Read};
use crate::parser::operators::{Assigned, Conditioned, Operand, Operation};
use crate::parser::selectors::{
    self, Dotted, End, Head as Started, Qualident, Qualified, Rest, Select, SuperSuffix,
};
use crate::parser::syntax::{Element, Node, NodeKind};
use crate::parser::types::{ArgumentType, TypeArguments};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Literal {
    Int,
    Long,
    Float,
    Double,
    Boolean,
    Char,
    String,
    Null,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExpressionKind {
    Literal(Literal),
    Identifier,
    MemberSelect,
    NewArray,
    Operator(NodeKind, TokenKind),
    Other(NodeKind),
}

#[derive(Clone, Copy)]
pub(super) enum Items {
    Short,
    Long,
}

pub(super) struct Braced<'a> {
    pub(super) open: &'a Token,
    pub(super) commas: Vec<&'a Token>,
    pub(super) close: &'a Token,
    pub(super) expressions: Vec<&'a Node>,
    pub(super) trailing_comma: bool,
}

pub(super) enum Table {
    Rows(usize),
    No,
}

struct Cell {
    column: usize,
    length: usize,
    kind: ExpressionKind,
}

pub(super) enum Argued<'n> {
    Node(&'n Node),
    Typed(&'n selectors::Call, &'n Node),
}

pub(super) enum TypeArgued<'n> {
    Node(&'n Node),
    Typed(&'n TypeArguments<ArgumentType>, &'n Node),
}

pub(super) struct Call<'n> {
    pub(super) type_arguments: Option<TypeArgued<'n>>,
    pub(super) arguments: Argued<'n>,
}

#[derive(Clone, Copy)]
pub(super) enum Indexed<'n> {
    Node(&'n Node),
    Typed(&'n Assigned, &'n Node),
}

pub(super) struct Index<'n> {
    pub(super) open: &'n Token,
    pub(super) index: Indexed<'n>,
    pub(super) close: &'n Token,
}

pub(super) struct Link<'n> {
    pub(super) dot: Option<&'n Token>,
    pub(super) name: &'n Token,
    pub(super) call: Option<Call<'n>>,
    pub(super) indices: Vec<Index<'n>>,
    pub(super) end: usize,
}

pub(super) type Segment<'n> = (Option<&'n Token>, &'n Token, Option<&'n Node>);

pub(super) enum Head<'n> {
    Node(&'n Node, Vec<Index<'n>>),
    Type(Vec<Segment<'n>>),
    Declared(Innermost<'n>),
    Parameterized(Parameterized<'n>),
    Primary(Primary<'n>, &'n Node, Vec<Index<'n>>),
    Reference(Referenced<'n>, &'n Node, Vec<Index<'n>>),
    Enclosed(Enclosed<'n>, &'n Node, Vec<Index<'n>>),
}

struct Listed<'n> {
    open: &'n Token,
    items: Vec<Indexed<'n>>,
    commas: Vec<&'n Token>,
    close: &'n Token,
}

fn listed<'n>(arguments: &Argued<'n>) -> Result<Listed<'n>, Unformatted> {
    match *arguments {
        Argued::Node(node) => {
            let tokens: Vec<&'n Token> = node
                .children
                .iter()
                .filter_map(|child| match child {
                    Element::Token(token) => Some(token),
                    Element::Node(_) => None,
                })
                .collect();
            let (open, after) = tokens.split_first().ok_or(Unformatted::Deferred)?;
            let (close, commas) = after.split_last().ok_or(Unformatted::Deferred)?;
            Ok(Listed {
                open,
                items: node
                    .children
                    .iter()
                    .filter_map(NODE)
                    .map(Indexed::Node)
                    .collect(),
                commas: commas.to_vec(),
                close,
            })
        }
        Argued::Typed(call, node) => {
            let listed: Vec<(Option<&'n Token>, &'n Assigned)> = call
                .listed
                .iter()
                .flat_map(|(first, rest)| {
                    std::iter::once((None, first.as_ref())).chain(
                        rest.iter()
                            .map(|(comma, argument)| (Some(&comma.token), argument)),
                    )
                })
                .collect();
            let (items, unpaired) = node.children.iter().filter_map(NODE).try_fold(
                (Vec::new(), listed.as_slice()),
                |(items, unpaired), expression| match unpaired {
                    [(_, argument), rest @ ..] => Ok((
                        items
                            .into_iter()
                            .chain(std::iter::once(Indexed::Typed(argument, expression)))
                            .collect::<Vec<Indexed<'n>>>(),
                        rest,
                    )),
                    [] => Err(Unformatted::Deferred),
                },
            )?;
            match unpaired {
                [] => Ok(Listed {
                    open: &call.open.token,
                    items,
                    commas: listed.iter().filter_map(|(comma, _)| *comma).collect(),
                    close: &call.close.token,
                }),
                [_, ..] => Err(Unformatted::Deferred),
            }
        }
    }
}

enum Bodied {
    Block,
    Expression,
}

enum Lone<'n> {
    Lambda(&'n Node, Bodied),
    Other,
}

fn lone<'n>(items: &[Indexed<'n>]) -> Lone<'n> {
    match items {
        [Indexed::Node(only)] => match (only.kind, only.children.last()) {
            (
                NodeKind::Lambda,
                Some(Element::Node(Node {
                    kind: NodeKind::Block,
                    ..
                })),
            ) => Lone::Lambda(only, Bodied::Block),
            (NodeKind::Lambda, _) => Lone::Lambda(only, Bodied::Expression),
            (_, _) => Lone::Other,
        },
        [
            Indexed::Typed(
                Assigned {
                    target:
                        Conditioned {
                            condition: Operation::Operand(Operand::Lambda(lambda, rest)),
                            branches: None,
                        },
                    value: None,
                },
                only,
            ),
        ] => match (&lambda.body, rest.as_slice()) {
            (Body::Block(_), []) => Lone::Lambda(only, Bodied::Block),
            (Body::Expression(_), []) => Lone::Lambda(only, Bodied::Expression),
            (Body::Block(_) | Body::Expression(_), [_, ..]) => Lone::Other,
        },
        _ => Lone::Other,
    }
}

enum Hugged<'n> {
    Lambda(&'n Node, Indent),
    Not,
}

enum Concatenation<'n> {
    Strings(Vec<&'n Token>),
    Other,
}

fn concatenation<'n>(expressed: &Indexed<'n>) -> Concatenation<'n> {
    match *expressed {
        Indexed::Node(node) => node_concatenation(node),
        Indexed::Typed(
            Assigned {
                target:
                    Conditioned {
                        condition,
                        branches: None,
                    },
                value: None,
            },
            _,
        ) => typed_concatenation(condition),
        Indexed::Typed(..) => Concatenation::Other,
    }
}

fn joined<'n>(left: Concatenation<'n>, right: Concatenation<'n>) -> Concatenation<'n> {
    match (left, right) {
        (Concatenation::Strings(left), Concatenation::Strings(right)) => {
            Concatenation::Strings(left.into_iter().chain(right).collect())
        }
        (Concatenation::Other, _) | (_, Concatenation::Other) => Concatenation::Other,
    }
}

fn typed_concatenation(operation: &Operation) -> Concatenation<'_> {
    match operation {
        Operation::Binary(left, operator, .., right)
            if operator.token.kind == TokenKind::Punct(Punct::Plus) =>
        {
            joined(typed_concatenation(left), typed_concatenation(right))
        }
        Operation::Operand(Operand::Headed(head, rest)) => match (head.as_ref(), rest.as_slice()) {
            (Started::Literal(literal), [])
                if matches!(
                    literal.token.kind,
                    TokenKind::StringLiteral | TokenKind::TextBlock
                ) =>
            {
                Concatenation::Strings(vec![&literal.token])
            }
            (
                Started::Literal(_)
                | Started::Negative(..)
                | Started::This(..)
                | Started::Super(..)
                | Started::Created(_)
                | Started::Invocation { .. }
                | Started::Switch(_),
                _,
            ) => Concatenation::Other,
        },
        Operation::Operand(_) | Operation::Binary(..) | Operation::TypeTest(..) => {
            Concatenation::Other
        }
    }
}

fn operation_start(operation: &Operation) -> &Token {
    match operation {
        Operation::Operand(operand) => operand_start(operand),
        Operation::Binary(left, ..) | Operation::TypeTest(left, ..) => operation_start(left),
    }
}

fn operand_start(operand: &Operand) -> &Token {
    match operand {
        Operand::Lambda(lambda, _) => match &lambda.parameters {
            Parameters::Single(name) => &name.token,
            Parameters::Implicit(enclosed) => &enclosed.open.token,
            Parameters::Explicit(enclosed) => &enclosed.open.token,
        },
        Operand::Cast(cast) => &cast.open.token,
        Operand::Named(named) => &named.name.token,
        Operand::Basic(term) => match term.as_ref() {
            BasicTerm::Primitive { keyword, .. } | BasicTerm::Void { keyword, .. } => {
                &keyword.token
            }
        },
        Operand::Parenthesized(parenthesized, _) => &parenthesized.open.token,
        Operand::Headed(head, _) => match head.as_ref() {
            Started::Literal(literal) => &literal.token,
            Started::Negative(first, _) | Started::This(first, _) | Started::Super(first, _) => {
                &first.token
            }
            Started::Created(creator) => &creator.new.token,
            Started::Invocation { arguments, .. } => &arguments.open.token,
            Started::Switch(switch) => &switch.keyword.token,
        },
        Operand::Annotated(annotations, operand, ..) => annotations
            .first()
            .map_or_else(|| operand_start(operand), |annotation| &annotation.at.token),
        Operand::AnnotatedName(name) => &name.name.token,
        Operand::Prefix(operator, _) => &operator.token,
        Operand::Postfix(operand, _) => operand_start(operand),
    }
}

fn row_length(assigned: &Assigned) -> usize {
    match assigned {
        Assigned {
            target:
                Conditioned {
                    condition: Operation::Operand(Operand::Headed(head, rest)),
                    branches: None,
                },
            value: None,
        } => match (head.as_ref(), rest.as_slice()) {
            (Started::Created(creator), []) => match &creator.created {
                Created::Initialized { initializer, .. } => initializer_length(initializer),
                Created::Class(_) | Created::Sized { .. } => 1,
            },
            (_, _) => 1,
        },
        _ => 1,
    }
}

fn node_length(node: &Node) -> usize {
    match node.kind {
        NodeKind::ArrayInitializer | NodeKind::ElementValueArray => {
            node.children.iter().filter_map(NODE).map(node_length).sum()
        }
        NodeKind::NewArray => node
            .children
            .iter()
            .filter_map(NODE)
            .find(|child| child.kind == NodeKind::ArrayInitializer)
            .map_or(1, node_length),
        _ => 1,
    }
}

fn initializer_length(initializer: &ArrayInitializer) -> usize {
    match &initializer.elements {
        Elements::Empty | Elements::Comma(_) => 0,
        Elements::Listed { first, rest, .. } => std::iter::once(first.as_ref())
            .chain(rest.iter().map(|(_, element)| element))
            .map(|element| match element {
                Initializer::Array(nested) => initializer_length(nested),
                Initializer::Expression(expression) => row_length(expression),
            })
            .sum(),
    }
}

fn parallel_kind(source: &str, assigned: &Assigned) -> ExpressionKind {
    match assigned {
        Assigned {
            value: Some((operator, _)),
            ..
        } => ExpressionKind::Operator(NodeKind::Assignment, operator.token.kind),
        Assigned {
            target: Conditioned {
                branches: Some(_), ..
            },
            value: None,
        } => ExpressionKind::Other(NodeKind::Conditional),
        Assigned {
            target:
                Conditioned {
                    condition: Operation::Operand(operand),
                    branches: None,
                },
            value: None,
        } => operand_kind(
            source,
            match operand {
                Operand::Prefix(_, unary) | Operand::Postfix(unary, _) => unary,
                operand => operand,
            },
        ),
        Assigned {
            target:
                Conditioned {
                    condition: Operation::Binary(_, operator, ..),
                    branches: None,
                },
            value: None,
        } => ExpressionKind::Operator(NodeKind::Binary, operator.token.kind),
        Assigned {
            target:
                Conditioned {
                    condition: Operation::TypeTest(..),
                    branches: None,
                },
            value: None,
        } => ExpressionKind::Other(NodeKind::InstanceOf),
    }
}

fn operand_kind(source: &str, operand: &Operand) -> ExpressionKind {
    let (rest, base): (&[Rest], ExpressionKind) = match operand {
        Operand::Lambda(_, rest) => (rest, ExpressionKind::Other(NodeKind::Lambda)),
        Operand::Cast(_) => (&[], ExpressionKind::Other(NodeKind::Cast)),
        Operand::Named(named) => (
            &named.rest,
            match &named.read {
                Read::Qualified(qualident) => qualident_kind(qualident),
                Read::ClassLiteral { .. } | Read::Typed { .. } | Read::Referenced { .. } => {
                    ExpressionKind::MemberSelect
                }
            },
        ),
        Operand::Basic(term) => match term.as_ref() {
            BasicTerm::Primitive { rest, .. } | BasicTerm::Void { rest, .. } => {
                (rest, ExpressionKind::MemberSelect)
            }
        },
        Operand::Parenthesized(_, rest) => (rest, ExpressionKind::Other(NodeKind::Parenthesized)),
        Operand::Headed(head, rest) => (rest, head_kind(source, head)),
        Operand::Annotated(_, operand, ..) => (&[], operand_kind(source, operand)),
        Operand::AnnotatedName(name) => (&name.rest, qualident_kind(&name.qualident)),
        Operand::Prefix(operator, _) => (
            &[],
            ExpressionKind::Operator(NodeKind::Unary, operator.token.kind),
        ),
        Operand::Postfix(_, operator) => (
            &[],
            ExpressionKind::Operator(NodeKind::Postfix, operator.token.kind),
        ),
    };
    match rest.last() {
        Some(Rest::Index(_)) => ExpressionKind::Other(NodeKind::ArrayAccess),
        Some(Rest::Reference(_)) => ExpressionKind::Other(NodeKind::MethodReference),
        Some(Rest::Dotted(_, Dotted::Super(..))) => ExpressionKind::Other(NodeKind::MethodCall),
        Some(Rest::Dotted(_, Dotted::Created(_))) => ExpressionKind::Other(NodeKind::NewClass),
        Some(Rest::Dotted(_, Dotted::Select(select))) => select_kind(select),
        None => base,
    }
}

fn head_kind(source: &str, head: &Started) -> ExpressionKind {
    match head {
        Started::Literal(value) => ExpressionKind::Literal(literal(source, &value.token)),
        Started::Negative(_, value) => ExpressionKind::Literal(literal(source, &value.token)),
        Started::This(_, None) => ExpressionKind::Identifier,
        Started::This(_, Some(_)) | Started::Invocation { .. } => {
            ExpressionKind::Other(NodeKind::MethodCall)
        }
        Started::Super(_, suffix) => super_kind(suffix),
        Started::Created(creator) => match creator.created {
            Created::Class(_) => ExpressionKind::Other(NodeKind::NewClass),
            Created::Initialized { .. } | Created::Sized { .. } => ExpressionKind::NewArray,
        },
        Started::Switch(_) => ExpressionKind::Other(NodeKind::SwitchExpr),
    }
}

fn literal(source: &str, token: &Token) -> Literal {
    let last = source[token.start..token.end].chars().last();
    match (token.kind, last) {
        (TokenKind::IntegerLiteral, Some('l' | 'L')) => Literal::Long,
        (TokenKind::IntegerLiteral, _) => Literal::Int,
        (TokenKind::FloatingLiteral, Some('f' | 'F')) => Literal::Float,
        (TokenKind::FloatingLiteral, _) => Literal::Double,
        (TokenKind::True | TokenKind::False, _) => Literal::Boolean,
        (TokenKind::CharLiteral, _) => Literal::Char,
        (TokenKind::StringLiteral | TokenKind::TextBlock, _) => Literal::String,
        (
            TokenKind::Null
            | TokenKind::Whitespace
            | TokenKind::Newline
            | TokenKind::LineComment
            | TokenKind::BlockComment
            | TokenKind::JavadocComment
            | TokenKind::Identifier
            | TokenKind::Keyword(_)
            | TokenKind::Punct(_)
            | TokenKind::Eof,
            _,
        ) => Literal::Null,
    }
}

fn qualident_kind(qualident: &Qualident) -> ExpressionKind {
    match (&qualident.end, qualident.segments.as_slice()) {
        (None, []) => ExpressionKind::Identifier,
        (None, [_, ..]) => ExpressionKind::MemberSelect,
        (Some(End::Call(_)), _) => ExpressionKind::Other(NodeKind::MethodCall),
        (Some(End::Index(_)), _) => ExpressionKind::Other(NodeKind::ArrayAccess),
        (Some(End::Dotted(_, qualified)), _) => match qualified.as_ref() {
            Qualified::Class(_) | Qualified::This(_) => ExpressionKind::MemberSelect,
            Qualified::Super(_, suffix) => super_kind(suffix),
            Qualified::Created(_) => ExpressionKind::Other(NodeKind::NewClass),
            Qualified::Invoked(_) => ExpressionKind::Other(NodeKind::MethodCall),
        },
    }
}

fn super_kind(suffix: &SuperSuffix) -> ExpressionKind {
    match suffix {
        SuperSuffix::Call(_) => ExpressionKind::Other(NodeKind::MethodCall),
        SuperSuffix::Reference(_) => ExpressionKind::Other(NodeKind::MethodReference),
        SuperSuffix::Select(_, select) => select_kind(select),
    }
}

fn select_kind(select: &Select) -> ExpressionKind {
    match select {
        Select::Field(_) => ExpressionKind::MemberSelect,
        Select::Invoked(_) => ExpressionKind::Other(NodeKind::MethodCall),
    }
}

fn node_concatenation(node: &Node) -> Concatenation<'_> {
    match (node.kind, node.children.as_slice()) {
        (NodeKind::Literal, [Element::Token(token)])
            if matches!(token.kind, TokenKind::StringLiteral | TokenKind::TextBlock) =>
        {
            Concatenation::Strings(vec![token])
        }
        (
            NodeKind::Binary,
            [
                Element::Node(left),
                Element::Token(operator),
                Element::Node(right),
            ],
        ) if operator.kind == TokenKind::Punct(Punct::Plus) => {
            joined(node_concatenation(left), node_concatenation(right))
        }
        (NodeKind::Literal | NodeKind::Binary, _)
        | (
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
            _,
        ) => Concatenation::Other,
    }
}

impl<'a> Visitor<'a> {
    pub(super) fn qualified_name(&mut self, name: &'a Node) -> Result<(), Unformatted> {
        let mut links = Vec::new();
        let mut dot = None;
        for part in &name.children {
            let Element::Token(part) = part else {
                return Err(Unformatted::Deferred);
            };
            match part.kind {
                TokenKind::Punct(_) => dot = Some(part),
                TokenKind::Identifier | TokenKind::Keyword(_) => links.push(Link {
                    dot: dot.take(),
                    name: part,
                    call: None,
                    indices: Vec::new(),
                    end: part.end,
                }),
                TokenKind::Whitespace
                | TokenKind::Newline
                | TokenKind::LineComment
                | TokenKind::BlockComment
                | TokenKind::JavadocComment
                | TokenKind::True
                | TokenKind::False
                | TokenKind::Null
                | TokenKind::IntegerLiteral
                | TokenKind::FloatingLiteral
                | TokenKind::CharLiteral
                | TokenKind::StringLiteral
                | TokenKind::TextBlock
                | TokenKind::Eof => return Err(Unformatted::Deferred),
            }
        }
        match links.as_slice() {
            [single] => self.token(single.name, ZERO, None),
            _ => {
                let (start, _) = self.span(name)?;
                self.chain(None, links, start)
            }
        }
    }

    pub(super) fn segments(
        &self,
        children: &'a [Element],
    ) -> Result<Vec<Segment<'a>>, Unformatted> {
        let mut segments: Vec<Segment<'a>> = Vec::new();
        let mut dot = None;
        for child in children {
            match child {
                Element::Token(token) if matches!(token.kind, TokenKind::Punct(_)) => {
                    dot = Some(token);
                }
                Element::Token(token) => segments.push((dot.take(), token, None)),
                Element::Node(arguments) if arguments.kind == NodeKind::TypeArguments => {
                    let last = segments.last_mut().ok_or(Unformatted::Deferred)?;
                    last.2 = Some(arguments);
                }
                Element::Node(_) => return Err(Unformatted::Deferred),
            }
        }
        Ok(segments)
    }

    pub(super) fn parameterized(&mut self, segments: &[Segment<'a>]) -> Result<(), Unformatted> {
        let Some(&(_, _, arguments)) = segments.last() else {
            return Err(Unformatted::Deferred);
        };
        let Some(arguments) = arguments else {
            return self.selected(segments);
        };
        let [Element::Token(open), inner @ .., Element::Token(close)] =
            arguments.children.as_slice()
        else {
            return Err(Unformatted::Deferred);
        };
        match inner.is_empty() {
            true => {
                self.selected(segments)?;
                self.token(open, ZERO, None)?;
                self.token(close, ZERO, None)
            }
            false => {
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.selected(segments)?;
                self.token(open, ZERO, None)?;
                self.builder.add(BREAK)?;
                self.builder.add(OPEN_ZERO)?;
                for child in inner {
                    match child {
                        Element::Token(comma) => {
                            self.token(comma, ZERO, None)?;
                            self.builder.add(SPACE_BREAK)?;
                        }
                        Element::Node(argument) => self.scan(argument)?,
                    }
                }
                self.builder.add(CLOSE)?;
                self.builder.add(CLOSE)?;
                self.token(close, ZERO, None)
            }
        }
    }

    pub(super) fn selected(&mut self, segments: &[Segment<'a>]) -> Result<(), Unformatted> {
        let [(_, first, _), ..] = segments else {
            return Err(Unformatted::Deferred);
        };
        if segments.len() == 1 {
            return self.token(first, ZERO, None);
        }
        let last = segments.len() - 1;
        let split = segments[..last]
            .iter()
            .rposition(|segment| segment.2.is_some());
        let (head, from) = match split {
            Some(index) => (Some(Head::Type(segments[..=index].to_vec())), index + 1),
            None => (None, 0),
        };
        let links = segments[from..]
            .iter()
            .map(|&(dot, name, _)| Link {
                dot,
                name,
                call: None,
                indices: Vec::new(),
                end: name.end,
            })
            .collect();
        self.chain(head, links, first.start)
    }

    pub(super) fn dot(&mut self, node: &'a Node) -> Result<(), Unformatted> {
        let (start, _) = self.span(node)?;
        let mut links = Vec::new();
        let mut current = node;
        let head = loop {
            let (_, end) = self.span(current)?;
            let mut indices = Vec::new();
            while current.kind == NodeKind::ArrayAccess {
                let [
                    Element::Node(base),
                    ..,
                    Element::Token(open),
                    Element::Node(index),
                    Element::Token(close),
                ] = current.children.as_slice()
                else {
                    return Err(Unformatted::Deferred);
                };
                indices.push(Index {
                    open,
                    index: Indexed::Node(index),
                    close,
                });
                current = base;
            }
            indices.reverse();
            match (current.kind, current.children.as_slice()) {
                (
                    NodeKind::FieldAccess
                    | NodeKind::This
                    | NodeKind::Super
                    | NodeKind::ClassLiteral,
                    [
                        Element::Node(receiver),
                        ..,
                        Element::Token(dot),
                        Element::Token(name),
                    ],
                )
                | (
                    NodeKind::FieldAccess,
                    [
                        Element::Node(receiver),
                        ..,
                        Element::Token(dot),
                        Element::Node(_),
                        Element::Token(name),
                    ],
                ) => {
                    links.push(Link {
                        dot: Some(dot),
                        name,
                        call: None,
                        indices,
                        end,
                    });
                    current = receiver;
                }
                (
                    NodeKind::MethodCall,
                    [
                        Element::Node(receiver),
                        ..,
                        Element::Token(dot),
                        Element::Node(type_arguments),
                        Element::Token(name),
                        Element::Node(arguments),
                    ],
                ) => {
                    links.push(Link {
                        dot: Some(dot),
                        name,
                        call: Some(Call {
                            type_arguments: Some(TypeArgued::Node(type_arguments)),
                            arguments: Argued::Node(arguments),
                        }),
                        indices,
                        end,
                    });
                    current = receiver;
                }
                (
                    NodeKind::MethodCall,
                    [
                        Element::Node(receiver),
                        ..,
                        Element::Token(dot),
                        Element::Token(name),
                        Element::Node(arguments),
                    ],
                ) => {
                    links.push(Link {
                        dot: Some(dot),
                        name,
                        call: Some(Call {
                            type_arguments: None,
                            arguments: Argued::Node(arguments),
                        }),
                        indices,
                        end,
                    });
                    current = receiver;
                }
                (NodeKind::MethodCall, [Element::Node(callee), Element::Node(arguments)]) => {
                    match callee.children.as_slice() {
                        [Element::Token(name)] => {
                            links.push(Link {
                                dot: None,
                                name,
                                call: Some(Call {
                                    type_arguments: None,
                                    arguments: Argued::Node(arguments),
                                }),
                                indices,
                                end,
                            });
                            break None;
                        }
                        [
                            Element::Node(receiver),
                            ..,
                            Element::Token(dot),
                            Element::Token(name),
                        ] => {
                            links.push(Link {
                                dot: Some(dot),
                                name,
                                call: Some(Call {
                                    type_arguments: None,
                                    arguments: Argued::Node(arguments),
                                }),
                                indices,
                                end,
                            });
                            current = receiver;
                        }
                        _ => return Err(Unformatted::Deferred),
                    }
                }
                (
                    NodeKind::MethodCall,
                    [
                        Element::Node(type_arguments),
                        Element::Token(name),
                        Element::Node(arguments),
                    ],
                ) => {
                    links.push(Link {
                        dot: None,
                        name,
                        call: Some(Call {
                            type_arguments: Some(TypeArgued::Node(type_arguments)),
                            arguments: Argued::Node(arguments),
                        }),
                        indices,
                        end,
                    });
                    break None;
                }
                (NodeKind::Name | NodeKind::This | NodeKind::Super, [Element::Token(name)]) => {
                    links.push(Link {
                        dot: None,
                        name,
                        call: None,
                        indices,
                        end,
                    });
                    break None;
                }
                (NodeKind::ClassType, _) if indices.is_empty() => {
                    let segments = self.segments(&current.children)?;
                    let split = segments.iter().rposition(|segment| segment.2.is_some());
                    let from = split.map_or(0, |index| index + 1);
                    for &(dot, name, _) in segments[from..].iter().rev() {
                        links.push(Link {
                            dot,
                            name,
                            call: None,
                            indices: Vec::new(),
                            end: name.end,
                        });
                    }
                    break split.map(|index| Head::Type(segments[..=index].to_vec()));
                }
                (
                    NodeKind::FieldAccess
                    | NodeKind::This
                    | NodeKind::Super
                    | NodeKind::ClassLiteral
                    | NodeKind::MethodCall
                    | NodeKind::Name
                    | NodeKind::ClassType,
                    _,
                )
                | (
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
                    | NodeKind::SwitchExpr
                    | NodeKind::TypePattern
                    | NodeKind::RecordPattern
                    | NodeKind::MatchAllPattern,
                    _,
                ) => break Some(Head::Node(current, indices)),
            }
        };
        links.reverse();
        self.dotted(head, links, start)
    }

    pub(super) fn dotted(
        &mut self,
        head: Option<Head<'a>>,
        links: Vec<Link<'a>>,
        start: usize,
    ) -> Result<(), Unformatted> {
        let log_methods = [
            "at",
            "atConfig",
            "atDebug",
            "atFine",
            "atFiner",
            "atFinest",
            "atInfo",
            "atMostEvery",
            "atSevere",
            "atWarning",
            "every",
            "log",
            "logVarargs",
            "perUnique",
            "withCause",
            "withStackTrace",
        ];
        let name = |link: &Link| &self.source[link.name.start..link.name.end];
        let logging = match (head.is_none(), links.as_slice()) {
            (true, [receiver, calls @ .., last]) => {
                receiver.call.is_none()
                    && receiver.indices.is_empty()
                    && matches!(name(last), "log" | "logVarargs")
                    && calls.iter().chain([last]).all(|link| {
                        link.call.is_some()
                            && link.indices.is_empty()
                            && log_methods.contains(&name(link))
                    })
            }
            (_, _) => false,
        };
        match logging {
            true => self.prefixed_dot(&links, false, &[links.len() - 1], BreakMode::Fill),
            false => self.chain(head, links, start),
        }
    }

    pub(super) fn chain(
        &mut self,
        head: Option<Head<'a>>,
        links: Vec<Link<'a>>,
        start: usize,
    ) -> Result<(), Unformatted> {
        let has_head = head.is_some();
        let mut need_dot = false;
        if let Some(head) = head {
            #[derive(Clone, Copy)]
            enum Opening<'n> {
                Anonymous,
                Bodyless(&'n selectors::Call, &'n Node),
                Plain,
            }
            let opening = match &head {
                Head::Node(node, _) => match node.kind == NodeKind::NewClass
                    && matches!(
                        node.children.last(),
                        Some(Element::Node(Node {
                            kind: NodeKind::ClassBody,
                            ..
                        }))
                    ) {
                    true => Opening::Anonymous,
                    false => Opening::Plain,
                },
                Head::Primary(
                    Primary::Created(Creator {
                        created: Created::Class(Instance { body: Some(_), .. }),
                        ..
                    }),
                    ..,
                )
                | Head::Enclosed(
                    Enclosed {
                        inner:
                            Inner {
                                instance: Instance { body: Some(_), .. },
                                ..
                            },
                        ..
                    },
                    ..,
                ) => Opening::Anonymous,
                Head::Primary(
                    Primary::Created(Creator {
                        created:
                            Created::Class(Instance {
                                body: None, call, ..
                            }),
                        ..
                    }),
                    node,
                    _,
                )
                | Head::Enclosed(
                    Enclosed {
                        inner:
                            Inner {
                                instance:
                                    Instance {
                                        body: None, call, ..
                                    },
                                ..
                            },
                        ..
                    },
                    node,
                    _,
                ) => Opening::Bodyless(call, node),
                Head::Primary(
                    Primary::Created(Creator {
                        created: Created::Initialized { .. } | Created::Sized { .. },
                        ..
                    })
                    | Primary::Literal(_)
                    | Primary::Negative(..)
                    | Primary::Switch(_)
                    | Primary::SuperReference(..)
                    | Primary::Parenthesized(_)
                    | Primary::Lambda(_)
                    | Primary::Type(_)
                    | Primary::Annotated(_)
                    | Primary::Declared(_),
                    ..,
                )
                | Head::Reference(..)
                | Head::Type(_)
                | Head::Declared(..)
                | Head::Parameterized(_) => Opening::Plain,
            };
            match opening {
                Opening::Anonymous => self.builder.add(OPEN_ZERO)?,
                Opening::Bodyless(call, node) => {
                    self.builder.add(OPEN_PLUS_FOUR)?;
                    for (arguments, _) in node
                        .children
                        .iter()
                        .filter_map(NODE)
                        .filter(|child| child.kind == NodeKind::Arguments)
                        .zip(links.iter())
                        .take(1)
                    {
                        self.do_not_hug(&Argued::Typed(call, arguments))?;
                    }
                }
                Opening::Plain => self.builder.add(OPEN_PLUS_FOUR)?,
            }
            let indices = match head {
                Head::Node(node, indices) => {
                    if let (
                        Opening::Plain,
                        false,
                        NodeKind::NewClass,
                        Some(Element::Node(arguments)),
                    ) = (
                        opening,
                        links.is_empty(),
                        node.kind,
                        node.children.iter().find(|child| {
                            matches!(
                                child,
                                Element::Node(Node {
                                    kind: NodeKind::Arguments,
                                    ..
                                })
                            )
                        }),
                    ) {
                        self.do_not_hug(&Argued::Node(arguments))?;
                    }
                    self.scan(node)?;
                    indices
                }
                Head::Type(segments) => {
                    self.parameterized(&segments)?;
                    Vec::new()
                }
                Head::Declared(innermost) => {
                    self.parameterized_type(Ended::Class(Class::Type(innermost)), start)?;
                    Vec::new()
                }
                Head::Parameterized(parameterized) => {
                    self.parameterized_type(Ended::Parameterized(parameterized), start)?;
                    Vec::new()
                }
                Head::Primary(primary, node, indices) => {
                    self.typed_head(&primary, node)?;
                    indices
                }
                Head::Reference(referenced, node, indices) => {
                    self.typed_reference(referenced.reference, node, &|visitor, qualifier| {
                        visitor.typed_qualifier(&referenced.qualifier, qualifier)
                    })?;
                    indices
                }
                Head::Enclosed(enclosed, node, indices) => {
                    self.typed_qualified_creation(&enclosed, node)?;
                    indices
                }
            };
            match opening {
                Opening::Anonymous => {
                    let Some(dot) = links.first().and_then(|link| link.dot) else {
                        return Err(Unformatted::Deferred);
                    };
                    self.token(dot, ZERO, None)?;
                }
                Opening::Bodyless(..) | Opening::Plain => {
                    self.builder.add(BREAK)?;
                    need_dot = true;
                }
            }
            self.indices(&indices)?;
            if links.is_empty() {
                return self.builder.add(CLOSE);
            }
        }
        let mut names = Vec::new();
        for link in &links {
            names.push(&self.source[link.name.start..link.name.end]);
            if link.call.is_some() || !link.indices.is_empty() {
                break;
            }
        }
        let mut prefixes: Vec<usize> = Vec::new();
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Case {
            Uppercase,
            Lowercase,
            UpperCamel,
            LowerCamel,
        }
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum State {
            Start,
            Type,
            FirstStaticMember,
            Reject,
            Ambiguous,
        }
        let mut state = State::Start;
        let mut type_length = None;
        for (index, name) in names.iter().enumerate() {
            let (mut first_upper, mut upper, mut lower, mut first) = (false, false, false, true);
            for c in name
                .encode_utf16()
                .filter_map(|unit| char::from_u32(u32::from(unit)))
                .filter(|c| c.is_alphabetic())
            {
                if first {
                    first_upper = c.is_uppercase();
                    first = false;
                }
                upper |= c.is_uppercase();
                lower |= c.is_lowercase();
            }
            let case = match (
                first_upper,
                lower || name.encode_utf16().count() == 1,
                upper,
            ) {
                (true, true, _) => Case::UpperCamel,
                (true, false, _) => Case::Uppercase,
                (false, _, true) => Case::LowerCamel,
                (false, _, false) => Case::Lowercase,
            };
            state = match (state, case) {
                (State::Start, Case::Uppercase) => State::Ambiguous,
                (State::Start, Case::LowerCamel) => State::Reject,
                (State::Start, Case::Lowercase) => State::Start,
                (State::Start | State::Type | State::Ambiguous, Case::UpperCamel) => State::Type,
                (State::Type, Case::Uppercase | Case::LowerCamel | Case::Lowercase) => {
                    State::FirstStaticMember
                }
                (State::Ambiguous, Case::Uppercase) => State::Ambiguous,
                (State::Ambiguous, Case::LowerCamel | Case::Lowercase)
                | (State::FirstStaticMember | State::Reject, _) => State::Reject,
            };
            match state {
                State::Reject => break,
                State::Type | State::FirstStaticMember => type_length = Some(index),
                State::Start | State::Ambiguous => {}
            }
        }
        if let Some(length) = type_length {
            prefixes.push(length);
        }
        let invocations: Vec<usize> = links
            .iter()
            .enumerate()
            .filter(|(_, link)| link.call.is_some() && link.indices.is_empty())
            .map(|(index, _)| index)
            .collect();
        let counted = invocations
            .iter()
            .filter(|&&index| index > 0 || has_head)
            .count();
        if let (1, Some(&first)) = (counted, invocations.first())
            && first > 0
            && !prefixes.contains(&first)
        {
            prefixes.push(first);
        }
        if let (true, Some(first)) = (prefixes.is_empty(), links.first())
            && first.dot.is_none()
            && first.call.is_none()
            && first.indices.is_empty()
            && matches!(
                &self.source[first.name.start..first.name.end],
                "this" | "super"
            )
        {
            prefixes.push(1);
        }
        let streams: Vec<usize> = invocations
            .iter()
            .copied()
            .filter(|&index| {
                let name = links[index].name;
                matches!(
                    &self.source[name.start..name.end],
                    "stream" | "parallelStream" | "toBuilder"
                )
            })
            .collect();
        for &stream in &streams {
            if !prefixes.contains(&stream) {
                prefixes.push(stream);
            }
        }
        match prefixes.is_empty() {
            true => self.regular_dot(&links, need_dot, start)?,
            false => {
                let fill = match streams.is_empty() {
                    true => BreakMode::Fill,
                    false => BreakMode::Unified,
                };
                self.prefixed_dot(&links, need_dot, &prefixes, fill)?;
            }
        }
        if has_head {
            self.builder.add(CLOSE)?;
        }
        Ok(())
    }

    fn regular_dot(
        &mut self,
        links: &[Link<'a>],
        need_dot: bool,
        start: usize,
    ) -> Result<(), Unformatted> {
        let trailing = links.len() > 1;
        if !need_dot {
            self.builder.add(OPEN_PLUS_FOUR)?;
        }
        let minimum = 4;
        let mut length = match need_dot {
            true => minimum,
            false => 0,
        };
        let mut dotted = need_dot;
        for (index, link) in links.iter().enumerate() {
            let broken = need_dot || (dotted && link.dot.is_some() && length > minimum);
            if let (true, Some(dot)) = (dotted, link.dot) {
                if length > minimum {
                    self.builder.add(BREAK)?;
                }
                self.token(dot, ZERO, None)?;
                length += 1;
            }
            let first_line = !broken && index + 1 < links.len();
            if let (true, Some(call)) = (first_line, &link.call) {
                self.do_not_hug(&call.arguments)?;
            }
            let filled = match (
                &link.call,
                link.dot,
                links.len() >= 2,
                link.indices.is_empty(),
            ) {
                (
                    Some(Call {
                        type_arguments: None,
                        arguments,
                    }),
                    None,
                    true,
                    true,
                ) if self.source[link.name.start..link.name.end]
                    .encode_utf16()
                    .count()
                    <= 4 =>
                {
                    let Listed {
                        open, items, close, ..
                    } = listed(arguments)?;
                    match items.as_slice() {
                        [argument @ (Indexed::Node(only) | Indexed::Typed(_, only))] => {
                            (only.kind != NodeKind::Lambda).then_some((open, *argument, close))
                        }
                        _ => None,
                    }
                }
                _ => None,
            };
            match filled {
                Some((open, argument, close)) => {
                    self.builder.add(OPEN_ZERO)?;
                    self.builder.add(OPEN_ZERO)?;
                    self.token(link.name, ZERO, None)?;
                    self.token(open, ZERO, None)?;
                    self.expressed(&argument)?;
                    self.builder.add(CLOSE)?;
                    self.token(close, ZERO, None)?;
                    self.builder.add(CLOSE)?;
                }
                None => {
                    let type_tag = self.builder.tag();
                    self.up_to_arguments(link, type_tag)?;
                    let indent = match trailing || dotted {
                        true => PLUS_FOUR,
                        false => ZERO,
                    };
                    let hugged = match first_line {
                        true => PLUS_FOUR,
                        false => ZERO,
                    };
                    self.arguments_and_indices(
                        link,
                        Indent::If(type_tag, Box::new(PLUS_FOUR), Box::new(ZERO)),
                        indent,
                        hugged,
                    )?;
                }
            }
            length += self.source[start..link.end].encode_utf16().count();
            dotted = true;
        }
        if !need_dot {
            self.builder.add(CLOSE)?;
        }
        Ok(())
    }

    fn prefixed_dot(
        &mut self,
        links: &[Link<'a>],
        need_dot: bool,
        prefixes: &[usize],
        fill: BreakMode,
    ) -> Result<(), Unformatted> {
        let trailing = prefixes.last().is_some_and(|&last| last + 1 < links.len());
        self.builder.add(OPEN_PLUS_FOUR)?;
        for _ in prefixes {
            self.builder.add(OPEN_ZERO)?;
        }
        let mut unconsumed = prefixes.to_vec();
        unconsumed.sort_unstable();
        unconsumed.reverse();
        let name_tag = self.builder.tag();
        let mut dotted = need_dot;
        for (index, link) in links.iter().enumerate() {
            if let (false, true, Some(call)) = (
                need_dot,
                (index == 0 || prefixes.contains(&index)) && index + 1 < links.len(),
                &link.call,
            ) {
                self.do_not_hug(&call.arguments)?;
            }
            if let (true, Some(dot)) = (dotted, link.dot) {
                let mode = match unconsumed.last() {
                    Some(&prefix) if index <= prefix => fill,
                    Some(_) | None => BreakMode::Unified,
                };
                self.builder.add(Op::Break {
                    mode,
                    flat: "",
                    plus_indent: ZERO,
                    tag: Some(name_tag),
                })?;
                self.token(dot, ZERO, None)?;
            }
            let type_tag = self.builder.tag();
            self.up_to_arguments(link, type_tag)?;
            if unconsumed.last() == Some(&index) {
                self.builder.add(CLOSE)?;
                unconsumed.pop();
            }
            let otherwise = match trailing {
                true => PLUS_FOUR,
                false => ZERO,
            };
            self.arguments_and_indices(
                link,
                Indent::If(type_tag, Box::new(PLUS_FOUR), Box::new(ZERO)),
                Indent::If(name_tag, Box::new(PLUS_FOUR), Box::new(otherwise.clone())),
                Indent::If(name_tag, Box::new(ZERO), Box::new(otherwise)),
            )?;
            dotted = true;
        }
        self.builder.add(CLOSE)
    }

    fn up_to_arguments(
        &mut self,
        link: &Link<'a>,
        type_tag: super::super::doc::BreakTag,
    ) -> Result<(), Unformatted> {
        if let Some(Call {
            type_arguments: Some(type_arguments),
            ..
        }) = &link.call
        {
            self.builder.add(OPEN_PLUS_FOUR)?;
            match *type_arguments {
                TypeArgued::Node(node) => self.type_argument_list(node, OPEN_ZERO)?,
                TypeArgued::Typed(arguments, node) => {
                    self.typed_type_argument_list(arguments, node, OPEN_ZERO)?;
                }
            }
            self.builder.add(Op::Break {
                mode: BreakMode::Unified,
                flat: "",
                plus_indent: ZERO,
                tag: Some(type_tag),
            })?;
            self.builder.add(CLOSE)?;
        }
        self.token(link.name, ZERO, None)
    }

    fn arguments_and_indices(
        &mut self,
        link: &Link<'a>,
        type_indent: Indent,
        indent: Indent,
        hugged_indent: Indent,
    ) -> Result<(), Unformatted> {
        if let Some(call) = &link.call {
            self.builder.add(Op::Open(type_indent))?;
            self.arguments(&call.arguments, indent, hugged_indent)?;
            self.builder.add(CLOSE)?;
        }
        self.indices(&link.indices)
    }

    pub(super) fn indices(&mut self, indices: &[Index<'a>]) -> Result<(), Unformatted> {
        if indices.is_empty() {
            return Ok(());
        }
        self.builder.add(OPEN_ZERO)?;
        for index in indices {
            self.token(index.open, ZERO, None)?;
            self.builder.add(FILL)?;
            self.expressed(&index.index)?;
            self.token(index.close, ZERO, None)?;
        }
        self.builder.add(CLOSE)
    }

    fn expressed(&mut self, expressed: &Indexed<'a>) -> Result<(), Unformatted> {
        match *expressed {
            Indexed::Node(node) => self.scan(node),
            Indexed::Typed(expression, node) => self.typed_expression(expression, node),
        }
    }

    pub(super) fn do_not_hug(&mut self, arguments: &Argued<'a>) -> Result<(), Unformatted> {
        match lone(&listed(arguments)?.items) {
            Lone::Lambda(only, Bodied::Block) => {
                self.not_huggable.insert(std::ptr::from_ref(only).addr());
            }
            Lone::Lambda(_, Bodied::Expression) | Lone::Other => {}
        }
        Ok(())
    }

    pub(super) fn arguments(
        &mut self,
        arguments: &Argued<'a>,
        plus_indent: Indent,
        hugged_plus_indent: Indent,
    ) -> Result<(), Unformatted> {
        let Listed {
            open,
            items,
            commas,
            close,
        } = listed(arguments)?;
        let cells: Result<Vec<Cell>, Unformatted> = items
            .iter()
            .map(|item| match item {
                Indexed::Node(node) => self.node_cell(node),
                Indexed::Typed(assigned, _) => Ok(Cell {
                    column: self
                        .actual_column(operation_start(&assigned.target.condition).start)?,
                    length: row_length(assigned),
                    kind: parallel_kind(self.source, assigned),
                }),
            })
            .collect();
        let tabular =
            items.len().is_multiple_of(2) && matches!(Self::tabular(&cells?), Table::Rows(2));
        let format = match items.first().map_or(Concatenation::Other, concatenation) {
            Concatenation::Strings(strings) => strings.iter().any(|token| {
                let decoded: Vec<char> = self
                    .decoded
                    .decoded(token.start, token.end)
                    .chars()
                    .collect();
                let value = crate::lexer::literal::string_value(&decoded);
                let chars: Vec<char> = value.chars().collect();
                value.contains('%')
                    || chars.windows(3).any(|window| {
                        window[0] == '{' && window[1].is_ascii_digit() && window[2] == '}'
                    })
            }),
            Concatenation::Other => false,
        };
        let huggable = match lone(&items) {
            Lone::Lambda(only, bodied)
                if !self.not_huggable.contains(&std::ptr::from_ref(only).addr()) =>
            {
                Hugged::Lambda(
                    only,
                    match bodied {
                        Bodied::Block => ZERO,
                        Bodied::Expression => hugged_plus_indent,
                    },
                )
            }
            Lone::Lambda(..) | Lone::Other => Hugged::Not,
        };
        let opener = match huggable {
            Hugged::Lambda(only, hugged_plus_indent) => {
                let point = self.builder.hug_point();
                self.hug_points
                    .insert(std::ptr::from_ref(only).addr(), point);
                self.builder.add(Op::OpenHuggable {
                    plus_indent,
                    hugged_plus_indent,
                    point,
                })?;
                Op::OpenHuggedArguments
            }
            Hugged::Not => {
                self.builder.add(Op::Open(plus_indent))?;
                OPEN_ZERO
            }
        };
        self.token(open, ZERO, None)?;
        match (items.as_slice(), tabular, items.len() >= 2 && format) {
            ([], _, _) => {}
            (_, true, _) => {
                self.builder.add(FORCED)?;
                self.builder.add(OPEN_ZERO)?;
                for pair in (0..items.len()).step_by(2) {
                    if pair > 0 {
                        self.token(
                            commas.get(pair - 1).ok_or(Unformatted::Deferred)?,
                            ZERO,
                            None,
                        )?;
                        self.builder.add(FORCED)?;
                    }
                    self.builder.add(OPEN_PLUS_FOUR)?;
                    self.expressed(&items[pair])?;
                    self.token(commas.get(pair).ok_or(Unformatted::Deferred)?, ZERO, None)?;
                    self.builder.add(SPACE_BREAK)?;
                    self.expressed(items.get(pair + 1).ok_or(Unformatted::Deferred)?)?;
                    self.builder.add(CLOSE)?;
                }
                self.builder.add(CLOSE)?;
            }
            ([first, rest @ ..], false, true) => {
                self.builder.add(BREAK)?;
                self.builder.add(OPEN_ZERO)?;
                self.expressed(first)?;
                self.token(commas.first().ok_or(Unformatted::Deferred)?, ZERO, None)?;
                self.builder.add(SPACE_BREAK)?;
                self.builder.add(OPEN_ZERO)?;
                self.argument_list(rest, &commas[1..], OPEN_ZERO)?;
                self.builder.add(CLOSE)?;
                self.builder.add(CLOSE)?;
            }
            (all, false, false) => {
                self.builder.add(BREAK)?;
                self.argument_list(all, &commas, opener)?;
            }
        }
        self.token(close, ZERO, None)?;
        self.builder.add(CLOSE)
    }

    pub(super) fn new_class(&mut self, node: &'a Node) -> Result<(), Unformatted> {
        let (qualifier, rest) = match node.children.as_slice() {
            [Element::Node(outer), Element::Token(dot), rest @ ..] => (Some((outer, dot)), rest),
            rest => (None, rest),
        };
        let [Element::Token(keyword), rest @ ..] = rest else {
            return Err(Unformatted::Deferred);
        };
        let (type_arguments, rest) = match rest {
            [Element::Node(arguments), rest @ ..] if arguments.kind == NodeKind::TypeArguments => {
                (Some(arguments), rest)
            }
            rest => (None, rest),
        };
        let (created, arguments, body) = match rest {
            [Element::Node(created), Element::Node(arguments)] => (created, arguments, None),
            [
                Element::Node(created),
                Element::Node(arguments),
                Element::Node(body),
            ] => (created, arguments, Some(body)),
            _ => return Err(Unformatted::Deferred),
        };
        self.builder.add(OPEN_ZERO)?;
        if let Some((outer, dot)) = qualifier {
            self.scan(outer)?;
            self.builder.add(BREAK)?;
            self.token(dot, ZERO, None)?;
        }
        self.token(keyword, ZERO, None)?;
        self.builder.add(SPACE)?;
        if let Some(type_arguments) = type_arguments {
            self.type_argument_list(type_arguments, OPEN_PLUS_FOUR)?;
        }
        if body.is_some() {
            self.do_not_hug(&Argued::Node(arguments))?;
        }
        self.scan(created)?;
        self.arguments(&Argued::Node(arguments), PLUS_FOUR, ZERO)?;
        self.builder.add(CLOSE)?;
        match body {
            Some(body) => self.class_body(body),
            None => Ok(()),
        }
    }

    pub(super) fn new_array(&mut self, node: &'a Node) -> Result<(), Unformatted> {
        let [Element::Token(keyword), Element::Node(created), rest @ ..] = node.children.as_slice()
        else {
            return Err(Unformatted::Deferred);
        };
        let (base, dims, initializer) = match (created, rest) {
            (ty, [Element::Node(initializer)])
                if ty.kind == NodeKind::ArrayType
                    && initializer.kind == NodeKind::ArrayInitializer =>
            {
                match ty.children.as_slice() {
                    [Element::Node(base), dims @ ..] => (base, dims, Some(initializer)),
                    _ => return Err(Unformatted::Deferred),
                }
            }
            (base, dims) => (base, dims, None),
        };
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.token(keyword, ZERO, None)?;
        self.builder.add(SPACE)?;
        self.scan(base)?;
        self.builder.add(OPEN_ZERO)?;
        for dim in dims {
            let Element::Node(dim) = dim else {
                return Err(Unformatted::Deferred);
            };
            match dim.children.as_slice() {
                [Element::Token(open), Element::Token(close)] => {
                    self.builder.add(FILL)?;
                    self.token(open, ZERO, None)?;
                    self.token(close, ZERO, None)?;
                }
                [
                    Element::Token(open),
                    Element::Node(size),
                    Element::Token(close),
                ] => {
                    self.builder.add(FILL)?;
                    self.token(open, ZERO, None)?;
                    self.scan(size)?;
                    self.token(close, ZERO, None)?;
                }
                _ => return Err(Unformatted::Deferred),
            }
        }
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        match initializer {
            Some(initializer) => {
                self.builder.add(SPACE)?;
                self.array_initializer(initializer, None)
            }
            None => Ok(()),
        }
    }

    pub(super) fn cast(&mut self, node: &'a Node) -> Result<(), Unformatted> {
        let [Element::Token(open), rest @ ..] = node.children.as_slice() else {
            return Err(Unformatted::Deferred);
        };
        let [types @ .., Element::Token(close), Element::Node(operand)] = rest else {
            return Err(Unformatted::Deferred);
        };
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.token(open, ZERO, None)?;
        match types {
            [Element::Node(only)] => self.scan(only)?,
            bounds => {
                self.builder.add(OPEN_PLUS_FOUR)?;
                for bound in bounds {
                    match bound {
                        Element::Token(amp) => {
                            self.builder.add(FILL_SPACE)?;
                            self.token(amp, ZERO, None)?;
                            self.builder.add(SPACE)?;
                        }
                        Element::Node(ty) => self.scan(ty)?,
                    }
                }
                self.builder.add(CLOSE)?;
            }
        }
        self.token(close, ZERO, None)?;
        self.builder.add(SPACE_BREAK)?;
        self.scan(operand)?;
        self.builder.add(CLOSE)
    }

    pub(super) fn instance_of(&mut self, node: &'a Node) -> Result<(), Unformatted> {
        let (expression, keyword, target) = match node.children.as_slice() {
            [
                Element::Node(expression),
                Element::Token(keyword),
                Element::Node(modifiers),
                Element::Node(ty),
            ] if modifiers.children.is_empty() => (expression, keyword, ty),
            [
                Element::Node(expression),
                Element::Token(keyword),
                Element::Node(pattern),
            ] => (expression, keyword, pattern),
            _ => return Err(Unformatted::Deferred),
        };
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.scan(expression)?;
        self.builder.add(SPACE_BREAK)?;
        self.builder.add(OPEN_ZERO)?;
        self.token(keyword, ZERO, None)?;
        self.builder.add(SPACE_BREAK)?;
        self.scan(target)?;
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)
    }

    pub(super) fn type_pattern(&mut self, node: &'a Node) -> Result<(), Unformatted> {
        let [
            Element::Node(modifiers),
            Element::Node(ty),
            Element::Token(name),
        ] = node.children.as_slice()
        else {
            return Err(Unformatted::Deferred);
        };
        self.declare_one(
            Declaration::Parameter,
            Direction::Horizontal,
            Some(modifiers),
            ty,
            None,
            name,
            &[],
            None,
            None,
        )
    }

    pub(super) fn record_pattern(&mut self, node: &'a Node) -> Result<(), Unformatted> {
        let [
            Element::Node(_),
            Element::Node(ty),
            Element::Token(open),
            patterns @ ..,
            Element::Token(close),
        ] = node.children.as_slice()
        else {
            return Err(Unformatted::Deferred);
        };
        self.scan(ty)?;
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.token(open, ZERO, None)?;
        self.builder.add(BREAK)?;
        for pattern in patterns {
            match pattern {
                Element::Token(comma) => {
                    self.token(comma, ZERO, None)?;
                    self.builder.add(SPACE_BREAK)?;
                }
                Element::Node(pattern) => self.scan(pattern)?,
            }
        }
        self.builder.add(CLOSE)?;
        self.token(close, ZERO, None)
    }

    pub(super) fn conditional(&mut self, node: &'a Node) -> Result<(), Unformatted> {
        let [
            Element::Node(condition),
            Element::Token(question),
            Element::Node(then),
            Element::Token(colon),
            Element::Node(otherwise),
        ] = node.children.as_slice()
        else {
            return Err(Unformatted::Deferred);
        };
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.scan(condition)?;
        self.builder.add(SPACE_BREAK)?;
        self.token(question, ZERO, None)?;
        self.builder.add(SPACE)?;
        self.scan(then)?;
        self.builder.add(SPACE_BREAK)?;
        self.token(colon, ZERO, None)?;
        self.builder.add(SPACE)?;
        self.scan(otherwise)?;
        self.builder.add(CLOSE)
    }

    pub(super) fn lambda(&mut self, node: &'a Node) -> Result<(), Unformatted> {
        let [
            Element::Node(parameters),
            Element::Token(arrow),
            Element::Node(body),
        ] = node.children.as_slice()
        else {
            return Err(Unformatted::Deferred);
        };
        let parens = matches!(
            parameters.children.first(),
            Some(Element::Token(open)) if open.kind == TokenKind::Punct(Punct::LParen)
        );
        match parens {
            true => self.builder.add(OPEN_PLUS_FOUR)?,
            false => self.builder.add(OPEN_ZERO)?,
        }
        for child in &parameters.children {
            match child {
                Element::Token(comma) if comma.kind == TokenKind::Punct(Punct::Comma) => {
                    self.token(comma, ZERO, None)?;
                    self.builder.add(SPACE_BREAK)?;
                }
                Element::Token(token) => self.token(token, ZERO, None)?,
                Element::Node(parameter) => {
                    let (modifiers, ty, varargs, name, dims) = match parameter.children.as_slice() {
                        [
                            Element::Node(modifiers),
                            Element::Node(ty),
                            Element::Token(varargs),
                            Element::Token(name),
                            dims @ ..,
                        ] if varargs.kind == TokenKind::Punct(Punct::Ellipsis) => {
                            (modifiers, ty, Some(varargs), name, dims)
                        }
                        [
                            Element::Node(modifiers),
                            Element::Node(ty),
                            Element::Token(name),
                            dims @ ..,
                        ] => (modifiers, ty, None, name, dims),
                        _ => return Err(Unformatted::Deferred),
                    };
                    self.declare_one(
                        Declaration::Local,
                        field_annotation_direction(modifiers),
                        Some(modifiers),
                        ty,
                        varargs,
                        name,
                        dims,
                        None,
                        None,
                    )?;
                }
            }
        }
        self.builder.add(CLOSE)?;
        self.builder.add(SPACE)?;
        self.token(arrow, ZERO, None)?;
        if let Some(point) = self.hug_points.remove(&std::ptr::from_ref(node).addr()) {
            self.builder.add(Op::HugPoint(point))?;
        }
        match body.kind == NodeKind::Block {
            true => {
                self.builder.add(OPEN_ZERO)?;
                self.builder.add(SPACE)?;
                self.block(body, Collapse::Empty, BlankLine::No, BlankLine::No)?;
            }
            false => {
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.builder.add(SPACE_BREAK)?;
                self.scan(body)?;
            }
        }
        self.builder.add(CLOSE)
    }

    pub(super) fn type_argument_list(
        &mut self,
        type_arguments: &'a Node,
        opener: Op<'static>,
    ) -> Result<(), Unformatted> {
        let [Element::Token(open), items @ .., Element::Token(close)] =
            type_arguments.children.as_slice()
        else {
            return Err(Unformatted::Deferred);
        };
        self.token(open, ZERO, None)?;
        self.builder.add(opener)?;
        self.builder.add(Op::Fence)?;
        for item in items {
            match item {
                Element::Token(comma) => {
                    self.token(comma, ZERO, None)?;
                    self.builder.add(FILL_SPACE)?;
                }
                Element::Node(argument) => self.scan(argument)?,
            }
        }
        self.builder.add(CLOSE)?;
        self.token(close, ZERO, None)
    }

    pub(super) fn method_reference(&mut self, node: &'a Node) -> Result<(), Unformatted> {
        let [Element::Node(base), Element::Token(colons), rest @ ..] = node.children.as_slice()
        else {
            return Err(Unformatted::Deferred);
        };
        let (type_arguments, name) = match rest {
            [Element::Token(name)] => (None, name),
            [Element::Node(type_arguments), Element::Token(name)] => (Some(type_arguments), name),
            _ => return Err(Unformatted::Deferred),
        };
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.scan(base)?;
        self.builder.add(BREAK)?;
        self.token(colons, ZERO, None)?;
        if let Some(type_arguments) = type_arguments {
            self.type_argument_list(type_arguments, OPEN_PLUS_FOUR)?;
        }
        self.token(name, ZERO, None)?;
        self.builder.add(CLOSE)
    }

    fn argument_list(
        &mut self,
        items: &[Indexed<'a>],
        commas: &[&'a Token],
        opener: Op<'static>,
    ) -> Result<(), Unformatted> {
        self.builder.add(opener)?;
        let expressions: Vec<&'a Node> = items
            .iter()
            .map(|item| match item {
                Indexed::Node(node) | Indexed::Typed(_, node) => *node,
            })
            .collect();
        let mode = match self.short_items(&expressions)? {
            Items::Short => BreakMode::Fill,
            Items::Long => BreakMode::Unified,
        };
        for (index, item) in items.iter().enumerate() {
            if index > 0 {
                self.token(
                    commas.get(index - 1).ok_or(Unformatted::Deferred)?,
                    ZERO,
                    None,
                )?;
                self.builder.add(Op::Break {
                    mode,
                    flat: " ",
                    plus_indent: ZERO,
                    tag: None,
                })?;
            }
            self.expressed(item)?;
        }
        self.builder.add(CLOSE)
    }

    pub(super) fn short_items(&self, expressions: &[&'a Node]) -> Result<Items, Unformatted> {
        for expression in expressions {
            if self.actual_size(expression)? >= 10 {
                return Ok(Items::Long);
            }
        }
        Ok(Items::Short)
    }

    pub(super) fn binary(&mut self, node: &'a Node) -> Result<(), Unformatted> {
        let precedence = |visitor: &Self, node: &Node| match node.children.as_slice() {
            [Element::Node(_), operator @ .., Element::Node(_)]
                if node.kind == NodeKind::Binary =>
            {
                let text: String = operator
                    .iter()
                    .filter_map(|element| match element {
                        Element::Token(token) => {
                            Some(visitor.decoded.decoded(token.start, token.end))
                        }
                        Element::Node(_) => None,
                    })
                    .collect();
                match text.as_str() {
                    "||" => Some(4),
                    "&&" => Some(5),
                    "|" => Some(6),
                    "^" => Some(7),
                    "&" => Some(8),
                    "==" | "!=" => Some(9),
                    "<" | ">" | "<=" | ">=" => Some(10),
                    "<<" | ">>" | ">>>" => Some(11),
                    "+" | "-" => Some(12),
                    "*" | "/" | "%" => Some(13),
                    _ => None,
                }
            }
            _ => None,
        };
        let level = precedence(self, node).ok_or(Unformatted::Deferred)?;
        let mut operands: Vec<&Node> = Vec::new();
        let mut operators: Vec<&[Element]> = Vec::new();
        let mut pending: Vec<Result<&Node, &[Element]>> = vec![Ok(node)];
        while let Some(work) = pending.pop() {
            match work {
                Err(operator) => operators.push(operator),
                Ok(current) if precedence(self, current) == Some(level) => {
                    let [Element::Node(left), operator @ .., Element::Node(right)] =
                        current.children.as_slice()
                    else {
                        return Err(Unformatted::Deferred);
                    };
                    pending.push(Ok(right));
                    pending.push(Err(operator));
                    pending.push(Ok(left));
                }
                Ok(operand) => operands.push(operand),
            }
        }
        let mode = match self.short_items(&operands)? {
            Items::Short => BreakMode::Fill,
            Items::Long => BreakMode::Unified,
        };
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.scan(operands.first().ok_or(Unformatted::Deferred)?)?;
        for (operator, operand) in operators.iter().zip(&operands[1..]) {
            self.builder.add(Op::Break {
                mode,
                flat: " ",
                plus_indent: ZERO,
                tag: None,
            })?;
            for token in operator.iter() {
                let Element::Token(token) = token else {
                    return Err(Unformatted::Deferred);
                };
                self.token(token, ZERO, None)?;
            }
            self.builder.add(SPACE)?;
            self.scan(operand)?;
        }
        self.builder.add(CLOSE)
    }

    pub(super) fn array_initializer(
        &mut self,
        node: &'a Node,
        annotation_distance: Option<usize>,
    ) -> Result<(), Unformatted> {
        let [Element::Token(open), inner @ .., Element::Token(close)] = node.children.as_slice()
        else {
            return Err(Unformatted::Deferred);
        };
        let expressions: Vec<&'a Node> = inner
            .iter()
            .filter_map(|child| match child {
                Element::Node(expression) => Some(expression),
                Element::Token(_) => None,
            })
            .collect();
        let commas: Vec<&'a Token> = inner
            .iter()
            .filter_map(|child| match child {
                Element::Token(comma) => Some(comma),
                Element::Node(_) => None,
            })
            .collect();
        let braced = Braced {
            open,
            commas,
            close,
            expressions,
            trailing_comma: matches!(inner.last(), Some(Element::Token(_))),
        };
        self.array_layout(
            braced,
            annotation_distance,
            |visitor, _, element, nested| visitor.element(element, nested),
        )
    }

    pub(super) fn array_layout<V>(
        &mut self,
        braced: Braced<'a>,
        annotation_distance: Option<usize>,
        visit: V,
    ) -> Result<(), Unformatted>
    where
        V: Fn(&mut Self, usize, &'a Node, Option<usize>) -> Result<(), Unformatted>,
    {
        let Braced {
            open,
            commas,
            close,
            expressions,
            trailing_comma,
        } = braced;
        let nested = annotation_distance.map(|distance| distance + 1);
        if expressions.is_empty() {
            self.token(open, ZERO, Some(PLUS_TWO))?;
            for comma in &commas {
                self.token(comma, ZERO, None)?;
            }
            return self.token(close, PLUS_TWO, None);
        }
        let cells: Result<Vec<Cell>, Unformatted> = expressions
            .iter()
            .map(|expression| self.node_cell(expression))
            .collect();
        match Self::tabular(&cells?) {
            Table::Rows(columns) => {
                self.builder.add(OPEN_PLUS_TWO)?;
                self.token(open, ZERO, None)?;
                self.builder.add(FORCED)?;
                for (row, items) in expressions.chunks(columns).enumerate() {
                    if row > 0 {
                        self.builder.add(FORCED)?;
                    }
                    let array = matches!(
                        items[0].kind,
                        NodeKind::ArrayInitializer
                            | NodeKind::ElementValueArray
                            | NodeKind::NewArray
                    );
                    match array || columns == 1 {
                        true => self.builder.add(OPEN_ZERO)?,
                        false => self.builder.add(OPEN_PLUS_FOUR)?,
                    }
                    for (column, item) in items.iter().enumerate() {
                        let position = row * columns + column;
                        if column > 0 {
                            self.token(
                                commas.get(position - 1).ok_or(Unformatted::Deferred)?,
                                ZERO,
                                None,
                            )?;
                            self.builder.add(FILL_SPACE)?;
                        }
                        visit(self, position, item, nested)?;
                    }
                    if let Some(comma) = commas.get(row * columns + items.len() - 1) {
                        self.token(comma, ZERO, None)?;
                    }
                    self.builder.add(CLOSE)?;
                }
                self.builder.add(Op::Break {
                    mode: BreakMode::Unified,
                    flat: "",
                    plus_indent: MINUS_TWO,
                    tag: None,
                })?;
                self.builder.add(CLOSE)?;
                self.token(close, PLUS_TWO, None)
            }
            Table::No => {
                let in_pair = annotation_distance == Some(1);
                let items = self.short_items(&expressions)?;
                let mode = match items {
                    Items::Short => BreakMode::Fill,
                    Items::Long => BreakMode::Unified,
                };
                let own_line = match (items, in_pair) {
                    (Items::Short, _) | (Items::Long, false) => true,
                    (Items::Long, true) => false,
                };
                self.builder.add(OPEN_PLUS_TWO)?;
                self.token(open, ZERO, Some(PLUS_TWO))?;
                let first = match trailing_comma {
                    true => BreakMode::Forced,
                    false => BreakMode::Unified,
                };
                self.builder.add(Op::Break {
                    mode: first,
                    flat: "",
                    plus_indent: ZERO,
                    tag: None,
                })?;
                if own_line {
                    self.builder.add(OPEN_ZERO)?;
                }
                for (index, expression) in expressions.iter().enumerate() {
                    if index > 0 {
                        self.token(
                            commas.get(index - 1).ok_or(Unformatted::Deferred)?,
                            ZERO,
                            None,
                        )?;
                        self.builder.add(Op::Break {
                            mode,
                            flat: " ",
                            plus_indent: ZERO,
                            tag: None,
                        })?;
                    }
                    visit(self, index, expression, nested)?;
                }
                if let (true, Some(comma)) = (trailing_comma, commas.last()) {
                    self.token(comma, ZERO, None)?;
                }
                if own_line {
                    self.builder.add(CLOSE)?;
                }
                self.builder.add(Op::Break {
                    mode: BreakMode::Unified,
                    flat: "",
                    plus_indent: MINUS_TWO,
                    tag: None,
                })?;
                self.builder.add(CLOSE)?;
                self.token(close, PLUS_TWO, None)
            }
        }
    }

    pub(super) fn element(
        &mut self,
        element: &'a Node,
        annotation_distance: Option<usize>,
    ) -> Result<(), Unformatted> {
        match matches!(
            element.kind,
            NodeKind::ArrayInitializer | NodeKind::ElementValueArray
        ) {
            true => self.array_initializer(element, annotation_distance),
            false => self.scan(element),
        }
    }

    fn actual_column(&self, start: usize) -> Result<usize, Unformatted> {
        let tokens = &self.builder.input.tokens;
        let index = tokens
            .partition_point(|token| token.tok.position <= start)
            .checked_sub(1)
            .ok_or(Unformatted::Deferred)?;
        let token = &tokens[index];
        Ok(token
            .before
            .iter()
            .take_while(|tok| !self.source[tok.position..token.tok.position].contains('\n'))
            .filter(|tok| {
                matches!(tok.kind, super::super::input::TokKind::Comment(..))
                    && tok.position < token.tok.position
            })
            .min_by_key(|tok| tok.position)
            .map_or(token.tok.column, |tok| tok.column))
    }

    fn node_cell(&self, node: &Node) -> Result<Cell, Unformatted> {
        let item = match (node.kind, node.children.as_slice()) {
            (NodeKind::Unary, [_, Element::Node(operand)])
            | (NodeKind::Postfix, [Element::Node(operand), _]) => operand,
            (NodeKind::Unary | NodeKind::Postfix, _)
            | (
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
                | NodeKind::FieldAccess
                | NodeKind::MethodCall
                | NodeKind::Arguments
                | NodeKind::NewClass
                | NodeKind::NewArray
                | NodeKind::ArrayInitializer
                | NodeKind::ArrayAccess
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
                _,
            ) => node,
        };
        Ok(Cell {
            column: self.actual_column(self.span(node)?.0)?,
            length: node_length(node),
            kind: self.expression_kind(item),
        })
    }

    fn tabular(cells: &[Cell]) -> Table {
        if cells.is_empty() {
            return Table::No;
        }
        let start = cells[0].column;
        let mut rows: Vec<&[Cell]> = Vec::new();
        let mut index = 0;
        while index < cells.len() {
            if cells[index].column != start {
                return Table::No;
            }
            let from = index;
            index += 1;
            while index < cells.len() && cells[index].column > start {
                index += 1;
            }
            let row = &cells[from..index];
            if rows.is_empty()
                && (index == cells.len() || row.iter().map(|cell| cell.length).sum::<usize>() <= 1)
            {
                return Table::No;
            }
            rows.push(row);
        }
        let parallel = |column: usize, at_least: usize| {
            let mut counts: Vec<(ExpressionKind, usize)> = Vec::new();
            for row in &rows {
                let Some(item) = row.get(column) else {
                    continue;
                };
                let key = item.kind;
                match counts.iter_mut().find(|(existing, _)| *existing == key) {
                    Some((_, count)) => *count += 1,
                    None => counts.push((key, 1)),
                }
            }
            counts.iter().any(|(_, count)| *count >= at_least)
        };
        let width = rows[0].len();
        if !parallel(0, rows.len()) {
            return Table::No;
        }
        for column in 1..width {
            if !parallel(column, rows.len() / 2 + 1) {
                return Table::No;
            }
        }
        if rows.len() == 2 {
            return match width == rows[1].len() {
                true => Table::Rows(width),
                false => Table::No,
            };
        }
        if rows[1..rows.len() - 1].iter().any(|row| row.len() != width)
            || width < rows[rows.len() - 1].len()
        {
            return Table::No;
        }
        Table::Rows(width)
    }

    fn expression_kind(&self, node: &Node) -> ExpressionKind {
        let first_token = node.children.iter().find_map(|child| match child {
            Element::Token(token) => Some(token),
            Element::Node(_) => None,
        });
        let operator = |kind: NodeKind| {
            first_token.map_or(ExpressionKind::Other(kind), |token| {
                ExpressionKind::Operator(kind, token.kind)
            })
        };
        match node.kind {
            NodeKind::Literal => {
                let Some(token) = first_token else {
                    return ExpressionKind::Other(NodeKind::Literal);
                };
                ExpressionKind::Literal(literal(self.source, token))
            }
            NodeKind::Unary => match node.children.as_slice() {
                [Element::Token(minus), Element::Node(literal)]
                    if &self.source[minus.start..minus.end] == "-"
                        && matches!(
                            literal.children.as_slice(),
                            [Element::Token(Token { kind: TokenKind::IntegerLiteral, start, .. })]
                                if matches!(self.source.as_bytes()[*start], b'1'..=b'9')
                        ) =>
                {
                    self.expression_kind(literal)
                }
                _ => operator(NodeKind::Unary),
            },
            NodeKind::Binary | NodeKind::Assignment | NodeKind::Postfix => operator(node.kind),
            NodeKind::Name => ExpressionKind::Identifier,
            NodeKind::This | NodeKind::Super => match node.children.as_slice() {
                [Element::Token(_)] => ExpressionKind::Identifier,
                _ => ExpressionKind::MemberSelect,
            },
            NodeKind::FieldAccess | NodeKind::ClassLiteral => ExpressionKind::MemberSelect,
            NodeKind::ArrayInitializer | NodeKind::ElementValueArray | NodeKind::NewArray => {
                ExpressionKind::NewArray
            }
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
            | NodeKind::MethodCall
            | NodeKind::Arguments
            | NodeKind::NewClass
            | NodeKind::ArrayAccess
            | NodeKind::InstanceOf
            | NodeKind::Conditional
            | NodeKind::Lambda
            | NodeKind::LambdaParameters
            | NodeKind::MethodReference
            | NodeKind::Cast
            | NodeKind::Parenthesized
            | NodeKind::SwitchExpr
            | NodeKind::TypePattern
            | NodeKind::RecordPattern
            | NodeKind::MatchAllPattern => ExpressionKind::Other(node.kind),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Argued, Bodied, ExpressionKind, Literal, Lone, listed, lone, node_length, operation_start,
        parallel_kind, row_length,
    };
    use crate::lexer::token::{Punct, TokenKind};
    use crate::parser::blocks::{BlockStatement, Executable, Statement};
    use crate::parser::compilation_unit::Item;
    use crate::parser::creators::Created;
    use crate::parser::declarations::{Body, Initializer, Member};
    use crate::parser::operators::{Operand, Operation};
    use crate::parser::selectors::Head;
    use crate::parser::syntax::{Element, Node, NodeKind};

    #[test]
    fn when_node_length_with_each_array_creation_then_returns_its_initializer_count() {
        let cases = [
            ("Object a = new int[1];", 1),
            ("Object a = new int[] {};", 0),
            ("Object a = new int[] {,};", 0),
            ("Object a = new int[] {1, 2};", 2),
            ("Object a = new int[][] {{1}, {}};", 1),
            ("Object a = new int[][] {{1, 2}, {3}};", 3),
        ];
        for (source, length) in cases {
            let root = Node::from(&crate::parser::parse(source).unwrap());
            let mut pending = vec![&root];
            let creation = std::iter::from_fn(|| {
                let node = pending.pop()?;
                pending.extend(node.children.iter().rev().filter_map(|child| match child {
                    Element::Node(child) => Some(child),
                    Element::Token(_) => None,
                }));
                Some(node)
            })
            .find(|node| node.kind == NodeKind::NewArray)
            .unwrap();

            assert_eq!(node_length(creation), length, "{source}");
        }
    }

    #[test]
    fn when_lone_with_each_argument_list_then_returns_its_only_lambda_and_body() {
        let cases = [
            ("Object o = new B(x);", "other"),
            ("Object o = new B(() -> {}.f());", "other"),
            ("Object o = new B(() -> {});", "block"),
            ("Object o = new B(x -> x);", "expression"),
        ];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).unwrap();
            let root = Node::from(&unit);
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{source}");
            };
            let Member::Field(field) = member.as_ref() else {
                panic!("{source}");
            };
            let Some((_, Initializer::Expression(assigned))) = &field.declarators.first.initializer
            else {
                panic!("{source}");
            };
            let Operation::Operand(Operand::Headed(head, _)) = &assigned.target.condition else {
                panic!("{source}");
            };
            let Head::Created(creator) = head.as_ref() else {
                panic!("{source}");
            };
            let Created::Class(instance) = &creator.created else {
                panic!("{source}");
            };
            let mut pending = vec![&root];
            let arguments = std::iter::from_fn(|| {
                let node = pending.pop()?;
                pending.extend(node.children.iter().rev().filter_map(|child| match child {
                    Element::Node(child) => Some(child),
                    Element::Token(_) => None,
                }));
                Some(node)
            })
            .find(|node| node.kind == NodeKind::Arguments)
            .unwrap();
            let typed = listed(&Argued::Typed(&instance.call, arguments)).unwrap();
            let node = listed(&Argued::Node(arguments)).unwrap();

            let read: Vec<&str> = [lone(&typed.items), lone(&node.items)]
                .into_iter()
                .map(|lone| match lone {
                    Lone::Lambda(_, Bodied::Block) => "block",
                    Lone::Lambda(_, Bodied::Expression) => "expression",
                    Lone::Other => "other",
                })
                .collect();

            assert_eq!(read, [expected, expected], "{source}");
        }
    }

    #[test]
    fn when_parallel_kind_with_each_argument_then_returns_its_start_kind_and_row_length() {
        let other = ExpressionKind::Other;
        let cases = [
            ("x = @A a::m;", "@A", other(NodeKind::MethodReference), 1),
            ("a.@A b.c();", "a.@A", other(NodeKind::MethodCall), 1),
            ("x = (int) a;", "(int)", other(NodeKind::Cast), 1),
            ("x = y -> y;", "y ->", other(NodeKind::Lambda), 1),
            ("x = (y) -> y;", "(y)", other(NodeKind::Lambda), 1),
            ("x = (int y) -> y;", "(int y)", other(NodeKind::Lambda), 1),
            ("x = int.class;", "int.", ExpressionKind::MemberSelect, 1),
            ("x = void.class;", "void.", ExpressionKind::MemberSelect, 1),
            ("x = A[].class;", "A[]", ExpressionKind::MemberSelect, 1),
            ("x = A.class;", "A.", ExpressionKind::MemberSelect, 1),
            ("x = a;", "a;", ExpressionKind::Identifier, 1),
            ("x = a.b;", "a.b", ExpressionKind::MemberSelect, 1),
            ("x = a.b();", "a.b", other(NodeKind::MethodCall), 1),
            ("x = a.<T>f();", "a.", other(NodeKind::MethodCall), 1),
            ("x = a[0];", "a[", other(NodeKind::ArrayAccess), 1),
            ("x = a.B.this;", "a.B", ExpressionKind::MemberSelect, 1),
            ("x = a.B.super.f();", "a.B", other(NodeKind::MethodCall), 1),
            (
                "x = a.B.super::f;",
                "a.B",
                other(NodeKind::MethodReference),
                1,
            ),
            ("x = a.new B();", "a.new", other(NodeKind::NewClass), 1),
            ("x = a.b::c;", "a.b", other(NodeKind::MethodReference), 1),
            ("x = A<B>::m;", "A<B>", other(NodeKind::MethodReference), 1),
            ("x = A[]::new;", "A[]", other(NodeKind::MethodReference), 1),
            (
                "x = int[]::new;",
                "int[]",
                other(NodeKind::MethodReference),
                1,
            ),
            ("x = (a);", "(a)", other(NodeKind::Parenthesized), 1),
            ("x = (a).b;", "(a).b", ExpressionKind::MemberSelect, 1),
            ("x = 1;", "1;", ExpressionKind::Literal(Literal::Int), 1),
            ("x = 1L;", "1L", ExpressionKind::Literal(Literal::Long), 1),
            ("x = -1;", "-1", ExpressionKind::Literal(Literal::Int), 1),
            (
                "x = 1.0f;",
                "1.0f",
                ExpressionKind::Literal(Literal::Float),
                1,
            ),
            (
                "x = 1.0;",
                "1.0",
                ExpressionKind::Literal(Literal::Double),
                1,
            ),
            (
                "x = true;",
                "true",
                ExpressionKind::Literal(Literal::Boolean),
                1,
            ),
            ("x = 'c';", "'c'", ExpressionKind::Literal(Literal::Char), 1),
            (
                "x = \"s\";",
                "\"s\"",
                ExpressionKind::Literal(Literal::String),
                1,
            ),
            (
                "x = null;",
                "null",
                ExpressionKind::Literal(Literal::Null),
                1,
            ),
            ("x = this;", "this", ExpressionKind::Identifier, 1),
            ("this(y);", "this(", other(NodeKind::MethodCall), 1),
            ("<T>this(y);", "<T>", other(NodeKind::MethodCall), 1),
            ("super(y);", "super(", other(NodeKind::MethodCall), 1),
            ("x = super.f;", "super.f", ExpressionKind::MemberSelect, 1),
            ("x = super.f();", "super.f", other(NodeKind::MethodCall), 1),
            (
                "x = super::f;",
                "super::",
                other(NodeKind::MethodReference),
                1,
            ),
            ("x = new B();", "new B", other(NodeKind::NewClass), 1),
            ("x = new int[1];", "new int", ExpressionKind::NewArray, 1),
            (
                "x = new int[] {1, 2};",
                "new int",
                ExpressionKind::NewArray,
                2,
            ),
            (
                "x = new int[][] {{1, 2}, {}, {3}};",
                "new int",
                ExpressionKind::NewArray,
                3,
            ),
            ("x = new int[] {};", "new int", ExpressionKind::NewArray, 0),
            ("x = new int[] {,};", "new int", ExpressionKind::NewArray, 0),
            (
                "x = new int[] {1, 2}.length;",
                "new int",
                ExpressionKind::MemberSelect,
                1,
            ),
            (
                "x = switch (a) { default -> 1; };",
                "switch",
                other(NodeKind::SwitchExpr),
                1,
            ),
            ("x = -a;", "-a", ExpressionKind::Identifier, 1),
            ("x = a++;", "a++", ExpressionKind::Identifier, 1),
            (
                "x = - -a;",
                "- -a",
                ExpressionKind::Operator(NodeKind::Unary, TokenKind::Punct(Punct::Minus)),
                1,
            ),
            (
                "x = -a++;",
                "-a++",
                ExpressionKind::Operator(NodeKind::Postfix, TokenKind::Punct(Punct::PlusPlus)),
                1,
            ),
            (
                "x = a + b;",
                "a + b",
                ExpressionKind::Operator(NodeKind::Binary, TokenKind::Punct(Punct::Plus)),
                1,
            ),
            (
                "x = y += 1;",
                "y +=",
                ExpressionKind::Operator(NodeKind::Assignment, TokenKind::Punct(Punct::PlusEq)),
                1,
            ),
            (
                "x = a instanceof B;",
                "a instanceof",
                other(NodeKind::InstanceOf),
                1,
            ),
            ("x = a ? b : c;", "a ?", other(NodeKind::Conditional), 1),
            ("x = f()[0];", "f()", other(NodeKind::ArrayAccess), 1),
            ("x = f().super();", "f()", other(NodeKind::MethodCall), 1),
            ("x = f().new B();", "f()", other(NodeKind::NewClass), 1),
            ("x = f().g;", "f()", ExpressionKind::MemberSelect, 1),
            ("x = f().g();", "f()", other(NodeKind::MethodCall), 1),
        ];
        for (statement, start, kind, length) in cases {
            let source = format!("void m() {{ {statement} }}");
            let unit = crate::parser::parse(&source).unwrap();
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{statement}");
            };
            let Member::Method(method) = member.as_ref() else {
                panic!("{statement}");
            };
            let Body::Block(block) = &method.body else {
                panic!("{statement}");
            };
            let [
                BlockStatement::Read(Statement::Executable(Executable::Expression {
                    expression,
                    ..
                })),
            ] = block.statements.as_slice()
            else {
                panic!("{statement}");
            };
            let argument = match &expression.0.value {
                Some((_, value)) => value.as_ref(),
                None => expression.0.as_ref(),
            };

            let started = operation_start(&argument.target.condition);

            assert!(source[started.start..].starts_with(start), "{statement}");
            assert!(parallel_kind(&source, argument) == kind, "{statement}");
            assert_eq!(row_length(argument), length, "{statement}");
        }
    }
}
