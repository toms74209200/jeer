use super::control::{Simple, SimpleStatement};
use super::declarations::{Flag, Scope, VariableType};
use super::grammar::{
    AT, Accept, Ahead, Alt, Bridged, COMMA, Cut, DOT, Earlier, Failure, Grammar, Here, IDENTIFIER,
    Input, Is, LEFT_BRACE, LEFT_BRACKET, Legacy, Lexeme, Many, Map, Message, Miss, Name, Not,
    OneOf, Opt, Peek, Proposition, RIGHT_BRACE, RIGHT_BRACKET, Ran, Reason, Rule, SEMICOLON, Seq,
    Word, Woven, bridged,
};
use super::instanceof::{TypeRest, TypeRestGrammar};
use super::names::BracketsTail;
use super::operators::{Assignment, Expression, STATEMENT_OPERAND, UNARY};
use super::projection::{Construct, Piece, Term, Tree, project};
use super::syntax::{Element, Node, NodeKind};
use super::types::{
    ANNOTATIONS, Arguments, Base, BaseKind, ClassType, DIMENSIONS, Member, PRIMITIVE, TYPE,
    TYPE_OR_VOID, Type, TypeArguments, TypeOrVoid,
};
use super::{Expected, ParseError, Parsed, Parser};
use crate::lexer::token::{Keyword, Punct, Token, TokenKind};

type Spot = (usize, Option<Token>);

type Segment = (Lexeme, (Vec<Woven>, Lexeme));

pub(super) enum Modifiers {
    Absent,
    Read(Woven),
}

pub(super) struct LocalVariable {
    pub(super) modifiers: Modifiers,
    pub(super) ty: TypeOrVoid,
    pub(super) declarators: Bridged<Vec<Element>>,
}

pub(super) struct StatementExpression(Term);

impl From<StatementExpression> for Piece {
    fn from(expression: StatementExpression) -> Self {
        expression.0.into()
    }
}

pub(super) struct StatementExpressions {
    pub(super) first: StatementExpression,
    pub(super) rest: Vec<(Lexeme, StatementExpression)>,
}

pub(super) enum ForInit {
    Empty,
    Variable(Box<LocalVariable>),
    Expressions(Box<StatementExpressions>),
}

pub(super) enum ForStart {
    Each(Box<LocalVariable>),
    Init(ForInit),
}

pub(super) enum ForUpdate {
    Empty,
    Expressions(Box<StatementExpressions>),
}

pub(super) enum Resource {
    Variable(Box<LocalVariable>),
    Expression(Term),
    Type(Box<ClassType<TypeArguments>>),
}

pub(super) struct Labeled {
    pub(super) label: Lexeme,
    pub(super) colon: Lexeme,
    pub(super) statement: EmbeddedStatement,
}

pub(super) enum Executable {
    Labeled(Box<Labeled>),
    Expression {
        expression: StatementExpression,
        semicolon: Lexeme,
    },
}

pub(super) enum Statement {
    Class {
        declaration: Woven,
        at: Spot,
    },
    Variable {
        variable: Box<LocalVariable>,
        semicolon: Lexeme,
        at: Spot,
    },
    Executable(Executable),
}

pub(super) enum EmbeddedStatement {
    Simple(Box<Simple>),
    Executable(Executable),
}

pub(super) enum BlockStatement {
    Simple(Box<Simple>),
    Read(Statement),
}

pub(super) struct Block {
    pub(super) open: Lexeme,
    pub(super) statements: Vec<BlockStatement>,
    pub(super) close: Lexeme,
}

#[derive(Clone, Copy)]
pub(super) enum Embedding {
    Block,
    Rule,
}

enum Decision {
    Type,
    Label,
    Select,
    Expression,
}

enum Expressed {
    Statement,
    Other,
}

enum Sealing {
    Local,
    Other,
}

const BLOCK_END: OneOf = OneOf(&[
    TokenKind::Punct(Punct::RBrace),
    TokenKind::Keyword(Keyword::Case),
    TokenKind::Keyword(Keyword::Default),
]);

pub(super) const LAX_IDENTIFIER: OneOf = OneOf(&[
    TokenKind::Identifier,
    TokenKind::Keyword(Keyword::Underscore),
    TokenKind::Keyword(Keyword::Assert),
    TokenKind::Keyword(Keyword::Enum),
]);

const ARROW: OneOf = OneOf(&[TokenKind::Punct(Punct::Arrow)]);

const LESS_THAN: OneOf = OneOf(&[TokenKind::Punct(Punct::Lt)]);

const COLON_COLON: OneOf = OneOf(&[TokenKind::Punct(Punct::ColonColon)]);

const COLON: OneOf = OneOf(&[TokenKind::Punct(Punct::Colon)]);

const SUFFIX_START: OneOf = OneOf(&[
    TokenKind::Punct(Punct::Dot),
    TokenKind::Punct(Punct::ColonColon),
]);

const OPEN_BRACKET: OneOf = OneOf(&[TokenKind::Punct(Punct::LBracket)]);

const CLOSE_BRACKET: OneOf = OneOf(&[TokenKind::Punct(Punct::RBracket)]);

const CLASS_KEYWORD: OneOf = OneOf(&[
    TokenKind::Keyword(Keyword::Class),
    TokenKind::Keyword(Keyword::Interface),
    TokenKind::Keyword(Keyword::Enum),
]);

