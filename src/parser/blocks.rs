use super::Parser;
use super::control::{Simple, SimpleStatement};
use super::declarations::{LocalDeclarators, Scope, VariableType, declarators, enhanced, resource};
use super::grammar::{
    AT, Ahead, Alt, Any, COMMA, Cut, DOT, Failure, Grammar, Here, IDENT_OR_UNDERSCORE, IDENTIFIER,
    Input, LEADING_NAME, LEFT_BRACE, LEFT_BRACKET, Lexeme, Many, Map, Message, Miss, Name, OneOf,
    Opt, Peek, Proposition, RIGHT_BRACE, RIGHT_BRACKET, Ran, Reason, Rule, SEMICOLON, Seq, Word,
};
use super::instanceof::TypeRest;
use super::modifiers::{Annotation, ModifiersGrammar, OptFinalGrammar, Sealed, sealed_modifier};
use super::operators::{Assigned, Expression, FOR_START, Mode, RESOURCE, STATEMENT, Term};
use super::projection::{Piece, Root, Rooted, Tree};
use super::spelling::Spelling;
use super::switch::{Yielding, yielding};
use super::syntax::NodeKind;
use super::type_declarations::{TypeDeclaration, TypeDeclarationGrammar};
use super::types::{
    ANNOTATIONS, Arguments, Base, BaseKind, ClassType, DIMENSIONS, INFERRED_TYPE_OR_VOID, Member,
    PRIMITIVE, TYPE, TYPE_REST, Type, TypeArguments, TypeOrVoid,
};
use crate::lexer::token::{Keyword, Punct, Token, TokenKind};

type Spot = (usize, Option<usize>);

type Segment = (Lexeme, (Vec<Annotation>, Lexeme));

#[derive(Clone)]
pub(crate) enum Modifiers {
    Absent,
    Read(super::modifiers::Modifiers),
}

#[derive(Clone)]
pub(crate) struct LocalVariable {
    pub(crate) modifiers: Modifiers,
    pub(crate) ty: TypeOrVoid,
    pub(crate) declarators: LocalDeclarators,
}

#[derive(Clone)]
pub(crate) struct StatementExpression(pub(crate) Box<Assigned>);

impl From<StatementExpression> for Piece {
    fn from(expression: StatementExpression) -> Self {
        expression.0.into()
    }
}

#[derive(Clone)]
pub(crate) struct StatementExpressions {
    pub(crate) first: StatementExpression,
    pub(crate) rest: Vec<(Lexeme, StatementExpression)>,
}

#[derive(Clone)]
pub(crate) enum ForInit {
    Empty,
    Variable(Box<LocalVariable>),
    Expressions(Box<StatementExpressions>),
}

pub(crate) enum ForStart {
    Each(Box<LocalVariable>),
    Init(ForInit),
}

#[derive(Clone)]
pub(crate) enum ForUpdate {
    Empty,
    Expressions(Box<StatementExpressions>),
}

#[derive(Clone)]
pub(crate) enum Resource {
    Variable(Box<LocalVariable>),
    Expression(Box<Assigned>),
    Type(Box<ClassType<TypeArguments>>),
}

#[derive(Clone)]
pub(crate) struct Labeled {
    pub(crate) label: Lexeme,
    pub(crate) colon: Lexeme,
    pub(crate) statement: EmbeddedStatement,
}

#[derive(Clone)]
pub(crate) enum Executable {
    Labeled(Box<Labeled>),
    Expression {
        expression: StatementExpression,
        semicolon: Lexeme,
    },
}

#[derive(Clone)]
pub(crate) enum Statement {
    Class {
        declaration: Box<TypeDeclaration>,
        at: usize,
    },
    Variable {
        variable: Box<LocalVariable>,
        semicolon: Lexeme,
        at: usize,
    },
    Executable(Executable),
}

#[derive(Clone)]
pub(crate) enum EmbeddedStatement {
    Simple(Box<Simple>),
    Executable(Executable),
}

#[derive(Clone)]
pub(crate) enum BlockStatement {
    Simple(Box<Simple>),
    Read(Statement),
}

#[derive(Clone)]
pub(crate) struct Block {
    pub(crate) open: Lexeme,
    pub(crate) statements: Vec<BlockStatement>,
    pub(crate) close: Lexeme,
}