const INTERFACE: OneOf = OneOf(&[TokenKind::Keyword(Keyword::Interface)]);

const MODIFIERS: Legacy = Legacy(|parser| parser.modifiers_node().map(|(_, node)| node));

const LOCAL_CLASS: Legacy = Legacy(|parser| {
    let mut modifiers = Vec::new();
    parser.modifiers(&mut modifiers)?;
    parser.type_declaration(modifiers)
});

fn sealing(input: Input) -> Sealing {
    let parser = Parser {
        scan: input.scan,
        pos: input.pos,
        raw: 0,
        split: input.split,
    };
    let sealed = parser
        .sealed_modifier()
        .map(|(next, flag)| (parser.kind(next), parser.kind(next + 1), flag));
    match sealed {
        Some((TokenKind::Punct(Punct::At), after, flag))
            if flag == Flag::NonSealed || after != TokenKind::Keyword(Keyword::Interface) =>
        {
            Sealing::Local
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
        )) => Sealing::Local,
        Some(_) | None => Sealing::Other,
    }
}

#[derive(Clone, Copy)]
struct Classify;

impl Grammar for Classify {
    type Output = Decision;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Decision> {
        let ending = Alt(
            Map(Peek(SUFFIX_START), |()| Decision::Expression),
            Map(Here, |_| Decision::Type),
        );
        let primitive = Map(
            Seq(
                PRIMITIVE,
                Seq(
                    DIMENSIONS,
                    Seq(BracketsTail(Message::IllegalStartOfExpression), ending),
                ),
            ),
            |(_, (_, ((), decision)))| decision,
        );
        let array = Map(
            Seq(
                Peek(Ahead(ANNOTATIONS, Ahead(OPEN_BRACKET, CLOSE_BRACKET))),
                Seq(
                    Seq(ANNOTATIONS, Seq(LEFT_BRACKET, RIGHT_BRACKET)),
                    Seq(
                        DIMENSIONS,
                        Seq(BracketsTail(Message::IllegalStartOfExpression), ending),
                    ),
                ),
            ),
            |((), (_, (_, ((), decision))))| decision,
        );
        let after = Alt(
            array,
            Alt(
                Alt(
                    Map(
                        Seq(
                            Peek(LESS_THAN),
                            Seq(
                                Opt(Arguments),
                                Seq(
                                    TypeRestGrammar,
                                    Alt(
                                        Map(Peek(COLON_COLON), |()| Decision::Expression),
                                        Map(Here, |_| Decision::Type),
                                    ),
                                ),
                            ),
                        ),
                        |((), (_, (rest, decision))): ((), (_, (TypeRest, Decision)))| match (
                            rest.bracketed,
                            decision,
                        ) {
                            (Some(_), Decision::Expression) => Decision::Expression,
                            (_, _) => Decision::Type,
                        },
                    ),
                    Map(Peek(LAX_IDENTIFIER), |()| Decision::Type),
                ),
                Alt(
                    Map(Peek(COLON), |()| Decision::Label),
                    Map(Here, |_| Decision::Expression),
                ),
            ),
        );
        let segments = Many(Map(
            Seq(
                Peek(Ahead(DOT, Alt(AT, IDENTIFIER))),
                Seq(DOT, Seq(ANNOTATIONS, Name)),
            ),
            |((), segment)| segment,
        ));
        let named = Map(
            Seq(Name, Seq(segments, after)),
            |(_, (segments, decision)): (Lexeme, (Vec<Segment>, Decision))| match (
                segments.is_empty(),
                decision,
            ) {
                (false, Decision::Label) => Decision::Select,
                (_, decision) => decision,
            },
        );
        Alt(
            primitive,
            Alt(
                Map(Peek(Ahead(LAX_IDENTIFIER, ARROW)), |()| {
                    Decision::Expression
                }),
                Alt(named, Map(Here, |_| Decision::Expression)),
            ),
        )
        .run(input)
    }
}

fn type_position(ty: &Type) -> Earlier {
    match (ty.dimensions.first(), &ty.base.kind) {
        (Some(dimension), BaseKind::Primitive(_)) => Earlier::Lexeme(dimension.open.at),
        (Some(dimension), BaseKind::Class(_)) => dimension
            .annotations
            .first()
            .map_or(Earlier::Lexeme(dimension.open.at), |annotation| {
                Earlier::Token(annotation.start)
            }),
        (None, BaseKind::Primitive(keyword)) => Earlier::Lexeme(keyword.at),
        (None, BaseKind::Class(class)) => match class.members.last() {
            Some(Member {
                arguments: Some(arguments),
                ..
            }) => Earlier::Lexeme(arguments.open.at),
            Some(Member {
                annotations, dot, ..
            }) => annotations
                .first()
                .map_or(Earlier::Lexeme(dot.at), |annotation| {
                    Earlier::Token(annotation.start)
                }),
            None => Earlier::Lexeme(
                class
                    .arguments
                    .as_ref()
                    .map_or(class.name.lexeme, |arguments| arguments.open)
                    .at,
            ),
        },
    }
}

fn term_position(term: &Term, start: usize) -> Earlier {
    match term {
        Term::Tree(Tree {
            kind: NodeKind::MethodReference | NodeKind::Lambda,
            ..
        })
        | Term::Node(_)
        | Term::Leaf(_) => Earlier::Lexeme(start),
        Term::Tree(Tree {
            kind: NodeKind::MethodCall,
            children,
        }) => children
            .iter()
            .fold(Earlier::Lexeme(start), |at, piece| match piece {
                Piece::Woven(arguments) => Earlier::Token(arguments.start),
                Piece::Token(_) | Piece::Split(_) | Piece::Tree(_) | Piece::Element(_) => at,
            }),
        Term::Tree(Tree {
            kind: NodeKind::ClassType,
            children,
        }) => children
            .iter()
            .rev()
            .take_while(|piece| {
                !matches!(piece, Piece::Token(dot) if dot.token.kind == TokenKind::Punct(Punct::Dot))
            })
            .filter_map(|piece| match piece {
                Piece::Woven(annotation) => Some(Earlier::Token(annotation.start)),
                Piece::Token(_) | Piece::Split(_) | Piece::Tree(_) | Piece::Element(_) => None,
            })
            .last()
            .unwrap_or(Earlier::Lexeme(start)),
        Term::Tree(Tree { children, .. }) => children
            .iter()
            .find_map(|piece| match piece {
                Piece::Token(lexeme) | Piece::Split(lexeme) => Some(Earlier::Lexeme(lexeme.at)),
                Piece::Tree(_) | Piece::Woven(_) | Piece::Element(_) => None,
            })
            .unwrap_or(Earlier::Lexeme(start)),
    }
}

fn statement_expression(term: Term, (start, split): Spot) -> Result<StatementExpression, Failure> {
    let expressed = match &term {
        Term::Tree(Tree {
            kind: NodeKind::Unary,
            children,
        }) => match children.first() {
            Some(Piece::Token(Lexeme {
                token:
                    Token {
                        kind: TokenKind::Punct(Punct::PlusPlus | Punct::MinusMinus),
                        ..
                    },
                ..
            })) => Expressed::Statement,
            _ => Expressed::Other,
        },
        Term::Tree(Tree { kind, .. })
        | Term::Node(Node { kind, .. })
        | Term::Leaf(Bridged {
            value: Node { kind, .. },
            ..
        }) => match kind {
            NodeKind::Assignment
            | NodeKind::Postfix
            | NodeKind::MethodCall
            | NodeKind::NewClass => Expressed::Statement,
            _ => Expressed::Other,
        },
    };
    match expressed {
        Expressed::Statement => Ok(StatementExpression(term)),
        Expressed::Other => Err(Failure {
            reason: Reason::Failed(Proposition {
                message: Message::NotAStatement,
                rule: Rule::Earlier(term_position(&term, start)),
                at: start,
                split,
            }),
            committed: true,
        }),
    }
}

#[derive(Clone, Copy)]
struct CheckedExpression;

impl Grammar for CheckedExpression {
    type Output = StatementExpression;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, StatementExpression> {
        let (assigned, rest) = Expression.run(input)?;
        Ok((
            statement_expression(Term::from(assigned), (input.pos, input.split))?,
            rest,
        ))
    }
}

#[derive(Clone, Copy)]
struct ExpressionStatement;

impl Grammar for ExpressionStatement {
    type Output = Statement;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Statement> {
        let (assigned, rest) = Assignment(STATEMENT_OPERAND, UNARY).run(input)?;
        let expression = statement_expression(Term::from(assigned), (input.pos, input.split))?;
        let (semicolon, rest) = SEMICOLON.run(rest)?;
        Ok((
            Statement::Executable(Executable::Expression {
                expression,
                semicolon,
            }),
            rest,
        ))
    }
}