enum Decision {
    Type,
    Label,
    Select,
    Expression,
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

fn sealing(input: Input) -> Sealing {
    let parser = Parser {
        scan: input.scan,
        pos: input.pos,
        raw: 0,
        severed: input.severed,
    };
    let sealed =
        sealed_modifier(&parser).map(|(sealed, next)| (parser.kind(next), sealed, next + 1));
    match sealed {
        Some((TokenKind::Punct(Punct::At), Sealed::NonSealed, _)) => Sealing::Local,
        Some((TokenKind::Punct(Punct::At), Sealed::Sealed, after))
            if parser.kind(after) != TokenKind::Keyword(Keyword::Interface) =>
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
    #[inline(never)]
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Decision> {
        let ending = Alt(
            Map(Peek(SUFFIX_START), |()| Decision::Expression),
            Map(Here, |_| Decision::Type),
        );
        let primitive = Map(
            Seq(PRIMITIVE, Seq(DIMENSIONS, ending)),
            |(_, (_, decision))| decision,
        );
        let array = Map(
            Seq(
                Peek(Ahead(ANNOTATIONS, Ahead(OPEN_BRACKET, CLOSE_BRACKET))),
                Seq(
                    Seq(ANNOTATIONS, Seq(LEFT_BRACKET, RIGHT_BRACKET)),
                    Seq(DIMENSIONS, ending),
                ),
            ),
            |((), (_, (_, decision)))| decision,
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
                                    TYPE_REST,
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
            Seq(LEADING_NAME, Seq(segments, after)),
            |(_, (segments, decision)): (Lexeme, (Vec<Segment>, Decision))| match (
                segments.is_empty(),
                decision,
            ) {
                (false, Decision::Label) => Decision::Select,
                (_, decision) => decision,
            },
        );
        Term(
            Mode::Lambdas,
            Alt(
                primitive,
                Alt(
                    Map(Peek(Ahead(LAX_IDENTIFIER, ARROW)), |()| {
                        Decision::Expression
                    }),
                    Alt(named, Map(Here, |_| Decision::Expression)),
                ),
            ),
        )
        .run(input)
    }
}

fn type_position(ty: &Type) -> usize {
    match (ty.dimensions.first(), &ty.base.kind) {
        (Some(dimension), BaseKind::Primitive(_)) => dimension.open.at,
        (Some(dimension), BaseKind::Class(_)) => dimension
            .annotations
            .first()
            .map_or(dimension.open.at, |annotation| annotation.at.at),
        (None, BaseKind::Primitive(keyword)) => keyword.at,
        (None, BaseKind::Class(class)) => match class.members.last() {
            Some(Member {
                arguments: Some(arguments),
                ..
            }) => arguments.open.at,
            Some(Member {
                lost,
                annotations,
                dot,
                ..
            }) => annotations
                .first()
                .or(lost.first())
                .map_or(dot.at, |annotation| annotation.at.at),
            None => {
                class
                    .arguments
                    .as_ref()
                    .map_or(class.name.lexeme, |arguments| arguments.open)
                    .at
            }
        },
    }
}

fn term_position(tree: &Tree, start: usize) -> usize {
    match tree {
        Tree {
            kind: NodeKind::Lambda,
            ..
        } => start,
        reference @ Tree {
            kind: NodeKind::MethodReference,
            ..
        } => {
            let unannotated: fn(&Tree) -> Option<&Piece> = |tree| {
                tree.children.iter().find(|piece| {
                    !matches!(
                        piece,
                        Piece::Tree(Tree {
                            kind: NodeKind::Annotation,
                            ..
                        })
                    )
                })
            };
            std::iter::successors(unannotated(reference), |piece| match piece {
                Piece::Tree(tree) => unannotated(tree),
                Piece::Token(_) => None,
            })
            .find_map(|piece| match piece {
                Piece::Token(lexeme) => Some(lexeme.at),
                Piece::Tree(_) => None,
            })
            .unwrap_or(start)
        }
        tree => tree_position(tree, start),
    }
}

fn tree_position(tree: &Tree, start: usize) -> usize {
    match tree {
        Tree {
            kind: NodeKind::MethodCall,
            children,
        } => children
            .iter()
            .fold(start, |at, piece| match piece {
                Piece::Tree(arguments @ Tree {
                        kind: NodeKind::Arguments,
                        ..
                    }) => tree_position(arguments, start),
                Piece::Token(_) | Piece::Tree(_) => at,
            }),
        Tree {
            kind: NodeKind::ClassType,
            children,
        } => children
            .iter()
            .rev()
            .take_while(|piece| {
                !matches!(piece, Piece::Token(dot) if dot.token.kind == TokenKind::Punct(Punct::Dot))
            })
            .filter_map(|piece| match piece {
                Piece::Tree(annotation @ Tree {
                        kind: NodeKind::Annotation,
                        ..
                    }) => Some(tree_position(annotation, start)),
                Piece::Token(_) | Piece::Tree(_) => None,
            })
            .last()
            .unwrap_or(start),
        Tree {
            kind: NodeKind::NewClass,
            children,
        } => children
            .iter()
            .find_map(|piece| match piece {
                Piece::Token(new) if new.token.kind == TokenKind::Keyword(Keyword::New) => {
                    Some(new.at)
                }
                Piece::Token(_) | Piece::Tree(_) => None,
            })
            .unwrap_or(start),
        Tree {
            kind: NodeKind::ArrayAccess | NodeKind::FieldAccess,
            children,
        } => std::iter::successors(children.first(), |piece| match piece {
            Piece::Tree(tree) => tree.children.last(),
            Piece::Token(_) => None,
        })
        .find_map(|piece| match piece {
            Piece::Token(last) => Some(last.at + 1),
            Piece::Tree(_) => None,
        })
        .unwrap_or(start),
        Tree { children, .. } => children
            .iter()
            .find_map(|piece| match piece {
                Piece::Token(lexeme) => Some(lexeme.at),
                Piece::Tree(_) => None,
            })
            .unwrap_or(start),
    }
}

fn statement_expression(
    assigned: Assigned,
    (start, split): Spot,
) -> Result<StatementExpression, Failure> {
    match assigned.root() {
        Root::Unary(Lexeme {
            token:
                Token {
                    kind: TokenKind::Punct(Punct::PlusPlus | Punct::MinusMinus),
                    ..
                },
            ..
        })
        | Root::Node(
            NodeKind::Assignment | NodeKind::Postfix | NodeKind::MethodCall | NodeKind::NewClass,
        ) => Ok(StatementExpression(Box::new(assigned))),
        Root::Unary(_) | Root::Node(_) => Err(Failure {
            reason: Reason::Failed(Proposition {
                message: Message::NotAStatement,
                rule: Rule::Earlier(term_position(&Tree::from(assigned), start)),
                at: start,
                severed: split,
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
            statement_expression(assigned, (input.pos, input.severed))?,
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
        let (assigned, rest) = STATEMENT.run(input)?;
        let expression = statement_expression(assigned, (input.pos, input.severed))?;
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
    let (declarators, rest) = declarators(variable_type, Scope::Local, input)?;
    Ok((
        LocalVariable {
            modifiers,
            ty,
            declarators: LocalDeclarators::Listed(declarators),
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
            at: input.pos,
        },
        rest,
    ))
}

fn class(input: Input<'_>) -> Ran<'_, Statement> {
    let (_, after) = ModifiersGrammar.run(input)?;
    let (declaration, rest) = TypeDeclarationGrammar.run(input)?;
    Ok((
        Statement::Class {
            declaration: Box::new(declaration),
            at: after.pos,
        },
        rest,
    ))
}

#[derive(Clone, Copy)]
pub(super) struct LocalStatement;

impl Grammar for LocalStatement {
    type Output = Statement;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Statement> {
        let parser = Parser {
            scan: input.scan,
            pos: input.pos,
            raw: 0,
            severed: input.severed,
        };
        let here = (input.pos, input.severed);
        let refused = |message: Message, (at, split): Spot| Failure {
            reason: Reason::Failed(Proposition {
                message,
                rule: Rule::Current,
                at,
                severed: split,
            }),
            committed: true,
        };
        match (sealing(input), parser.kind(0)) {
            (Sealing::Local, _) => Err(refused(Message::SealedLocalClass, here)),
            (Sealing::Other, TokenKind::Keyword(Keyword::Final) | TokenKind::Punct(Punct::At)) => {
                let (modifiers, after) = ModifiersGrammar.run(input)?;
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
                        let (ty, rest) = INFERRED_TYPE_OR_VOID.run(after)?;
                        variable(Modifiers::Read(modifiers), ty, rest)
                    }
                }
            }
            (
                Sealing::Other,
                TokenKind::Keyword(
                    Keyword::Abstract
                    | Keyword::Strictfp
                    | Keyword::Class
                    | Keyword::Interface
                    | Keyword::Enum,
                ),
            ) => class(input),
            (Sealing::Other, TokenKind::Identifier)
                if matches!(parser.token(0), Some(word) if Spelling(word, parser.scan.scanned) == "record")
                    && matches!(parser.kind(1), TokenKind::Identifier) =>
            {
                class(input)
            }
            (Sealing::Other, first) => {
                let decision = match first {
                    TokenKind::Keyword(Keyword::This)
                        if parser.kind(1) == TokenKind::Punct(Punct::Colon) =>
                    {
                        Decision::Label
                    }
                    _ => Classify.run(input)?.0,
                };
                match decision {
                    Decision::Type => {
                        let (ty, rest) = TYPE.run(input)?;
                        let tree = type_position(&ty);
                        match Peek(LAX_IDENTIFIER).run(rest) {
                            Ok(_) => variable(Modifiers::Absent, TypeOrVoid::Type(ty), rest),
                            Err(_) => Err(Failure {
                                reason: Reason::Failed(Proposition {
                                    message: Message::NotAStatement,
                                    rule: Rule::Earlier(tree),
                                    at: input.pos,
                                    severed: input.severed,
                                }),
                                committed: true,
                            }),
                        }
                    }
                    Decision::Label => {
                        let (label, rest) = Any.run(input)?;
                        let (colon, rest) = Any.run(rest)?;
                        let (statement, rest) = Embedded.run(rest)?;
                        Ok((
                            Statement::Executable(Executable::Labeled(Box::new(Labeled {
                                label,
                                colon,
                                statement,
                            }))),
                            rest,
                        ))
                    }
                    Decision::Select | Decision::Expression => ExpressionStatement.run(input),
                }
            }
        }
    }
}

fn each(modifiers: Modifiers, ty: TypeOrVoid, input: Input<'_>) -> Ran<'_, ForStart> {
    match Peek(Ahead(IDENT_OR_UNDERSCORE, Ahead(DIMENSIONS, COLON))).run(input) {
        Ok(_) => {
            let variable_type = VariableType::from(&ty);
            let (declarator, rest) = enhanced(variable_type, input)?;
            Ok((
                ForStart::Each(Box::new(LocalVariable {
                    modifiers,
                    ty,
                    declarators: LocalDeclarators::Bare(declarator),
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
                severed: input.severed,
            }),
            committed: true,
        };
        match input.current().map(|lexeme| lexeme.token.kind) {
            Some(TokenKind::Punct(Punct::Semicolon)) => Ok((ForStart::Init(ForInit::Empty), input)),
            Some(TokenKind::Keyword(Keyword::Final) | TokenKind::Punct(Punct::At)) => {
                let (modifiers, after) = OptFinalGrammar.run(input)?;
                let (ty, rest) = INFERRED_TYPE_OR_VOID.run(after)?;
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
                                severed: input.severed,
                            }),
                            committed: true,
                        }),
                    }
                }
                Decision::Label | Decision::Select => Err(bad),
                Decision::Expression => {
                    let (assigned, rest) = FOR_START.run(input)?;
                    let first = statement_expression(assigned, (input.pos, input.severed))?;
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
    #[inline(never)]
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

enum ResourceStart {
    Variable(Modifiers, Box<TypeOrVoid>),
    Whole(Resource),
}

#[inline(never)]
fn resource_start(input: Input<'_>) -> Ran<'_, ResourceStart> {
    let refused = |at: usize| Failure {
        reason: Reason::Failed(Proposition {
            message: Message::ResourceNeedsVariable,
            rule: Rule::Earlier(at),
            at: input.pos,
            severed: input.severed,
        }),
        committed: true,
    };
    match input.current().map(|lexeme| lexeme.token.kind) {
        Some(TokenKind::Keyword(Keyword::Final) | TokenKind::Punct(Punct::At)) => {
            let (modifiers, after) = OptFinalGrammar.run(input)?;
            let (ty, rest) = INFERRED_TYPE_OR_VOID.run(after)?;
            Ok((
                ResourceStart::Variable(Modifiers::Read(modifiers), Box::new(ty)),
                rest,
            ))
        }
        _ => match Classify.run(input)?.0 {
            Decision::Type => {
                let (ty, rest) = TYPE.run(input)?;
                match (Peek(LAX_IDENTIFIER).run(rest), ty) {
                    (Ok(_), ty) => Ok((
                        ResourceStart::Variable(Modifiers::Absent, Box::new(TypeOrVoid::Type(ty))),
                        rest,
                    )),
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
                        Ok((ResourceStart::Whole(Resource::Type(Box::new(class))), rest))
                    }
                    (Err(_), ty) => Err(refused(type_position(&ty))),
                }
            }
            Decision::Label | Decision::Select | Decision::Expression => {
                let (assigned, rest) = RESOURCE.run(input)?;
                match assigned.root() {
                    Root::Node(
                        NodeKind::Name
                        | NodeKind::FieldAccess
                        | NodeKind::This
                        | NodeKind::ClassLiteral,
                    ) => Ok((
                        ResourceStart::Whole(Resource::Expression(Box::new(assigned))),
                        rest,
                    )),
                    Root::Unary(_) | Root::Node(_) => {
                        Err(refused(term_position(&Tree::from(assigned), input.pos)))
                    }
                }
            }
        },
    }
}

#[derive(Clone, Copy)]
pub(super) struct ResourceGrammar;

impl Grammar for ResourceGrammar {
    type Output = Resource;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Resource> {
        match resource_start(input)? {
            (ResourceStart::Variable(modifiers, ty), after) => {
                let (declarator, rest) = resource(VariableType::from(&*ty), after)?;
                Ok((
                    Resource::Variable(Box::new(LocalVariable {
                        modifiers,
                        ty: *ty,
                        declarators: LocalDeclarators::Bare(declarator),
                    })),
                    rest,
                ))
            }
            (ResourceStart::Whole(resource), rest) => Ok((resource, rest)),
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
        match (
            Peek(SIMPLE_START).run(input),
            Peek(Word("yield")).run(input).map(|_| yielding(input)),
        ) {
            (Ok(_), _) | (_, Ok(Yielding::Statement)) => Map(SimpleStatement, |simple| {
                BlockStatement::Simple(Box::new(simple))
            })
            .run(input),
            (Err(_), _) => Map(LocalStatement, BlockStatement::Read).run(input),
        }
    }
}

fn embeddable(statement: Statement, rest: Input<'_>) -> Result<Executable, Failure> {
    let refused = |message: Message, at: usize| Failure {
        reason: Reason::Failed(Proposition {
            message,
            rule: Rule::Earlier(at),
            at: rest.pos,
            severed: rest.severed,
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
                        severed: input.severed,
                    }),
                    committed: true,
                });
            }
            (Some(_), Err(_)) => {}
        }
        match BlockStatementGrammar.run(input)? {
            (BlockStatement::Read(statement), rest) => Ok((
                EmbeddedStatement::Executable(embeddable(statement, rest)?),
                rest,
            )),
            (BlockStatement::Simple(simple), rest) => Ok((EmbeddedStatement::Simple(simple), rest)),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Unclosed;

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
                    severed: input.severed,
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
    #[inline(never)]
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

#[cfg(test)]
mod tests {
    use crate::parser::blocks::BlockGrammar;
    use crate::parser::projection::{Construct, project};
    use crate::parser::syntax::Node;
    use crate::parser::{Diagnostic, ParseError};
    use crate::parser::{Parser, Scanned, parse};

    type Case<'c> = (&'c str, Result<&'c str, (usize, &'c str)>);

    #[test]
    fn when_block_with_each_kind_of_block_statement_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 58] = [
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
                "{ int _[]; }",
                Err((
                    6,
                    "the underscore keyword '_' is not allowed to be followed by brackets",
                )),
            ),
            (
                "{ int a, _[] = b; }",
                Err((
                    9,
                    "the underscore keyword '_' is not allowed to be followed by brackets",
                )),
            ),
            ("{ int a, _; }", Err((10, "= expected"))),
            (
                "{ final sealed[] a = b; }",
                Err((14, "'sealed' is not allowed here")),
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
            (
                "{ @this int x; }",
                Err((
                    3,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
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
                Err((
                    25,
                    "unexpected statement in case, expected is an expression, a block or a throw statement",
                )),
            ),
            (
                "{ switch (x) { case 1 -> a: b(); } }",
                Err((
                    25,
                    "unexpected statement in case, expected is an expression, a block or a throw statement",
                )),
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
            ("{ (a) @A [0]; }", Err((6, "not a statement"))),
            ("{ a[0] @A @B [1]; }", Err((7, "not a statement"))),
            ("{ a.g() @A [0]; }", Err((8, "not a statement"))),
            ("{ a.g() @A() .b; }", Err((8, "not a statement"))),
            ("{ (a) @A() .b; }", Err((6, "not a statement"))),
            ("{ (a) @A(1) @B() .b; }", Err((6, "not a statement"))),
            ("{ a.b() @A ::c; }", Err((2, "not a statement"))),
            ("{ (a) @A [0].b; }", Err((12, "not a statement"))),
            (
                "{ switch (x) { case 1 -> (a) @A [0]; } }",
                Err((29, "not a statement")),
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
            ("{ int x @A; }", Err((8, "illegal start of type"))),
            ("{ int x @A [1]; }", Err((12, "']' expected"))),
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
                .read(BlockGrammar)
                .map(|block| parser.weave(project(Construct::Block(block))).to_string());

            assert_eq!(
                result,
                expected
                    .map(str::to_owned)
                    .map_err(|(offset, message): (usize, &str)| {
                        ParseError::Diagnostic(Diagnostic {
                            offset,
                            message: message.to_owned(),
                        })
                    }),
                "{source}"
            );
        }
    }

    #[test]
    fn when_block_with_a_lambda_at_the_start_of_a_term_then_returns_its_tree_or_javac_s_error() {
        let needs_variable = "the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable";
        let cases = [
            (
                "{ b -> { }.g.h[0].i(); }",
                Ok(
                    "(Block (ExpressionStmt (MethodCall (ArrayAccess (FieldAccess (FieldAccess (Lambda (LambdaParameters) (Block)))) (Literal)) (Arguments))))",
                ),
            ),
            (
                "{ b -> { }.g::h++; }",
                Ok(
                    "(Block (ExpressionStmt (Postfix (MethodReference (FieldAccess (Lambda (LambdaParameters) (Block)))))))",
                ),
            ),
            (
                "{ b -> { }[0]::g = a; }",
                Ok(
                    "(Block (ExpressionStmt (Assignment (MethodReference (ArrayAccess (Lambda (LambdaParameters) (Block)) (Literal))) (Name))))",
                ),
            ),
            ("{ b -> { }[]; }", Err((10, "not a statement"))),
            ("{ b -> { }[]", Err((10, "not a statement"))),
            ("{ b -> { }[] : c; }", Err((10, "not a statement"))),
            ("{ try (b -> { }[] : c) { } }", Err((15, needs_variable))),
            ("{ b -> { } @A []; }", Err((11, "not a statement"))),
            ("{ b -> { } @A(1) @B [][]; }", Err((11, "not a statement"))),
            ("{ b -> { }[] @A []; }", Err((10, "not a statement"))),
            ("{ () -> { }[]; }", Err((11, "not a statement"))),
            ("{ (b) -> { }[]; }", Err((12, "not a statement"))),
            ("{ (int b, c d) -> { }[]; }", Err((21, "not a statement"))),
            ("{ (@A int b) -> { }[]; }", Err((19, "not a statement"))),
            (
                "{ (@A(1) int b) -> { }[]; }",
                Err((23, "illegal start of expression")),
            ),
            ("{ b -> { c -> { }[]; }; }", Err((17, "not a statement"))),
            ("{ b -> { }[][c]; }", Err((13, "']' expected"))),
            ("{ b -> { }[] @A; }", Err((13, "illegal start of type"))),
            ("{ b -> { }[].g; }", Err((10, "not a statement"))),
            ("{ b -> { }.g[]; }", Err((12, "not a statement"))),
            ("{ b -> { }.g.h @A []; }", Err((15, "not a statement"))),
            (
                "{ b -> { }[0][]; }",
                Err((14, "illegal start of expression")),
            ),
            (
                "{ b -> { }::g[]; }",
                Err((14, "illegal start of expression")),
            ),
            (
                "{ b -> { }.g()[]; }",
                Err((15, "illegal start of expression")),
            ),
            ("{ b -> { }[]::g; }", Err((2, "not a statement"))),
            (
                "{ b -> { }[]::g[]; }",
                Err((16, "illegal start of expression")),
            ),
            ("{ b -> { }[]::g[0]; }", Err((15, "not a statement"))),
            ("{ b -> { }[]::g.h; }", Err((15, "not a statement"))),
            ("{ b -> { }[]::g::h; }", Err((2, "not a statement"))),
            ("{ b -> { }[]::; }", Err((14, "<identifier> expected"))),
            ("{ b -> { }.@A g; }", Err((11, "not a statement"))),
            ("{ b -> { }.@A @B g; }", Err((11, "not a statement"))),
            ("{ b -> { }.@A(1) g; }", Err((11, "not a statement"))),
            ("{ b -> { }.@A g.h; }", Err((15, "not a statement"))),
            ("{ b -> { }.@A g[]; }", Err((15, "not a statement"))),
            ("{ b -> { }.@A g[0]; }", Err((15, "not a statement"))),
            ("{ b -> { }.@A g::h; }", Err((2, "not a statement"))),
            (
                "{ b -> { }.@A g()[]; }",
                Err((18, "illegal start of expression")),
            ),
            ("{ b -> { }.@A; }", Err((13, "<identifier> expected"))),
            (
                "{ b -> { }.@A(; }",
                Err((14, "illegal start of expression")),
            ),
            (
                "{ b -> { } @A .g; }",
                Err((11, "illegal start of expression")),
            ),
            (
                "{ b -> { }[c -> { }[]]; }",
                Err((20, "illegal start of expression")),
            ),
            ("{ b -> { }.g; }", Err((10, "not a statement"))),
            (
                "{ (b -> { }[]); }",
                Err((12, "illegal start of expression")),
            ),
            (
                "{ (b) -> c -> { }[]; }",
                Err((18, "illegal start of expression")),
            ),
            ("{ -b -> { }[]; }", Err((12, "illegal start of expression"))),
            (
                "{ (B) b -> { }[]; }",
                Err((15, "illegal start of expression")),
            ),
            (
                "{ a = b -> { }[]; }",
                Err((15, "illegal start of expression")),
            ),
            (
                "{ a + b -> { }[]; }",
                Err((15, "illegal start of expression")),
            ),
            (
                "{ f(b -> { }[]); }",
                Err((13, "illegal start of expression")),
            ),
            (
                "{ a[b -> { }[]]; }",
                Err((13, "illegal start of expression")),
            ),
            ("{ l: b -> { }[]; }", Err((13, "not a statement"))),
            ("{ if (a) b -> { }[]; }", Err((17, "not a statement"))),
            ("{ for (b -> { }[]; ; ) { } }", Err((15, "not a statement"))),
            (
                "{ for (b -> { }[] : c) { } }",
                Err((7, "bad initializer for for-loop")),
            ),
            (
                "{ for (b -> { }.g[] : c) { } }",
                Err((7, "bad initializer for for-loop")),
            ),
            (
                "{ for (b -> { }.@A g; ; ) { } }",
                Err((16, "not a statement")),
            ),
            (
                "{ for (b -> { }.@A g : c) { } }",
                Err((7, "bad initializer for for-loop")),
            ),
            (
                "{ for (b -> { }.@A g.h : c) { } }",
                Err((7, "bad initializer for for-loop")),
            ),
            (
                "{ for (b -> { }.@A g[0] : c) { } }",
                Err((20, "not a statement")),
            ),
            (
                "{ for (b -> { }[]::g : c) { } }",
                Err((7, "not a statement")),
            ),
            (
                "{ for (; ; b -> { }[]) { } }",
                Err((20, "illegal start of expression")),
            ),
            (
                "{ for (a(), b -> { }[]; ; ) { } }",
                Err((21, "illegal start of expression")),
            ),
            ("{ try (b -> { }[]) { } }", Err((15, needs_variable))),
            ("{ try (b -> { }.g[]) { } }", Err((17, needs_variable))),
            ("{ try (b -> { }[]::g) { } }", Err((7, needs_variable))),
            ("{ try (b -> { }.@A g) { } }", Err((16, needs_variable))),
            ("{ try (a; b -> { } @A []) { } }", Err((19, needs_variable))),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect(source);
            let mut parser = Parser::from(&scanned);

            let result = parser
                .read(BlockGrammar)
                .map(|block| parser.weave(project(Construct::Block(block))).to_string());

            assert_eq!(
                result,
                expected
                    .map(str::to_owned)
                    .map_err(|(offset, message): (usize, &str)| {
                        ParseError::Diagnostic(Diagnostic {
                            offset,
                            message: message.to_owned(),
                        })
                    }),
                "{source}"
            );
        }
    }

    #[test]
    fn when_block_with_a_for_loop_or_a_try_resource_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 58] = [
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
            ("{ for ((a) @A [0]; ;) {} }", Err((11, "not a statement"))),
            ("{ for (; ; (a) @A() .b) {} }", Err((15, "not a statement"))),
            ("{ for (; ; @A B::m) {} }", Err((14, "not a statement"))),
            (
                "{ for (; ; @A @B(1) p.B::m) {} }",
                Err((20, "not a statement")),
            ),
            (
                "{ for (; ; @A B<T>[]::new) {} }",
                Err((14, "not a statement")),
            ),
            (
                "{ for (; ; @A <T>this()::m) {} }",
                Err((14, "not a statement")),
            ),
            (
                "{ for (; ; <T>this()::m) {} }",
                Err((11, "not a statement")),
            ),
            (
                "{ for (; ; @A a.b().c().d()::e) {} }",
                Err((14, "not a statement")),
            ),
            ("{ for (; ; (@A B::m)) {} }", Err((11, "not a statement"))),
            ("{ for (a, b; ;) {} }", Err((7, "not a statement"))),
            ("{ for (int x = 1 : a) {} }", Err((16, "';' expected"))),
            (
                "{ for (int x @A : a) {} }",
                Err((13, "illegal start of type")),
            ),
            ("{ for (int x @A [1] : a) {} }", Err((17, "']' expected"))),
            (
                "{ for (int x @A; ;) {} }",
                Err((13, "illegal start of type")),
            ),
            (
                "{ for (var[] x : a) {} }",
                Err((7, "'var' is not allowed as an element type of an array")),
            ),
            (
                "{ for (var _[] = a; ; ) {} }",
                Err((
                    11,
                    "the underscore keyword '_' is not allowed to be followed by brackets",
                )),
            ),
            (
                "{ for (var _[] : a) {} }",
                Err((
                    11,
                    "the underscore keyword '_' is not allowed to be followed by brackets",
                )),
            ),
            (
                "{ try (A _[] = b) {} }",
                Err((
                    9,
                    "the underscore keyword '_' is not allowed to be followed by brackets",
                )),
            ),
            (
                "{ for (final permits _; ; ) {} }",
                Err((13, "'permits' is not allowed here")),
            ),
            (
                "{ try (final record[] a = b) {} }",
                Err((19, "'record' is not allowed here")),
            ),
            (
                "{ try (final var[] a = b) {} }",
                Err((13, "'var' is not allowed as an element type of an array")),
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
            (
                "{ try (new B()) {} }",
                Err((
                    7,
                    "the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable",
                )),
            ),
            (
                "{ try (a.new B()) {} }",
                Err((
                    9,
                    "the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable",
                )),
            ),
            (
                "{ try ((a) . new B()) {} }",
                Err((
                    13,
                    "the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable",
                )),
            ),
            (
                "{ try ((a) @A() .new B()) {} }",
                Err((
                    17,
                    "the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable",
                )),
            ),
            (
                "{ try ((a) @A [0]) {} }",
                Err((
                    11,
                    "the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable",
                )),
            ),
            (
                "{ try ((a) @A() .b()) {} }",
                Err((
                    18,
                    "the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable",
                )),
            ),
            ("{ try (B a) {} }", Err((10, "= expected"))),
            ("{ try (B a c = b) {} }", Err((11, "= expected"))),
            ("{ try ( var _ ) {} }", Err((14, "= expected"))),
            ("{ try (B a[] : b) {} }", Err((13, "= expected"))),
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
                .read(BlockGrammar)
                .map(|block| parser.weave(project(Construct::Block(block))).to_string());

            assert_eq!(
                result,
                expected
                    .map(str::to_owned)
                    .map_err(|(offset, message): (usize, &str)| {
                        ParseError::Diagnostic(Diagnostic {
                            offset,
                            message: message.to_owned(),
                        })
                    }),
                "{source}"
            );
        }
    }

    #[test]
    fn when_block_with_this_before_a_colon_then_returns_a_labeled_statement_where_javac_reads_one()
    {
        let cases: [Case; 79] = [
            (
                "{ this: a(); }",
                Ok("(Block (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))))"),
            ),
            (
                "{ this : a(); }",
                Ok("(Block (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))))"),
            ),
            (
                "{ this: while (true) { break; } }",
                Ok(
                    "(Block (LabeledStmt (WhileStmt (Parenthesized (Literal)) (Block (BreakStmt)))))",
                ),
            ),
            ("{ this: { } }", Ok("(Block (LabeledStmt (Block)))")),
            (
                "{ a: this: b(); }",
                Ok(
                    "(Block (LabeledStmt (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments))))))",
                ),
            ),
            (
                "{ if (b) this: a(); }",
                Ok(
                    "(Block (IfStmt (Parenthesized (Name)) (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments))))))",
                ),
            ),
            (
                "{ switch (a) { case 1: this: b(); } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchGroup (SwitchLabel (Literal)) (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments))))))))",
                ),
            ),
            (
                "{ this: int a = 1; }",
                Err((12, "variable declaration not allowed here")),
            ),
            (
                "{ this: while (true) { break this; } }",
                Err((28, "';' expected")),
            ),
            (
                "{ this: while (true) { continue this; } }",
                Err((31, "';' expected")),
            ),
            ("{ super: a(); }", Err((7, "'.' expected"))),
            ("{ (this): a(); }", Err((2, "not a statement"))),
            ("{ this.b: a(); }", Err((6, "not a statement"))),
            (
                "{ this /* c */ : a(); }",
                Ok("(Block (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))))"),
            ),
            (
                "{ this // c\n : a(); }",
                Ok("(Block (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))))"),
            ),
            (
                "{ /* c */ this: /* d */ a(); }",
                Ok("(Block (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))))"),
            ),
            ("{ this::m; }", Err((2, "not a statement"))),
            ("{ this ? a : b; }", Err((7, "not a statement"))),
            (
                "{ switch (a) { case 1 -> this: b(); } }",
                Err((
                    25,
                    "unexpected statement in case, expected is an expression, a block or a throw statement",
                )),
            ),
            (
                "{ switch (a) { default -> this: b(); } }",
                Err((
                    26,
                    "unexpected statement in case, expected is an expression, a block or a throw statement",
                )),
            ),
            (
                "{ switch (a) { default: this: b(); } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchGroup (SwitchLabel) (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments))))))))",
                ),
            ),
            (
                "{ int x = switch (a) { default -> this: b(); }; }",
                Err((38, "';' expected")),
            ),
            (
                "{ Runnable r = () -> { this: a(); }; }",
                Ok(
                    "(Block (LocalVariableDecl (Modifiers) (ClassType) (VariableDeclarator (Lambda (LambdaParameters) (Block (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))))))))",
                ),
            ),
            (
                "{ this: class B { } }",
                Err((8, "class, interface or enum declaration not allowed here")),
            ),
            (
                "{ this: record B() { } }",
                Err((8, "class, interface or enum declaration not allowed here")),
            ),
            (
                "{ this: this: a(); }",
                Ok(
                    "(Block (LabeledStmt (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments))))))",
                ),
            ),
            (
                "{ this: a: this: b(); }",
                Ok(
                    "(Block (LabeledStmt (LabeledStmt (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))))))",
                ),
            ),
            ("{ this: ; }", Ok("(Block (LabeledStmt (EmptyStmt)))")),
            ("{ this: this; }", Err((8, "not a statement"))),
            ("{ this: a; }", Err((8, "not a statement"))),
            (
                "{ yield: a(); }",
                Ok("(Block (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))))"),
            ),
            ("{ _: a(); }", Err((2, "underscore not allowed here"))),
            (
                "{ record: a(); }",
                Ok("(Block (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))))"),
            ),
            ("{ assert: a(); }", Err((8, "illegal start of expression"))),
            ("{ enum: a(); }", Err((6, "<identifier> expected"))),
            (
                "{ switch (a) { case this: a(); } }",
                Ok(
                    "(Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchGroup (SwitchLabel (This)) (ExpressionStmt (MethodCall (Name) (Arguments)))))))",
                ),
            ),
            ("{ x ? this : a; }", Err((4, "not a statement"))),
            (
                "{ y = x ? this : a; }",
                Ok(
                    "(Block (ExpressionStmt (Assignment (Name) (Conditional (Name) (This) (Name)))))",
                ),
            ),
            ("{ for (this: a) { } }", Err((7, "not a statement"))),
            ("{ for (this : a; ; ) { } }", Err((7, "not a statement"))),
            ("{ for (A this : a) { } }", Err((7, "not a statement"))),
            (
                "{ for (;;) this: a(); }",
                Ok(
                    "(Block (ForStmt (ForInit) (ForUpdate) (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments))))))",
                ),
            ),
            (
                "{ do this: a(); while (b); }",
                Ok(
                    "(Block (DoStmt (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))) (Parenthesized (Name))))",
                ),
            ),
            (
                "{ if (a) this: b(); else this: c(); }",
                Ok(
                    "(Block (IfStmt (Parenthesized (Name)) (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))) (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments))))))",
                ),
            ),
            (
                "{ while (a) this: b(); }",
                Ok(
                    "(Block (WhileStmt (Parenthesized (Name)) (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments))))))",
                ),
            ),
            ("{ this(): a(); }", Err((8, "';' expected"))),
            ("{ this[0]: a(); }", Err((6, "not a statement"))),
            ("{ A.this: a(); }", Err((3, "not a statement"))),
            (
                "{ this: this.a = 1; }",
                Ok(
                    "(Block (LabeledStmt (ExpressionStmt (Assignment (FieldAccess (This)) (Literal)))))",
                ),
            ),
            ("{ this: }", Err((8, "illegal start of statement"))),
            ("{ this }", Err((2, "not a statement"))),
            ("{ this: a() }", Err((11, "';' expected"))),
            ("{ this: if (a) }", Err((15, "illegal start of statement"))),
            ("{ this a; }", Err((2, "not a statement"))),
            ("{ this -> a; }", Err((2, "not a statement"))),
            ("{ this: : a(); }", Err((8, "illegal start of expression"))),
            ("{ this:: a(); }", Err((2, "not a statement"))),
            ("{ @A this: a(); }", Err((5, "illegal start of type"))),
            ("{ final this: a(); }", Err((8, "illegal start of type"))),
            ("{ try (this : a) { } }", Err((11, "')' expected"))),
            (
                "{ assert this : a; }",
                Ok("(Block (AssertStmt (This) (Name)))"),
            ),
            ("{ break this; }", Err((7, "';' expected"))),
            ("{ continue this; }", Err((10, "';' expected"))),
            (
                "{ this: break _; }",
                Err((14, "underscore not allowed here")),
            ),
            (
                "{ this: case 1: a(); }",
                Err((8, "illegal start of statement")),
            ),
            (
                "{ new this: a(); }",
                Err((
                    6,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "{ this: yield 1; }",
                Ok("(Block (LabeledStmt (YieldStmt (Literal))))"),
            ),
            (
                "{ this: return; }",
                Ok("(Block (LabeledStmt (ReturnStmt)))"),
            ),
            (
                "{ this: @A int b; }",
                Err((15, "variable declaration not allowed here")),
            ),
            (
                "{ this: final int b = 1; }",
                Err((18, "variable declaration not allowed here")),
            ),
            (
                "{ this: sealed class B { } }",
                Err((8, "sealed or non-sealed local classes are not allowed")),
            ),
            (
                "{ this: switch (a) { } }",
                Ok("(Block (LabeledStmt (SwitchStmt (Parenthesized (Name)) (SwitchBlock))))"),
            ),
            (
                "{ this: try { } finally { this: a(); } }",
                Ok(
                    "(Block (LabeledStmt (TryStmt (Block) (FinallyClause (Block (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))))))))",
                ),
            ),
            (
                "{ this: synchronized (this) { } }",
                Ok("(Block (LabeledStmt (SynchronizedStmt (Parenthesized (This)) (Block))))"),
            ),
            (
                "{ this: var a = 1; }",
                Err((12, "variable declaration not allowed here")),
            ),
            (
                "{ this: throw a; }",
                Ok("(Block (LabeledStmt (ThrowStmt (Name))))"),
            ),
            (
                "{ this: a b; }",
                Err((10, "variable declaration not allowed here")),
            ),
            ("{ this++: a(); }", Err((8, "';' expected"))),
            (
                "{ this:\n\n  // c\n  a(); }",
                Ok("(Block (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))))"),
            ),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect(source);
            let mut parser = Parser::from(&scanned);

            let result = parser
                .read(BlockGrammar)
                .map(|block| parser.weave(project(Construct::Block(block))).to_string());

            assert_eq!(
                result,
                expected
                    .map(str::to_owned)
                    .map_err(|(offset, message): (usize, &str)| {
                        ParseError::Diagnostic(Diagnostic {
                            offset,
                            message: message.to_owned(),
                        })
                    }),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_label_named_this_in_each_body_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 22] = [
            (
                "class A { A() { this: this(); } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ConstructorDecl (Modifiers) (FormalParameters) (Block (LabeledStmt (ExpressionStmt (MethodCall (This) (Arguments)))))))))",
                ),
            ),
            (
                "class A { A() { this: a(); this(); } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ConstructorDecl (Modifiers) (FormalParameters) (Block (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))) (ExpressionStmt (MethodCall (This) (Arguments))))))))",
                ),
            ),
            (
                "class A { { this: a(); } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (Initializer (Modifiers) (Block (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))))))))",
                ),
            ),
            (
                "class A { static { this: a(); } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (Initializer (Modifiers) (Block (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))))))))",
                ),
            ),
            (
                "class A { void f(@X(() -> { this: a(); }) int c) { } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (FormalParameter (Modifiers (Annotation (QualifiedName) (AnnotationArguments (Lambda (LambdaParameters) (Block (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments))))))))) (PrimitiveType))) (Block)))))",
                ),
            ),
            (
                "class A { void f(@X(() -> { this: while (true) { break this; } }) int c) { } }",
                Err((54, "';' expected")),
            ),
            (
                "class A { void f(@X(() -> { this: while (true) { continue this; } }) int c) { } }",
                Err((57, "';' expected")),
            ),
            (
                "class A { void f(@X(() -> { this::m; }) int c) { } }",
                Err((28, "not a statement")),
            ),
            (
                "class A { void f(@X(() -> { for (this: a) { } }) int c) { } }",
                Err((33, "not a statement")),
            ),
            (
                "class A { void f(@X(() -> { a: this: b(); }) int c) { } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (FormalParameter (Modifiers (Annotation (QualifiedName) (AnnotationArguments (Lambda (LambdaParameters) (Block (LabeledStmt (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))))))))) (PrimitiveType))) (Block)))))",
                ),
            ),
            (
                "class A { void f(@X(() -> { this a; }) int c) { } }",
                Err((28, "not a statement")),
            ),
            (
                "class A { void f(int b, @X(() -> { this: a(); }) int c) { } }",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (FormalParameter (Modifiers) (PrimitiveType)) (FormalParameter (Modifiers (Annotation (QualifiedName) (AnnotationArguments (Lambda (LambdaParameters) (Block (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments))))))))) (PrimitiveType))) (Block)))))",
                ),
            ),
            (
                "void main() { this: a(); }",
                Ok(
                    "(CompilationUnit (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))))))",
                ),
            ),
            (
                "record A() { A { this: a(); } }",
                Ok(
                    "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader) (ClassBody (CompactConstructorDecl (Modifiers) (Block (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))))))))",
                ),
            ),
            (
                "enum A { B { void f() { this: a(); } } }",
                Ok(
                    "(CompilationUnit (EnumDecl (Modifiers) (EnumBody (EnumConstant (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))))))))))",
                ),
            ),
            (
                "interface A { default void f() { this: a(); } }",
                Ok(
                    "(CompilationUnit (InterfaceDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (LabeledStmt (ExpressionStmt (MethodCall (Name) (Arguments)))))))))",
                ),
            ),
            ("class A { this: a(); }", Err((10, "illegal start of type"))),
            ("class A { int x = this: a(); }", Err((22, "';' expected"))),
            (
                "class A { void f() { this:",
                Err((26, "reached end of file while parsing")),
            ),
            ("class A { void f() { this", Err((21, "not a statement"))),
            (
                "class A { void f() { this: a(",
                Err((29, "reached end of file while parsing")),
            ),
            (
                "class A { void f() { this: {",
                Err((28, "reached end of file while parsing")),
            ),
        ];
        for (source, expected) in cases {
            let result = parse(source).map(|unit| Node::from(&unit).to_string());

            assert_eq!(
                result,
                expected
                    .map(str::to_owned)
                    .map_err(|(offset, message): (usize, &str)| {
                        ParseError::Diagnostic(Diagnostic {
                            offset,
                            message: message.to_owned(),
                        })
                    }),
                "{source}"
            );
        }
    }
}