fn declared(modifiers: Modifiers, ty: TypeOrVoid, input: Input<'_>) -> Ran<'_, LocalVariable> {
    let variable_type = VariableType::from(&ty);
    let (declarators, rest) = bridged(input, |parser| {
        let mut declarators = Vec::new();
        parser.variable_declarators(&mut declarators, variable_type, Scope::Local)?;
        Ok(declarators)
    })?;
    Ok((
        LocalVariable {
            modifiers,
            ty,
            declarators,
        },
        rest,
    ))
}

fn variable(modifiers: Modifiers, ty: TypeOrVoid, input: Input<'_>) -> Ran<'_, Statement> {
    let (variable, rest) = declared(modifiers, ty, input)?;
    let (semicolon, rest) = SEMICOLON.run(rest)?;
    Ok((
        Statement::Variable {
            variable: Box::new(variable),
            semicolon,
            at: (input.pos, input.split),
        },
        rest,
    ))
}

fn class(input: Input<'_>) -> Ran<'_, Statement> {
    let (_, after) = MODIFIERS.run(input)?;
    let (declaration, rest) = LOCAL_CLASS.run(input)?;
    Ok((
        Statement::Class {
            declaration,
            at: (after.pos, after.split),
        },
        rest,
    ))
}

#[derive(Clone, Copy)]
pub(super) struct LocalStatement(pub(super) Embedding);

impl Grammar for LocalStatement {
    type Output = Statement;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Statement> {
        let parser = Parser {
            scan: input.scan,
            pos: input.pos,
            raw: 0,
            split: input.split,
        };
        let here = (input.pos, input.split);
        let refused = |message: Message, (at, split): Spot| Failure {
            reason: Reason::Failed(Proposition {
                message,
                rule: Rule::Current,
                at,
                split,
            }),
            committed: true,
        };
        match (
            sealing(input),
            self.0,
            parser.kind(0),
            parser.text(0),
            parser.kind(1),
        ) {
            (Sealing::Local, _, _, _, _) => Err(refused(Message::SealedLocalClass, here)),
            (
                Sealing::Other,
                Embedding::Rule,
                TokenKind::Identifier,
                "yield",
                TokenKind::Identifier | TokenKind::Keyword(Keyword::Underscore),
            ) => ExpressionStatement.run(input),
            (
                Sealing::Other,
                _,
                TokenKind::Keyword(Keyword::Final) | TokenKind::Punct(Punct::At),
                _,
                _,
            ) => {
                let (modifiers, after) = MODIFIERS.run(input)?;
                let start = Alt(
                    Map(Peek(CLASS_KEYWORD), |_| ()),
                    Alt(
                        Peek(Ahead(Word("record"), IDENTIFIER)),
                        Peek(Ahead(AT, INTERFACE)),
                    ),
                );
                match start.run(after) {
                    Ok(_) => class(input),
                    Err(_) => {
                        let (ty, rest) = TYPE_OR_VOID.run(after)?;
                        variable(Modifiers::Read(modifiers), ty, rest)
                    }
                }
            }
            (
                Sealing::Other,
                _,
                TokenKind::Keyword(
                    Keyword::Abstract
                    | Keyword::Strictfp
                    | Keyword::Class
                    | Keyword::Interface
                    | Keyword::Enum,
                ),
                _,
                _,
            )
            | (Sealing::Other, _, TokenKind::Identifier, "record", TokenKind::Identifier) => {
                class(input)
            }
            (Sealing::Other, embedding, _, _, _) => match (Classify.run(input)?.0, embedding) {
                (Decision::Type, _) => {
                    let (ty, rest) = TYPE.run(input)?;
                    let tree = type_position(&ty);
                    match Peek(LAX_IDENTIFIER).run(rest) {
                        Ok(_) => variable(Modifiers::Absent, TypeOrVoid::Type(ty), rest),
                        Err(_) => Err(Failure {
                            reason: Reason::Failed(Proposition {
                                message: Message::NotAStatement,
                                rule: Rule::Earlier(tree),
                                at: input.pos,
                                split: input.split,
                            }),
                            committed: true,
                        }),
                    }
                }
                (Decision::Label, Embedding::Block) => {
                    let ((label, (colon, statement)), rest) =
                        Seq(Name, Seq(Is(Accept::Colon), Embedded)).run(input)?;
                    Ok((
                        Statement::Executable(Executable::Labeled(Box::new(Labeled {
                            label,
                            colon,
                            statement,
                        }))),
                        rest,
                    ))
                }
                (Decision::Label, Embedding::Rule)
                | (Decision::Select | Decision::Expression, _) => ExpressionStatement.run(input),
            },
        }
    }
}

fn each(modifiers: Modifiers, ty: TypeOrVoid, input: Input<'_>) -> Ran<'_, ForStart> {
    match Peek(Ahead(LAX_IDENTIFIER, Ahead(DIMENSIONS, COLON))).run(input) {
        Ok(_) => {
            let variable_type = VariableType::from(&ty);
            let (declarators, rest) = bridged(input, |parser| {
                let mut variable = Vec::new();
                parser.expect_identifier(&mut variable, Parser::missing)?;
                let shape = parser.declarator_dimensions(&mut variable)?;
                shape.declare(variable_type)?;
                Ok(variable)
            })?;
            Ok((
                ForStart::Each(Box::new(LocalVariable {
                    modifiers,
                    ty,
                    declarators,
                })),
                rest,
            ))
        }
        Err(_) => {
            let (variable, rest) = declared(modifiers, ty, input)?;
            Ok((ForStart::Init(ForInit::Variable(Box::new(variable))), rest))
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct ForInitGrammar;

impl Grammar for ForInitGrammar {
    type Output = ForStart;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ForStart> {
        let bad = Failure {
            reason: Reason::Failed(Proposition {
                message: Message::BadForInitializer,
                rule: Rule::Current,
                at: input.pos,
                split: input.split,
            }),
            committed: true,
        };
        match input.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Punct(Punct::Semicolon)) => Ok((ForStart::Init(ForInit::Empty), input)),
            Some(TokenKind::Keyword(Keyword::Final) | TokenKind::Punct(Punct::At)) => {
                let ((modifiers, ty), rest) = Seq(MODIFIERS, TYPE_OR_VOID).run(input)?;
                each(Modifiers::Read(modifiers), ty, rest)
            }
            _ => match Classify.run(input)?.0 {
                Decision::Type => {
                    let (ty, rest) = TYPE.run(input)?;
                    match (Peek(LAX_IDENTIFIER).run(rest), Peek(COLON).run(rest)) {
                        (Ok(_), _) => each(Modifiers::Absent, TypeOrVoid::Type(ty), rest),
                        (Err(_), Ok(_)) => Err(bad),
                        (Err(_), Err(_)) => Err(Failure {
                            reason: Reason::Failed(Proposition {
                                message: Message::NotAStatement,
                                rule: Rule::Earlier(type_position(&ty)),
                                at: input.pos,
                                split: input.split,
                            }),
                            committed: true,
                        }),
                    }
                }
                Decision::Label | Decision::Select => Err(bad),
                Decision::Expression => {
                    let (assigned, rest) = Assignment(STATEMENT_OPERAND, UNARY).run(input)?;
                    let first =
                        statement_expression(Term::from(assigned), (input.pos, input.split))?;
                    let (rest_expressions, rest) = Many(Seq(COMMA, CheckedExpression)).run(rest)?;
                    Ok((
                        ForStart::Init(ForInit::Expressions(Box::new(StatementExpressions {
                            first,
                            rest: rest_expressions,
                        }))),
                        rest,
                    ))
                }
            },
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct ForUpdateGrammar;

impl Grammar for ForUpdateGrammar {
    type Output = ForUpdate;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, ForUpdate> {
        match input.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Punct(Punct::RParen)) => Ok((ForUpdate::Empty, input)),
            _ => Map(
                Seq(CheckedExpression, Many(Seq(COMMA, CheckedExpression))),
                |(first, rest)| {
                    ForUpdate::Expressions(Box::new(StatementExpressions { first, rest }))
                },
            )
            .run(input),
        }
    }
}

fn resource_variable(modifiers: Modifiers, ty: TypeOrVoid, input: Input<'_>) -> Ran<'_, Resource> {
    let variable_type = VariableType::from(&ty);
    let (declarators, rest) = bridged(input, |parser| {
        let mut resource = Vec::new();
        parser.expect_identifier(&mut resource, Parser::missing)?;
        let shape = parser.declarator_dimensions(&mut resource)?;
        parser.expect(Expected::Assign, &mut resource)?;
        resource.push(parser.expression()?);
        shape.declare(variable_type)?;
        Ok(resource)
    })?;
    Ok((
        Resource::Variable(Box::new(LocalVariable {
            modifiers,
            ty,
            declarators,
        })),
        rest,
    ))
}

#[derive(Clone, Copy)]
pub(super) struct ResourceGrammar;

impl Grammar for ResourceGrammar {
    type Output = Resource;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Resource> {
        let refused = |at: Earlier| Failure {
            reason: Reason::Failed(Proposition {
                message: Message::ResourceNeedsVariable,
                rule: Rule::Earlier(at),
                at: input.pos,
                split: input.split,
            }),
            committed: true,
        };
        match input.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Keyword(Keyword::Final) | TokenKind::Punct(Punct::At)) => {
                let ((modifiers, ty), rest) = Seq(MODIFIERS, TYPE_OR_VOID).run(input)?;
                resource_variable(Modifiers::Read(modifiers), ty, rest)
            }
            _ => match Classify.run(input)?.0 {
                Decision::Type => {
                    let (ty, rest) = TYPE.run(input)?;
                    match (Peek(LAX_IDENTIFIER).run(rest), ty) {
                        (Ok(_), ty) => {
                            resource_variable(Modifiers::Absent, TypeOrVoid::Type(ty), rest)
                        }
                        (
                            Err(_),
                            Type {
                                base:
                                    Base {
                                        kind: BaseKind::Class(class),
                                        ..
                                    },
                                dimensions,
                            },
                        ) if dimensions.is_empty()
                            && matches!(
                                class.members.last(),
                                Some(Member { arguments: None, annotations, .. }) if annotations.is_empty()
                            ) =>
                        {
                            Ok((Resource::Type(Box::new(class)), rest))
                        }
                        (Err(_), ty) => Err(refused(type_position(&ty))),
                    }
                }
                Decision::Label | Decision::Select | Decision::Expression => {
                    let (assigned, rest) = Assignment(STATEMENT_OPERAND, UNARY).run(input)?;
                    let term = Term::from(assigned);
                    match &term {
                        Term::Tree(Tree {
                            kind:
                                NodeKind::Name
                                | NodeKind::FieldAccess
                                | NodeKind::This
                                | NodeKind::ClassLiteral,
                            ..
                        }) => Ok((Resource::Expression(term), rest)),
                        _ => Err(refused(term_position(&term, input.pos))),
                    }
                }
            },
        }
    }
}

const SIMPLE_START: OneOf = OneOf(&[
    TokenKind::Punct(Punct::LBrace),
    TokenKind::Punct(Punct::Semicolon),
    TokenKind::Keyword(Keyword::If),
    TokenKind::Keyword(Keyword::For),
    TokenKind::Keyword(Keyword::While),
    TokenKind::Keyword(Keyword::Do),
    TokenKind::Keyword(Keyword::Try),
    TokenKind::Keyword(Keyword::Switch),
    TokenKind::Keyword(Keyword::Synchronized),
    TokenKind::Keyword(Keyword::Return),
    TokenKind::Keyword(Keyword::Throw),
    TokenKind::Keyword(Keyword::Break),
    TokenKind::Keyword(Keyword::Continue),
    TokenKind::Keyword(Keyword::Else),
    TokenKind::Keyword(Keyword::Assert),
    TokenKind::Keyword(Keyword::Finally),
    TokenKind::Keyword(Keyword::Catch),
]);

#[derive(Clone, Copy)]
pub(super) struct BlockStatementGrammar;

impl Grammar for BlockStatementGrammar {
    type Output = BlockStatement;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, BlockStatement> {
        let simple = Alt(
            Peek(SIMPLE_START),
            Peek(Ahead(Word("yield"), Not(TokenKind::Punct(Punct::Lt)))),
        );
        match simple.run(input) {
            Ok(_) => Map(SimpleStatement, |simple| {
                BlockStatement::Simple(Box::new(simple))
            })
            .run(input),
            Err(_) => Map(LocalStatement(Embedding::Block), BlockStatement::Read).run(input),
        }
    }
}

fn embeddable(statement: Statement) -> Result<Executable, Failure> {
    let refused = |message: Message, (at, split): Spot| Failure {
        reason: Reason::Failed(Proposition {
            message,
            rule: Rule::Current,
            at,
            split,
        }),
        committed: true,
    };
    match statement {
        Statement::Class { at, .. } => Err(refused(Message::ClassNotAllowed, at)),
        Statement::Variable { at, .. } => Err(refused(Message::VariableNotAllowed, at)),
        Statement::Executable(executable) => Ok(executable),
    }
}

#[derive(Clone, Copy)]
pub(super) struct Embedded;

impl Grammar for Embedded {
    type Output = EmbeddedStatement;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, EmbeddedStatement> {
        match (input.current(), BLOCK_END.run(input)) {
            (None, _) | (_, Ok(_)) => {
                return Err(Failure {
                    reason: Reason::Failed(Proposition {
                        message: Message::IllegalStartOfStatement,
                        rule: Rule::Current,
                        at: input.pos,
                        split: input.split,
                    }),
                    committed: true,
                });
            }
            (Some(_), Err(_)) => {}
        }
        match BlockStatementGrammar.run(input)? {
            (BlockStatement::Read(statement), rest) => {
                Ok((EmbeddedStatement::Executable(embeddable(statement)?), rest))
            }
            (BlockStatement::Simple(simple), rest) => Ok((EmbeddedStatement::Simple(simple), rest)),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct RuleBody;

impl Grammar for RuleBody {
    type Output = Executable;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Executable> {
        let (statement, rest) = LocalStatement(Embedding::Rule).run(input)?;
        Ok((embeddable(statement)?, rest))
    }
}

#[derive(Clone, Copy)]
struct Unclosed;

impl Grammar for Unclosed {
    type Output = ();
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, (), Miss> {
        match (input.current(), BLOCK_END.run(input)) {
            (None, _) | (_, Ok(_)) => Err(Miss::Declined),
            (Some(_), Err(_)) => Ok(((), input)),
        }
    }
}

#[derive(Clone, Copy)]
struct Orphaned;

impl Grammar for Orphaned {
    type Output = Lexeme;
    type Failure = Miss;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Lexeme, Miss> {
        let orphaned = |keyword: &'static str| {
            Miss::Failed(Failure {
                reason: Reason::Failed(Proposition {
                    message: Message::Orphaned(keyword),
                    rule: Rule::Current,
                    at: input.pos,
                    split: input.split,
                }),
                committed: true,
            })
        };
        match input.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Keyword(Keyword::Case)) => Err(orphaned("case")),
            Some(TokenKind::Keyword(Keyword::Default)) => Err(orphaned("default")),
            Some(_) | None => Err(Miss::Declined),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct BlockGrammar;

impl Grammar for BlockGrammar {
    type Output = Block;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Block> {
        let ((open, (statements, close)), rest) = Seq(
            LEFT_BRACE,
            Seq(
                Many(Map(
                    Seq(Unclosed, Cut(BlockStatementGrammar)),
                    |((), statement)| statement,
                )),
                Alt(Orphaned, RIGHT_BRACE),
            ),
        )
        .run(input)?;
        Ok((
            Block {
                open,
                statements,
                close,
            },
            rest,
        ))
    }
}

impl Parser<'_> {
    pub(super) fn block(&mut self) -> Parsed {
        let block = self.read(BlockGrammar)?;
        Ok(Element::Node(self.weave(project(Construct::Block(block)))))
    }

    pub(super) fn block_statement(&mut self) -> Result<Vec<Element>, ParseError> {
        let statement = self.read(Cut(BlockStatementGrammar))?;
        Ok(self.thread(statement.into()))
    }

    pub(super) fn rule_body(&mut self) -> Parsed {
        let statement = self.read(Cut(RuleBody))?;
        Ok(Element::Node(self.weave(Tree::from(statement))))
    }

    pub(super) fn local_statement(&mut self) -> Parsed {
        let statement = self.read(Cut(LocalStatement(Embedding::Block)))?;
        Ok(Element::Node(self.weave(Tree::from(statement))))
    }
}

#[cfg(test)]
mod tests {
    use crate::parser::syntax::Element;
    use crate::parser::{Parser, Scanned};

    type Case<'c> = (&'c str, Result<&'c str, (usize, &'c str)>);

    #[test]
    fn when_block_with_each_kind_of_block_statement_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 42] = [
            (
                "{ int x; }",
                Ok("(Block (LocalVariableDecl (Modifiers) (PrimitiveType) (VariableDeclarator)))"),
            ),
            (
                "{ a.b c; }",
                Ok("(Block (LocalVariableDecl (Modifiers) (ClassType) (VariableDeclarator)))"),
            ),
            (
                "{ List<A> x; }",
                Ok(
                    "(Block (LocalVariableDecl (Modifiers) (ClassType (TypeArguments (ClassType))) (VariableDeclarator)))",
                ),
            ),
            (
                "{ a[] b; }",
                Ok(
                    "(Block (LocalVariableDecl (Modifiers) (ArrayType (ClassType) (Dimension)) (VariableDeclarator)))",
                ),
            ),
            (
                "{ var x = 1, y; }",
                Err((2, "'var' is not allowed in a compound declaration")),
            ),
            (
                "{ final int x = 1; }",
                Ok(
                    "(Block (LocalVariableDecl (Modifiers) (PrimitiveType) (VariableDeclarator (Literal))))",
                ),
            ),
            (
                "{ @A int x; }",
                Ok(
                    "(Block (LocalVariableDecl (Modifiers (Annotation (QualifiedName))) (PrimitiveType) (VariableDeclarator)))",
                ),
            ),
            (
                "{ a.@A b c; }",
                Ok(
                    "(Block (LocalVariableDecl (Modifiers) (ClassType (Annotation (QualifiedName))) (VariableDeclarator)))",
                ),
            ),
            (
                "{ class B {} }",
                Ok("(Block (LocalClassDecl (ClassDecl (Modifiers) (ClassBody))))"),
            ),
            (
                "{ final class B {} }",
                Ok("(Block (LocalClassDecl (ClassDecl (Modifiers) (ClassBody))))"),
            ),
            (
                "{ @A record R() {} }",
                Ok(
                    "(Block (LocalClassDecl (RecordDecl (Modifiers (Annotation (QualifiedName))) (RecordHeader) (ClassBody))))",
                ),
            ),
            (
                "{ record R() {} }",
                Ok("(Block (LocalClassDecl (RecordDecl (Modifiers) (RecordHeader) (ClassBody))))"),
            ),
            (
                "{ abstract class B {} }",
                Ok("(Block (LocalClassDecl (ClassDecl (Modifiers) (ClassBody))))"),
            ),
            (
                "{ a: b(); }",
                Ok("(Block (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))))"),
            ),
            (
                "{ a: b: c(); }",
                Ok(
                    "(Block (LabeledStmt (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments))))))",
                ),
            ),
            (
                "{ a = 1; a++; ++a; --a; f(); new A(); }",
                Ok(
                    "(Block (ExpressionStmt (Assignment (Name) (Literal))) (ExpressionStmt (Postfix (Name))) (ExpressionStmt (Unary (Name))) (ExpressionStmt (Unary (Name))) (ExpressionStmt (MethodCall (Name) (Arguments))) (ExpressionStmt (NewClass (ClassType) (Arguments))))",
                ),
            ),
            (
                "{ if (a) b(); }",
                Ok(
                    "(Block (IfStmt (Parenthesized (Name)) (ExpressionStmt (MethodCall (Name) (Arguments)))))",
                ),
            ),
            (
                "{ yield = 1; }",
                Ok("(Block (ExpressionStmt (Assignment (Name) (Literal))))"),
            ),
            ("{ a + 1; }", Err((4, "not a statement"))),
            ("{ -a; }", Err((2, "not a statement"))),
            ("{ int; }", Err((2, "not a statement"))),
            ("{ a<b>; }", Err((3, "not a statement"))),
            ("{ a<b>.c; }", Err((6, "not a statement"))),
            ("{ a<b>.c<d>; }", Err((8, "not a statement"))),
            ("{ int[]; }", Err((5, "not a statement"))),
            (
                "{ sealed class B {} }",
                Err((2, "sealed or non-sealed local classes are not allowed")),
            ),
            (
                "{ if (a) int x; }",
                Err((13, "variable declaration not allowed here")),
            ),
            (
                "{ if (a) class B {} }",
                Err((9, "class, interface or enum declaration not allowed here")),
            ),
            (
                "{ switch (x) { case 1 -> yield y; } }",
                Err((25, "not a statement")),
            ),
            (
                "{ switch (x) { case 1 -> a: b(); } }",
                Err((25, "not a statement")),
            ),
            (
                "{ switch (x) { case 1 -> int y = 1; } }",
                Err((29, "variable declaration not allowed here")),
            ),
            (
                "{ switch (x) { case 1 -> f(); } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (Literal)) (ExpressionStmt (MethodCall (Name) (Arguments)))))))",
                ),
            ),
            ("{ int.class; }", Err((5, "not a statement"))),
            ("{ a[].class; }", Err((5, "not a statement"))),
            ("{ a<b>[]::c; }", Err((2, "not a statement"))),
            ("{ x -> y; }", Err((2, "not a statement"))),
            (
                "{ this.x = 1; }",
                Ok("(Block (ExpressionStmt (Assignment (FieldAccess (This)) (Literal))))"),
            ),
            ("{ a.b: c(); }", Err((3, "not a statement"))),
            ("{ a b }", Err((5, "';' expected"))),
            ("{ int x = 1 }", Err((11, "';' expected"))),
            (
                "{ var[] x; }",
                Err((2, "'var' is not allowed as an element type of an array")),
            ),
            (
                "{ a[0] = 1; }",
                Ok(
                    "(Block (ExpressionStmt (Assignment (ArrayAccess (Name) (Literal)) (Literal))))",
                ),
            ),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect(source);
            let mut parser = Parser::from(&scanned);

            let result = parser
                .block()
                .map(|element| match element {
                    Element::Node(node) => node.to_string(),
                    Element::Token(_) => String::new(),
                })
                .map_err(|error| (error.offset, error.message));

            assert_eq!(
                result,
                expected
                    .map(str::to_owned)
                    .map_err(|(offset, message)| (offset, message.to_owned())),
                "{source}"
            );
        }
    }

    #[test]
    fn when_block_with_a_for_loop_or_a_try_resource_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 30] = [
            (
                "{ for (int i = 0; i < 1; i++) {} }",
                Ok(
                    "(Block (ForStmt (ForInit (LocalVariableDecl (Modifiers) (PrimitiveType) (VariableDeclarator (Literal)))) (Binary (Name) (Literal)) (ForUpdate (Postfix (Name))) (Block)))",
                ),
            ),
            (
                "{ for (;;) {} }",
                Ok("(Block (ForStmt (ForInit) (ForUpdate) (Block)))"),
            ),
            (
                "{ for (a = 1, b++; ; c++, d--) {} }",
                Ok(
                    "(Block (ForStmt (ForInit (Assignment (Name) (Literal)) (Postfix (Name))) (ForUpdate (Postfix (Name)) (Postfix (Name))) (Block)))",
                ),
            ),
            (
                "{ for (final int x : a) {} }",
                Ok(
                    "(Block (ForEachStmt (LocalVariableDecl (Modifiers) (PrimitiveType)) (Name) (Block)))",
                ),
            ),
            (
                "{ for (var x : a) {} }",
                Ok(
                    "(Block (ForEachStmt (LocalVariableDecl (Modifiers) (ClassType)) (Name) (Block)))",
                ),
            ),
            (
                "{ for (int x[] : a) {} }",
                Ok(
                    "(Block (ForEachStmt (LocalVariableDecl (Modifiers) (PrimitiveType) (Dimension)) (Name) (Block)))",
                ),
            ),
            (
                "{ for (@A int x = 1; ;) {} }",
                Ok(
                    "(Block (ForStmt (ForInit (LocalVariableDecl (Modifiers (Annotation (QualifiedName))) (PrimitiveType) (VariableDeclarator (Literal)))) (ForUpdate) (Block)))",
                ),
            ),
            (
                "{ for (a.@A b = 1; ;) {} }",
                Ok(
                    "(Block (ForStmt (ForInit (Assignment (ClassType (Annotation (QualifiedName))) (Literal))) (ForUpdate) (Block)))",
                ),
            ),
            (
                "{ for (int : a) {} }",
                Err((7, "bad initializer for for-loop")),
            ),
            (
                "{ for (a : b) {} }",
                Err((7, "bad initializer for for-loop")),
            ),
            (
                "{ for (a.b : c) {} }",
                Err((7, "bad initializer for for-loop")),
            ),
            ("{ for (a<b>; ;) {} }", Err((8, "not a statement"))),
            ("{ for (a + 1; ;) {} }", Err((9, "not a statement"))),
            ("{ for (; ; a + 1) {} }", Err((13, "not a statement"))),
            ("{ for (a, b; ;) {} }", Err((7, "not a statement"))),
            ("{ for (int x = 1 : a) {} }", Err((16, "';' expected"))),
            (
                "{ for (var[] x : a) {} }",
                Err((7, "'var' is not allowed as an element type of an array")),
            ),
            (
                "{ try (A a = b) {} }",
                Ok(
                    "(Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ClassType) (Name))) (Block)))",
                ),
            ),
            (
                "{ try (final A a = b; c) {} }",
                Ok(
                    "(Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ClassType) (Name)) (Resource (Name))) (Block)))",
                ),
            ),
            (
                "{ try (a.b; this; a.this; a.class) {} }",
                Ok(
                    "(Block (TryStmt (ResourceSpecification (Resource (FieldAccess (Name))) (Resource (This)) (Resource (This (Name))) (Resource (ClassLiteral (ClassType)))) (Block)))",
                ),
            ),
            (
                "{ try (a<b>.c) {} }",
                Ok(
                    "(Block (TryStmt (ResourceSpecification (Resource (ClassType (TypeArguments (ClassType))))) (Block)))",
                ),
            ),
            (
                "{ try (a<b>) {} }",
                Err((
                    8,
                    "the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable",
                )),
            ),
            (
                "{ try (int) {} }",
                Err((
                    7,
                    "the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable",
                )),
            ),
            (
                "{ try (int[] a = b) {} }",
                Ok(
                    "(Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ArrayType (PrimitiveType) (Dimension)) (Name))) (Block)))",
                ),
            ),
            (
                "{ try (f()) {} }",
                Err((
                    8,
                    "the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable",
                )),
            ),
            (
                "{ try (a[0]) {} }",
                Err((
                    8,
                    "the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable",
                )),
            ),
            (
                "{ try (a<b>.@A c) {} }",
                Err((
                    12,
                    "the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable",
                )),
            ),
            (
                "{ try (a::b) {} }",
                Err((
                    7,
                    "the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable",
                )),
            ),
            ("{ try (a : b) {} }", Err((8, "')' expected"))),
            (
                "{ try (var[] a = b) {} }",
                Err((7, "'var' is not allowed as an element type of an array")),
            ),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect(source);
            let mut parser = Parser::from(&scanned);

            let result = parser
                .block()
                .map(|element| match element {
                    Element::Node(node) => node.to_string(),
                    Element::Token(_) => String::new(),
                })
                .map_err(|error| (error.offset, error.message));

            assert_eq!(
                result,
                expected
                    .map(str::to_owned)
                    .map_err(|(offset, message)| (offset, message.to_owned())),
                "{source}"
            );
        }
    }
}
