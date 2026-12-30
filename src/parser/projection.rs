use super::annotated::{AnnotatedName, AnnotatedReference, Qualifier, Selected, Unreferenced};
use super::blocks::{
    Block, BlockStatement, EmbeddedStatement, Executable, ForInit, ForUpdate, LocalVariable,
    Modifiers, Resource, Statement, StatementExpressions,
};
use super::case_labels::{CaseLabel, CaseLabels};
use super::continued::{Conditioning, Enclosing, Operated};
use super::control::{Catch, Condition, Handled, Resources, Simple, Thrown};
use super::creators::{ArrayInitializer, Created, Creator, Elements, Inner, Instance, Sized};
use super::grammar::{Closing, Lexeme};
use super::instanceof::{Referenced, Target, Tested, TestedType, TypeRest};
use super::lambdas::{
    Body, Declarations, Enclosed, Explicit, Implicit, Lambda, Listed, Parameters,
};
use super::modifiers::Annotation;
use super::names::{Arrayed, BasicTerm, Generic, Named, Read, Typed};
use super::operators::{Assigned, Branches, Conditioned, Operand, Operation};
use super::parens::{Cast, Parenthesized};
use super::patterns::{Components, Pattern};
use super::selectors::{
    self, Call, ClassLiteral, End, Head, Index, Invoked, Qualident, Qualified, Reference, Rest,
    Segment, Select, SuperSuffix,
};
use super::switch::{Entry, Label, RuleBody, Switch, SwitchBlock};
use super::syntax::NodeKind;
use super::types::{
    Argument, ArgumentType, Base, BaseKind, ClassType, CreatorArguments, Dimension, Type,
    TypeArguments, TypeOrVoid,
};
use super::units::{Directive, Import, ImportTail, ModuleBody, PackageBody, QualifiedName};

#[derive(Clone)]
pub(crate) struct Tree {
    pub(super) kind: NodeKind,
    pub(super) children: Vec<Piece>,
}

#[derive(Clone)]
pub(crate) enum Piece {
    Token(Lexeme),
    Tree(Tree),
}

impl From<Tree> for Piece {
    fn from(tree: Tree) -> Self {
        Piece::Tree(tree)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Root {
    Unary(Lexeme),
    Node(NodeKind),
}

impl From<Root> for NodeKind {
    fn from(root: Root) -> Self {
        match root {
            Root::Unary(_) => NodeKind::Unary,
            Root::Node(kind) => kind,
        }
    }
}

pub(super) trait Rooted {
    fn root(&self) -> Root;
}

trait Making {
    fn kind(&self) -> NodeKind;
}

trait Rerooting {
    fn reroot(&self, base: Root) -> Root;
}

pub(super) trait Selecting {
    fn on(self, base: Tree) -> Tree;
}

pub(super) trait Dotted {
    fn after(self, base: Tree, dot: Lexeme) -> Tree;
}

pub(super) enum Construct {
    Package {
        modifiers: Tree,
        keyword: Lexeme,
        body: PackageBody,
    },
    Import {
        keyword: Lexeme,
        body: Import,
    },
    Module {
        modifiers: Tree,
        open: Option<Lexeme>,
        keyword: Lexeme,
        body: ModuleBody,
    },
    Dimension(Dimension),
    Type(Type),
    ArrayInitializer(ArrayInitializer),
    TypeOrVoid(TypeOrVoid),
    Block(Block),
}

pub(super) fn project(construct: Construct) -> Tree {
    let token = Piece::Token;
    let qualified = |name: QualifiedName| {
        let children = std::iter::once(name.first)
            .chain(name.rest.into_iter().flat_map(|(dot, part)| [dot, part]))
            .map(token)
            .collect();
        Piece::Tree(Tree {
            kind: NodeKind::QualifiedName,
            children,
        })
    };
    let separated = |names: Vec<(Lexeme, QualifiedName)>| {
        names
            .into_iter()
            .flat_map(|(separator, name)| [token(separator), qualified(name)])
            .collect::<Vec<_>>()
    };
    match construct {
        Construct::Package {
            modifiers,
            keyword,
            body,
        } => Tree {
            kind: NodeKind::PackageDecl,
            children: [Piece::Tree(modifiers), token(keyword), qualified(body.name)]
                .into_iter()
                .chain([token(body.semicolon)])
                .collect(),
        },
        Construct::Import { keyword, body } => {
            let children = match body {
                Import::Module {
                    module,
                    name,
                    semicolon,
                } => std::iter::once(keyword)
                    .chain([module, name.first])
                    .chain(name.rest.into_iter().flat_map(|(dot, part)| [dot, part]))
                    .chain([semicolon])
                    .map(token)
                    .collect(),
                Import::Type {
                    static_,
                    first,
                    dot,
                    tail,
                    semicolon,
                } => {
                    let tail: Vec<Lexeme> = match tail {
                        ImportTail::Star(star) => vec![star],
                        ImportTail::Names { name, more, star } => std::iter::once(name)
                            .chain(more.into_iter().flat_map(|(dot, part)| [dot, part]))
                            .chain(star.into_iter().flat_map(|(dot, star)| [dot, star]))
                            .collect(),
                    };
                    std::iter::once(keyword)
                        .chain(static_)
                        .chain([first, dot])
                        .chain(tail)
                        .chain([semicolon])
                        .map(token)
                        .collect()
                }
            };
            Tree {
                kind: NodeKind::ImportDecl,
                children,
            }
        }
        Construct::Module {
            modifiers,
            open,
            keyword,
            body,
        } => {
            let directives = body.directives.into_iter().map(|directive| {
                let children: Vec<Piece> = match directive {
                    Directive::Requires {
                        word,
                        modifiers,
                        name,
                        semicolon,
                    } => std::iter::once(word)
                        .chain(modifiers)
                        .map(token)
                        .chain([qualified(name), token(semicolon)])
                        .collect(),
                    Directive::Exports {
                        word,
                        name,
                        targets,
                        semicolon,
                    } => [token(word), qualified(name)]
                        .into_iter()
                        .chain(targets.into_iter().flat_map(|targets| {
                            [token(targets.to), qualified(targets.first)]
                                .into_iter()
                                .chain(separated(targets.rest))
                        }))
                        .chain([token(semicolon)])
                        .collect(),
                    Directive::Provides {
                        word,
                        name,
                        with,
                        first,
                        rest,
                        semicolon,
                    } => [token(word), qualified(name), token(with), qualified(first)]
                        .into_iter()
                        .chain(separated(rest))
                        .chain([token(semicolon)])
                        .collect(),
                    Directive::Uses {
                        word,
                        name,
                        semicolon,
                    } => vec![token(word), qualified(name), token(semicolon)],
                };
                Piece::Tree(Tree {
                    kind: NodeKind::ModuleDirective,
                    children,
                })
            });
            Tree {
                kind: NodeKind::ModuleDecl,
                children: std::iter::once(Piece::Tree(modifiers))
                    .chain(open.into_iter().chain([keyword]).map(token))
                    .chain([qualified(body.name), token(body.left)])
                    .chain(directives)
                    .chain([token(body.right)])
                    .collect(),
            }
        }
        Construct::Dimension(dimension) => Tree {
            kind: NodeKind::Dimension,
            children: dimension
                .annotations
                .into_iter()
                .map(Piece::from)
                .chain([token(dimension.open), token(dimension.close)])
                .collect(),
        },
        Construct::Type(ty) => ty.tree(),
        Construct::ArrayInitializer(initializer) => initializer.tree(),
        Construct::TypeOrVoid(ty) => ty.tree(),
        Construct::Block(block) => Tree {
            kind: NodeKind::Block,
            children: std::iter::once(token(block.open))
                .chain(block.statements.into_iter().map(Piece::from))
                .chain([token(block.close)])
                .collect(),
        },
    }
}

impl From<BlockStatement> for Piece {
    fn from(statement: BlockStatement) -> Self {
        match statement {
            BlockStatement::Simple(simple) => Piece::from(*simple),
            BlockStatement::Read(statement) => Piece::Tree(Tree::from(statement)),
        }
    }
}

impl From<EmbeddedStatement> for Piece {
    fn from(statement: EmbeddedStatement) -> Self {
        match statement {
            EmbeddedStatement::Simple(simple) => Piece::from(*simple),
            EmbeddedStatement::Executable(executable) => Piece::Tree(Tree::from(executable)),
        }
    }
}

impl From<Executable> for Tree {
    fn from(executable: Executable) -> Self {
        match executable {
            Executable::Labeled(labeled) => Tree {
                kind: NodeKind::LabeledStmt,
                children: vec![
                    Piece::Token(labeled.label),
                    Piece::Token(labeled.colon),
                    Piece::from(labeled.statement),
                ],
            },
            Executable::Expression {
                expression,
                semicolon,
            } => Tree {
                kind: NodeKind::ExpressionStmt,
                children: vec![expression.into(), Piece::Token(semicolon)],
            },
        }
    }
}

fn declared(variable: LocalVariable) -> Vec<Piece> {
    let modifiers = match variable.modifiers {
        Modifiers::Absent => Piece::Tree(Tree {
            kind: NodeKind::Modifiers,
            children: Vec::new(),
        }),
        Modifiers::Read(modifiers) => Piece::from(modifiers),
    };
    [modifiers, Piece::Tree(variable.ty.tree())]
        .into_iter()
        .chain(Vec::from(variable.declarators))
        .collect()
}

impl From<Condition> for Piece {
    fn from(parenthesized: Condition) -> Self {
        Piece::Tree(Tree {
            kind: NodeKind::Parenthesized,
            children: vec![
                Piece::Token(parenthesized.open),
                parenthesized.expression.into(),
                Piece::Token(parenthesized.close),
            ],
        })
    }
}

impl From<Resources> for Piece {
    fn from(resources: Resources) -> Self {
        let resource = |resource: Resource| Piece::Tree(Tree::from(resource));
        Piece::Tree(Tree {
            kind: NodeKind::ResourceSpecification,
            children: [Piece::Token(resources.open), resource(resources.first)]
                .into_iter()
                .chain(
                    resources
                        .rest
                        .into_iter()
                        .flat_map(|(semicolon, next)| [Piece::Token(semicolon), resource(next)]),
                )
                .chain(resources.trailing.map(Piece::Token))
                .chain([Piece::Token(resources.close)])
                .collect(),
        })
    }
}

impl From<Catch> for Piece {
    fn from(catch: Catch) -> Self {
        let ty = |ty| Piece::Tree(project(Construct::from(ty)));
        let types = Tree {
            kind: NodeKind::CatchType,
            children: std::iter::once(ty(catch.first))
                .chain(
                    catch
                        .rest
                        .into_iter()
                        .flat_map(|(bar, next)| [Piece::Token(bar), ty(next)]),
                )
                .collect(),
        };
        Piece::Tree(Tree {
            kind: NodeKind::CatchClause,
            children: [
                Piece::Token(catch.keyword),
                Piece::Token(catch.open),
                Piece::from(catch.modifiers),
                Piece::Tree(types),
            ]
            .into_iter()
            .chain(std::iter::once(Piece::Token(catch.name)))
            .chain(
                catch
                    .dimensions
                    .into_iter()
                    .map(|dimension| Piece::Tree(project(Construct::Dimension(dimension)))),
            )
            .chain([
                Piece::Token(catch.close),
                Piece::Tree(project(Construct::Block(catch.body))),
            ])
            .collect(),
        })
    }
}

impl From<Pattern> for Piece {
    fn from(pattern: Pattern) -> Self {
        let (kind, children) = match pattern {
            Pattern::Any { underscore } => {
                (NodeKind::MatchAllPattern, vec![Piece::Token(underscore)])
            }
            Pattern::Binding {
                modifiers,
                ty,
                rest,
                name,
            } => (
                NodeKind::TypePattern,
                vec![
                    Piece::from(modifiers),
                    Piece::Tree(rest.on(ty.tree())),
                    Piece::Token(name),
                ],
            ),
            Pattern::Record {
                modifiers,
                ty,
                rest,
                components,
            } => (
                NodeKind::RecordPattern,
                [Piece::from(modifiers), Piece::Tree(rest.on(ty.tree()))]
                    .into_iter()
                    .chain(Vec::from(*components))
                    .collect(),
            ),
        };
        Piece::Tree(Tree { kind, children })
    }
}

impl From<Components> for Vec<Piece> {
    fn from(components: Components) -> Self {
        std::iter::once(Piece::Token(components.open))
            .chain(components.listed.into_iter().flat_map(|(first, rest)| {
                std::iter::once(Piece::from(first)).chain(
                    rest.into_iter()
                        .flat_map(|(comma, pattern)| [Piece::Token(comma), Piece::from(pattern)]),
                )
            }))
            .chain([Piece::Token(components.close)])
            .collect()
    }
}

impl From<CaseLabel> for Piece {
    fn from(label: CaseLabel) -> Self {
        match label {
            CaseLabel::Default(keyword) => Piece::Token(keyword),
            CaseLabel::Pattern(pattern) => (*pattern).into(),
            CaseLabel::Null(constant) | CaseLabel::Constant(constant) => {
                Tree::from(constant).into()
            }
        }
    }
}

impl From<CaseLabels> for Vec<Piece> {
    fn from(labels: CaseLabels) -> Self {
        std::iter::once(Piece::from(labels.first))
            .chain(
                labels
                    .rest
                    .into_iter()
                    .flat_map(|(comma, label)| [Piece::Token(comma), label.into()]),
            )
            .collect()
    }
}

impl From<Thrown> for Piece {
    fn from(thrown: Thrown) -> Self {
        Piece::Tree(Tree {
            kind: NodeKind::ThrowStmt,
            children: vec![
                Piece::Token(thrown.keyword),
                thrown.value.into(),
                Piece::Token(thrown.semicolon),
            ],
        })
    }
}

impl From<Label> for Piece {
    fn from(label: Label) -> Self {
        let children = match label {
            Label::Default(keyword) => vec![Piece::Token(keyword)],
            Label::Case {
                keyword,
                labels,
                guard,
            } => std::iter::once(Piece::Token(keyword))
                .chain(Vec::from(*labels))
                .chain(guard.map(|guard| {
                    Piece::Tree(Tree {
                        kind: NodeKind::Guard,
                        children: vec![Piece::Token(guard.keyword), guard.condition.into()],
                    })
                }))
                .collect(),
        };
        Piece::Tree(Tree {
            kind: NodeKind::SwitchLabel,
            children,
        })
    }
}

impl From<RuleBody> for Piece {
    fn from(body: RuleBody) -> Self {
        let statement = |expression: Piece, semicolon| {
            Piece::Tree(Tree {
                kind: NodeKind::ExpressionStmt,
                children: vec![expression, Piece::Token(semicolon)],
            })
        };
        match body {
            RuleBody::Block(block) => Piece::Tree(project(Construct::Block(block))),
            RuleBody::Throw(thrown) => thrown.into(),
            RuleBody::Expression {
                expression,
                semicolon,
            } => statement(expression.into(), semicolon),
            RuleBody::Value { value, semicolon } => statement(value.into(), semicolon),
        }
    }
}

impl From<Entry> for Piece {
    fn from(entry: Entry) -> Self {
        match entry {
            Entry::Rule { label, arrow, body } => Piece::Tree(Tree {
                kind: NodeKind::SwitchRule,
                children: vec![label.into(), Piece::Token(arrow), body.into()],
            }),
            Entry::Group {
                label,
                colon,
                statements,
            } => Piece::Tree(Tree {
                kind: NodeKind::SwitchGroup,
                children: [label.into(), Piece::Token(colon)]
                    .into_iter()
                    .chain(statements.into_iter().map(Piece::from))
                    .collect(),
            }),
        }
    }
}

impl From<SwitchBlock> for Piece {
    fn from(block: SwitchBlock) -> Self {
        Piece::Tree(Tree {
            kind: NodeKind::SwitchBlock,
            children: std::iter::once(Piece::Token(block.open))
                .chain(block.entries.into_iter().map(Piece::from))
                .chain([Piece::Token(block.close)])
                .collect(),
        })
    }
}

impl Making for Switch {
    fn kind(&self) -> NodeKind {
        NodeKind::SwitchExpr
    }
}

impl From<Switch> for Tree {
    fn from(switch: Switch) -> Self {
        let kind = switch.kind();
        let Condition {
            open,
            expression,
            close,
        } = switch.selector;
        Tree {
            kind,
            children: vec![
                Piece::Token(switch.keyword),
                Piece::Token(open),
                expression.into(),
                Piece::Token(close),
                switch.block.into(),
            ],
        }
    }
}

impl From<Simple> for Piece {
    fn from(simple: Simple) -> Self {
        let token = Piece::Token;
        let block = |block| Piece::Tree(project(Construct::Block(block)));
        let tree = |kind, children| Piece::Tree(Tree { kind, children });
        match simple {
            Simple::Block(body) => block(body),
            Simple::If(statement) => tree(
                NodeKind::IfStmt,
                [
                    token(statement.keyword),
                    statement.condition.into(),
                    statement.then.into(),
                ]
                .into_iter()
                .chain(
                    statement
                        .otherwise
                        .into_iter()
                        .flat_map(|(keyword, otherwise)| [token(keyword), otherwise.into()]),
                )
                .collect(),
            ),
            Simple::While {
                keyword,
                condition,
                body,
            } => tree(
                NodeKind::WhileStmt,
                vec![token(keyword), condition.into(), body.into()],
            ),
            Simple::Do(statement) => tree(
                NodeKind::DoStmt,
                vec![
                    token(statement.keyword),
                    statement.body.into(),
                    token(statement.until),
                    statement.condition.into(),
                    token(statement.semicolon),
                ],
            ),
            Simple::For(statement) => tree(
                NodeKind::ForStmt,
                [
                    token(statement.keyword),
                    token(statement.open),
                    Piece::Tree(Tree::from(statement.init)),
                    token(statement.first),
                ]
                .into_iter()
                .chain(statement.condition.map(Piece::from))
                .chain([
                    token(statement.second),
                    Piece::Tree(Tree::from(statement.update)),
                    token(statement.close),
                    statement.body.into(),
                ])
                .collect(),
            ),
            Simple::ForEach(statement) => tree(
                NodeKind::ForEachStmt,
                vec![
                    token(statement.keyword),
                    token(statement.open),
                    Piece::Tree(Tree::from(statement.variable)),
                    token(statement.colon),
                    statement.expression.into(),
                    token(statement.close),
                    statement.body.into(),
                ],
            ),
            Simple::Try(statement) => {
                let (resources, catches, finally) = match statement.handled {
                    Handled::Resources {
                        resources,
                        catches,
                        finally,
                    } => (Some(resources), catches, finally),
                    Handled::Caught {
                        first,
                        rest,
                        finally,
                    } => (None, std::iter::once(*first).chain(rest).collect(), finally),
                    Handled::Finally(finally) => (None, Vec::new(), Some(finally)),
                };
                tree(
                    NodeKind::TryStmt,
                    std::iter::once(token(statement.keyword))
                        .chain(resources.map(Piece::from))
                        .chain([block(statement.body)])
                        .chain(catches.into_iter().map(Piece::from))
                        .chain(finally.map(|(keyword, body)| {
                            tree(NodeKind::FinallyClause, vec![token(keyword), block(body)])
                        }))
                        .collect(),
                )
            }
            Simple::Synchronized {
                keyword,
                lock,
                body,
            } => tree(
                NodeKind::SynchronizedStmt,
                vec![token(keyword), lock.into(), block(body)],
            ),
            Simple::Return {
                keyword,
                value,
                semicolon,
            } => tree(
                NodeKind::ReturnStmt,
                std::iter::once(token(keyword))
                    .chain(value.map(Piece::from))
                    .chain([token(semicolon)])
                    .collect(),
            ),
            Simple::Throw(thrown) => thrown.into(),
            Simple::Switch(switch) => tree(
                NodeKind::SwitchStmt,
                vec![
                    token(switch.keyword),
                    switch.selector.into(),
                    switch.block.into(),
                ],
            ),
            Simple::Yield(yielded) => tree(
                NodeKind::YieldStmt,
                vec![
                    token(yielded.keyword),
                    yielded.value.into(),
                    token(yielded.semicolon),
                ],
            ),
            Simple::Break {
                keyword,
                label,
                semicolon,
            } => tree(
                NodeKind::BreakStmt,
                std::iter::once(token(keyword))
                    .chain(label.map(token))
                    .chain([token(semicolon)])
                    .collect(),
            ),
            Simple::Continue {
                keyword,
                label,
                semicolon,
            } => tree(
                NodeKind::ContinueStmt,
                std::iter::once(token(keyword))
                    .chain(label.map(token))
                    .chain([token(semicolon)])
                    .collect(),
            ),
            Simple::Empty(semicolon) => tree(NodeKind::EmptyStmt, vec![token(semicolon)]),
            Simple::Assert {
                keyword,
                condition,
                message,
                semicolon,
            } => tree(
                NodeKind::AssertStmt,
                [token(keyword), condition.into()]
                    .into_iter()
                    .chain(
                        message
                            .into_iter()
                            .flat_map(|(colon, message)| [token(colon), message.into()]),
                    )
                    .chain([token(semicolon)])
                    .collect(),
            ),
        }
    }
}

impl From<StatementExpressions> for Vec<Piece> {
    fn from(expressions: StatementExpressions) -> Self {
        std::iter::once(expressions.first.into())
            .chain(
                expressions
                    .rest
                    .into_iter()
                    .flat_map(|(comma, expression)| [Piece::Token(comma), expression.into()]),
            )
            .collect()
    }
}

impl From<LocalVariable> for Tree {
    fn from(variable: LocalVariable) -> Self {
        Tree {
            kind: NodeKind::LocalVariableDecl,
            children: declared(variable),
        }
    }
}

impl From<ForInit> for Tree {
    fn from(init: ForInit) -> Self {
        let children = match init {
            ForInit::Empty => Vec::new(),
            ForInit::Variable(variable) => vec![Piece::Tree(Tree::from(*variable))],
            ForInit::Expressions(expressions) => Vec::from(*expressions),
        };
        Tree {
            kind: NodeKind::ForInit,
            children,
        }
    }
}

impl From<ForUpdate> for Tree {
    fn from(update: ForUpdate) -> Self {
        let children = match update {
            ForUpdate::Empty => Vec::new(),
            ForUpdate::Expressions(expressions) => Vec::from(*expressions),
        };
        Tree {
            kind: NodeKind::ForUpdate,
            children,
        }
    }
}

impl From<Resource> for Tree {
    fn from(resource: Resource) -> Self {
        let children = match resource {
            Resource::Variable(variable) => declared(*variable),
            Resource::Expression(tree) => vec![tree.into()],
            Resource::Type(class) => vec![Piece::Tree(class.tree())],
        };
        Tree {
            kind: NodeKind::Resource,
            children,
        }
    }
}

impl From<Statement> for Tree {
    fn from(statement: Statement) -> Self {
        match statement {
            Statement::Class { declaration, .. } => Tree {
                kind: NodeKind::LocalClassDecl,
                children: vec![Piece::Tree(Tree::from(*declaration))],
            },
            Statement::Variable {
                variable,
                semicolon,
                ..
            } => Tree {
                kind: NodeKind::LocalVariableDecl,
                children: declared(*variable)
                    .into_iter()
                    .chain([Piece::Token(semicolon)])
                    .collect(),
            },
            Statement::Executable(executable) => Tree::from(executable),
        }
    }
}

pub(super) trait Projected {
    fn tree(self) -> Tree;
}

impl<A: Projected> Projected for Type<A> {
    fn tree(self) -> Tree {
        let base = self.base.tree();
        match self.dimensions.is_empty() {
            true => base,
            false => Tree {
                kind: NodeKind::ArrayType,
                children: std::iter::once(Piece::Tree(base))
                    .chain(
                        self.dimensions
                            .into_iter()
                            .map(|dimension| Piece::Tree(project(Construct::Dimension(dimension)))),
                    )
                    .collect(),
            },
        }
    }
}

impl<A: Projected> Projected for Base<A> {
    fn tree(self) -> Tree {
        let annotations = self.annotations.into_iter().map(Piece::from);
        match self.kind {
            BaseKind::Primitive(keyword) => Tree {
                kind: NodeKind::PrimitiveType,
                children: annotations.chain([Piece::Token(keyword)]).collect(),
            },
            BaseKind::Class(class) => {
                let class = class.tree();
                Tree {
                    kind: class.kind,
                    children: annotations.chain(class.children).collect(),
                }
            }
        }
    }
}

impl<A: Projected> Projected for ClassType<A> {
    fn tree(self) -> Tree {
        let listed =
            |arguments: Option<A>| arguments.map(|arguments| Piece::Tree(arguments.tree()));
        let members: Vec<Piece> = self
            .members
            .into_iter()
            .flat_map(|member| {
                member
                    .lost
                    .into_iter()
                    .map(Piece::from)
                    .chain([Piece::Token(member.dot)])
                    .chain(member.annotations.into_iter().map(Piece::from))
                    .chain([Piece::Token(member.name)])
                    .chain(listed(member.arguments))
            })
            .collect();
        Tree {
            kind: NodeKind::ClassType,
            children: std::iter::once(Piece::Token(self.name.lexeme))
                .chain(listed(self.arguments))
                .chain(members)
                .collect(),
        }
    }
}

impl Projected for TypeOrVoid {
    fn tree(self) -> Tree {
        match self {
            TypeOrVoid::Void {
                annotations,
                keyword,
            } => Tree {
                kind: NodeKind::VoidType,
                children: annotations
                    .into_iter()
                    .map(Piece::from)
                    .chain([Piece::Token(keyword)])
                    .collect(),
            },
            TypeOrVoid::Type(ty) => ty.tree(),
        }
    }
}

impl<A: Projected> Projected for TypeArguments<A> {
    fn tree(self) -> Tree {
        let close = match self.close {
            Closing::Whole(close) | Closing::Split(close) => Piece::Token(close),
        };
        Tree {
            kind: NodeKind::TypeArguments,
            children: std::iter::once(Piece::Token(self.open))
                .chain([Piece::Tree(self.first.tree())])
                .chain(
                    self.rest
                        .into_iter()
                        .flat_map(|(comma, next)| [Piece::Token(comma), Piece::Tree(next.tree())]),
                )
                .chain([close])
                .collect(),
        }
    }
}

impl<A: Projected> Projected for CreatorArguments<A> {
    fn tree(self) -> Tree {
        match self {
            CreatorArguments::Diamond { open, close } => Tree {
                kind: NodeKind::TypeArguments,
                children: vec![Piece::Token(open), Piece::Token(close)],
            },
            CreatorArguments::Arguments(arguments) => arguments.tree(),
        }
    }
}

impl Projected for Argument {
    fn tree(self) -> Tree {
        match self {
            Argument::Type(ty) => ty.tree(),
            Argument::Wildcard {
                annotations,
                question,
                bound,
            } => {
                Tree {
                    kind: NodeKind::Wildcard,
                    children: annotations
                        .into_iter()
                        .map(Piece::from)
                        .chain([Piece::Token(question)])
                        .chain(bound.into_iter().flat_map(|(keyword, ty)| {
                            [Piece::Token(keyword), Piece::Tree(ty.tree())]
                        }))
                        .collect(),
                }
            }
        }
    }
}

impl Projected for ArgumentType {
    fn tree(self) -> Tree {
        self.rest.on(project(Construct::TypeOrVoid(self.ty)))
    }
}

impl Selecting for TypeRest {
    fn on(self, base: Tree) -> Tree {
        let selected = self.selected.into_iter().fold(base, |base, selected| Tree {
            kind: NodeKind::ClassType,
            children: match base {
                Tree {
                    kind: NodeKind::PrimitiveType,
                    children,
                } => children,
                base => vec![Piece::Tree(base)],
            }
            .into_iter()
            .chain(selected.annotations.into_iter().map(Piece::from))
            .chain([Piece::Token(selected.dot)])
            .chain(selected.type_annotations.into_iter().map(Piece::from))
            .chain([Piece::Token(selected.name)])
            .chain(
                selected
                    .arguments
                    .map(|arguments| Piece::Tree(arguments.tree())),
            )
            .collect(),
        });
        match self.bracketed {
            Some(bracketed) => Tree {
                kind: NodeKind::ArrayType,
                children: [
                    Piece::Tree(selected),
                    Piece::Tree(project(Construct::Dimension(bracketed.first))),
                ]
                .into_iter()
                .chain(
                    bracketed
                        .dimensions
                        .into_iter()
                        .map(|dimension| Piece::Tree(project(Construct::Dimension(dimension)))),
                )
                .collect(),
            },
            None => selected,
        }
    }
}

impl<S: Selecting> Selecting for Option<S> {
    fn on(self, base: Tree) -> Tree {
        match self {
            Some(selector) => selector.on(base),
            None => base,
        }
    }
}

impl<S: Selecting> Selecting for Vec<S> {
    fn on(self, base: Tree) -> Tree {
        self.into_iter()
            .fold(base, |selected, selector| selector.on(selected))
    }
}

impl<S: Making> Rerooting for Option<S> {
    fn reroot(&self, base: Root) -> Root {
        match self {
            Some(selector) => Root::Node(selector.kind()),
            None => base,
        }
    }
}

impl<S: Making> Rerooting for Vec<S> {
    fn reroot(&self, base: Root) -> Root {
        match self.last() {
            Some(selector) => Root::Node(selector.kind()),
            None => base,
        }
    }
}

impl From<Call> for Piece {
    fn from(call: Call) -> Self {
        Piece::Tree(Tree {
            kind: NodeKind::Arguments,
            children: std::iter::once(Piece::Token(call.open))
                .chain(call.listed.into_iter().flat_map(|(first, rest)| {
                    std::iter::once(Piece::from(Tree::from(*first))).chain(
                        rest.into_iter().flat_map(|(comma, argument)| {
                            [Piece::Token(comma), Piece::from(Tree::from(argument))]
                        }),
                    )
                }))
                .chain([Piece::Token(call.close)])
                .collect(),
        })
    }
}

impl Making for Call {
    fn kind(&self) -> NodeKind {
        NodeKind::MethodCall
    }
}

impl Selecting for Call {
    fn on(self, base: Tree) -> Tree {
        Tree {
            kind: self.kind(),
            children: vec![base.into(), Piece::from(self)],
        }
    }
}

impl Making for Index {
    fn kind(&self) -> NodeKind {
        NodeKind::ArrayAccess
    }
}

impl Selecting for Index {
    fn on(self, base: Tree) -> Tree {
        Tree {
            kind: self.kind(),
            children: vec![
                base.into(),
                Piece::Token(self.open),
                Tree::from(*self.index).into(),
                Piece::Token(self.close),
            ],
        }
    }
}

impl Making for Reference {
    fn kind(&self) -> NodeKind {
        NodeKind::MethodReference
    }
}

impl Selecting for Reference {
    fn on(self, base: Tree) -> Tree {
        Tree {
            kind: self.kind(),
            children: [base.into(), Piece::Token(self.colons)]
                .into_iter()
                .chain(
                    self.arguments
                        .map(|arguments| Piece::Tree(arguments.tree())),
                )
                .chain([Piece::Token(self.name)])
                .collect(),
        }
    }
}

impl Making for ClassLiteral {
    fn kind(&self) -> NodeKind {
        NodeKind::ClassLiteral
    }
}

impl Selecting for ClassLiteral {
    fn on(self, base: Tree) -> Tree {
        Tree {
            kind: self.kind(),
            children: vec![
                base.into(),
                Piece::Token(self.dot),
                Piece::Token(self.keyword),
            ],
        }
    }
}

impl Making for SuperSuffix {
    fn kind(&self) -> NodeKind {
        match self {
            SuperSuffix::Call(call) => call.kind(),
            SuperSuffix::Reference(reference) => reference.kind(),
            SuperSuffix::Select(_, select) => select.kind(),
        }
    }
}

impl Selecting for SuperSuffix {
    fn on(self, base: Tree) -> Tree {
        match self {
            SuperSuffix::Call(call) => call.on(base),
            SuperSuffix::Reference(reference) => reference.on(base),
            SuperSuffix::Select(dot, select) => select.after(base, dot),
        }
    }
}

impl Making for Rest {
    fn kind(&self) -> NodeKind {
        match self {
            Rest::Index(index) => index.kind(),
            Rest::Reference(reference) => reference.kind(),
            Rest::Dotted(_, dotted) => dotted.kind(),
        }
    }
}

impl Selecting for Rest {
    fn on(self, base: Tree) -> Tree {
        match self {
            Rest::Index(index) => index.on(base),
            Rest::Reference(reference) => reference.on(base),
            Rest::Dotted(dot, dotted) => dotted.after(base, dot),
        }
    }
}

impl Making for End {
    fn kind(&self) -> NodeKind {
        match self {
            End::Call(call) => call.kind(),
            End::Index(index) => index.kind(),
            End::Dotted(_, qualified) => qualified.kind(),
        }
    }
}

impl Selecting for End {
    fn on(self, base: Tree) -> Tree {
        match self {
            End::Call(call) => call.on(base),
            End::Index(index) => index.on(base),
            End::Dotted(dot, qualified) => qualified.after(base, dot),
        }
    }
}

impl Rerooting for Qualident {
    fn reroot(&self, base: Root) -> Root {
        self.end.reroot(match self.segments.last() {
            Some((_, segment)) => Root::Node(segment.kind()),
            None => base,
        })
    }
}

impl Selecting for Qualident {
    fn on(self, base: Tree) -> Tree {
        let selected = self
            .segments
            .into_iter()
            .fold(base, |tree, (dot, segment)| segment.after(tree, dot));
        self.end.on(selected)
    }
}

impl Making for Invoked {
    fn kind(&self) -> NodeKind {
        NodeKind::MethodCall
    }
}

impl Dotted for Invoked {
    fn after(self, base: Tree, dot: Lexeme) -> Tree {
        Tree {
            kind: self.kind(),
            children: [base.into(), Piece::Token(dot)]
                .into_iter()
                .chain(
                    self.arguments
                        .map(|arguments| Piece::Tree(arguments.tree())),
                )
                .chain([Piece::Token(self.name), Piece::from(self.call)])
                .collect(),
        }
    }
}

impl Making for Select {
    fn kind(&self) -> NodeKind {
        match self {
            Select::Field(_) => NodeKind::FieldAccess,
            Select::Invoked(invoked) => invoked.kind(),
        }
    }
}

impl Dotted for Select {
    fn after(self, base: Tree, dot: Lexeme) -> Tree {
        let kind = self.kind();
        match self {
            Select::Field(name) => Tree {
                kind,
                children: vec![base.into(), Piece::Token(dot), Piece::Token(name)],
            },
            Select::Invoked(invoked) => invoked.after(base, dot),
        }
    }
}

impl Making for Segment {
    fn kind(&self) -> NodeKind {
        match self {
            Segment::Field(name) => Select::Field(*name).kind(),
            Segment::Typed(..) => NodeKind::FieldAccess,
        }
    }
}

impl Dotted for Segment {
    fn after(self, base: Tree, dot: Lexeme) -> Tree {
        let kind = self.kind();
        match self {
            Segment::Field(name) => Select::Field(name).after(base, dot),
            Segment::Typed(arguments, name) => Tree {
                kind,
                children: vec![
                    base.into(),
                    Piece::Token(dot),
                    Piece::Tree(arguments.tree()),
                    Piece::Token(name),
                ],
            },
        }
    }
}

impl Making for selectors::Dotted {
    fn kind(&self) -> NodeKind {
        match self {
            selectors::Dotted::Super(_, call) => call.kind(),
            selectors::Dotted::Created(created) => created.kind(),
            selectors::Dotted::Select(select) => select.kind(),
        }
    }
}

impl Dotted for selectors::Dotted {
    fn after(self, base: Tree, dot: Lexeme) -> Tree {
        match self {
            selectors::Dotted::Super(keyword, call) => call.on(Tree {
                kind: NodeKind::Super,
                children: vec![base.into(), Piece::Token(dot), Piece::Token(keyword)],
            }),
            selectors::Dotted::Created(created) => (*created).after(base, dot),
            selectors::Dotted::Select(select) => select.after(base, dot),
        }
    }
}

impl Making for Qualified {
    fn kind(&self) -> NodeKind {
        match self {
            Qualified::Class(_) => NodeKind::ClassLiteral,
            Qualified::This(_) => NodeKind::This,
            Qualified::Super(_, suffix) => suffix.kind(),
            Qualified::Created(created) => created.kind(),
            Qualified::Invoked(invoked) => invoked.kind(),
        }
    }
}

impl Dotted for Qualified {
    fn after(self, base: Tree, dot: Lexeme) -> Tree {
        let kind = self.kind();
        let keyword = |base: Tree, kind, keyword| Tree {
            kind,
            children: vec![base.into(), Piece::Token(dot), Piece::Token(keyword)],
        };
        match self {
            Qualified::Class(class) => keyword(base, kind, class),
            Qualified::This(this) => keyword(base, kind, this),
            Qualified::Super(super_, suffix) => suffix.on(keyword(base, NodeKind::Super, super_)),
            Qualified::Created(created) => (*created).after(base, dot),
            Qualified::Invoked(invoked) => invoked.after(base, dot),
        }
    }
}

impl Rooted for Head {
    fn root(&self) -> Root {
        match self {
            Head::Switch(switch) => Root::Node(switch.kind()),
            Head::Literal(_) => Root::Node(NodeKind::Literal),
            Head::Negative(minus, _) => Root::Unary(*minus),
            Head::This(_, call) => call.reroot(Root::Node(NodeKind::This)),
            Head::Super(_, suffix) => Root::Node(suffix.kind()),
            Head::Created(creator) => Root::Node(creator.kind()),
            Head::Invocation { .. } => Root::Node(NodeKind::MethodCall),
        }
    }
}

impl From<Head> for Tree {
    fn from(head: Head) -> Self {
        let kind = NodeKind::from(head.root());
        let leaf = |kind, lexeme| Tree {
            kind,
            children: vec![Piece::Token(lexeme)],
        };
        match head {
            Head::Switch(switch) => Tree::from(*switch),
            Head::Literal(literal) => leaf(kind, *literal),
            Head::Negative(minus, literal) => Tree {
                kind,
                children: vec![
                    Piece::Token(minus),
                    Piece::Tree(Tree {
                        kind: NodeKind::Literal,
                        children: vec![Piece::Token(*literal)],
                    }),
                ],
            },
            Head::This(this, None) => leaf(kind, this),
            Head::This(this, Some(call)) => call.on(Tree::from(Head::This(this, None))),
            Head::Super(super_, suffix) => suffix.on(leaf(NodeKind::Super, super_)),
            Head::Created(creator) => (*creator).tree(),
            Head::Invocation {
                arguments,
                keyword,
                call,
            } => Tree {
                kind,
                children: vec![
                    Piece::Tree(arguments.tree()),
                    Piece::Token(keyword),
                    Piece::from(call),
                ],
            },
        }
    }
}

impl<A: Projected> IntoIterator for Instance<A> {
    type Item = Piece;
    type IntoIter = std::vec::IntoIter<Piece>;
    fn into_iter(self) -> Self::IntoIter {
        let base = Base {
            annotations: self.annotations,
            kind: BaseKind::Class(self.class),
        };
        [Piece::Tree(base.tree()), Piece::from(self.call)]
            .into_iter()
            .chain(self.body.map(|body| Piece::Tree(Tree::from(body))))
            .collect::<Vec<_>>()
            .into_iter()
    }
}

impl Making for Inner {
    fn kind(&self) -> NodeKind {
        NodeKind::NewClass
    }
}

impl Dotted for Inner {
    fn after(self, base: Tree, dot: Lexeme) -> Tree {
        Tree {
            kind: self.kind(),
            children: [base.into(), Piece::Token(dot), Piece::Token(self.new)]
                .into_iter()
                .chain(
                    self.arguments
                        .map(|arguments| Piece::Tree(arguments.tree())),
                )
                .chain(self.instance)
                .collect(),
        }
    }
}

impl Making for Creator {
    fn kind(&self) -> NodeKind {
        match self.created {
            Created::Class(_) => NodeKind::NewClass,
            Created::Initialized { .. } | Created::Sized { .. } => NodeKind::NewArray,
        }
    }
}

impl Projected for Creator {
    fn tree(self) -> Tree {
        let kind = self.kind();
        let head = std::iter::once(Piece::Token(self.new)).chain(
            self.arguments
                .map(|arguments| Piece::Tree(arguments.tree())),
        );
        match self.created {
            Created::Class(instance) => Tree {
                kind,
                children: head.chain(instance).collect(),
            },
            Created::Initialized {
                base,
                first,
                more,
                initializer,
            } => {
                let ty = Type {
                    base,
                    dimensions: std::iter::once(first).chain(more).collect(),
                };
                Tree {
                    kind,
                    children: head
                        .chain([Piece::Tree(ty.tree()), Piece::Tree(initializer.tree())])
                        .collect(),
                }
            }
            Created::Sized {
                base,
                first,
                more,
                empty,
            } => {
                let sized = |sized: Sized| {
                    Piece::Tree(Tree {
                        kind: NodeKind::Dimension,
                        children: sized
                            .annotations
                            .into_iter()
                            .map(Piece::from)
                            .chain([
                                Piece::Token(sized.open),
                                Piece::from(Tree::from(*sized.size)),
                                Piece::Token(sized.close),
                            ])
                            .collect(),
                    })
                };
                Tree {
                    kind,
                    children: head
                        .chain([Piece::Tree(base.tree())])
                        .chain(std::iter::once(first).chain(more).map(sized))
                        .chain(
                            empty.into_iter().map(|dimension| {
                                Piece::Tree(project(Construct::Dimension(dimension)))
                            }),
                        )
                        .collect(),
                }
            }
        }
    }
}

impl Projected for ArrayInitializer {
    fn tree(self) -> Tree {
        let elements: Vec<Piece> = match self.elements {
            Elements::Empty => Vec::new(),
            Elements::Comma(comma) => vec![Piece::Token(comma)],
            Elements::Listed {
                first,
                rest,
                trailing,
            } => std::iter::once(Piece::from(*first))
                .chain(
                    rest.into_iter()
                        .flat_map(|(comma, element)| [Piece::Token(comma), Piece::from(element)]),
                )
                .chain(trailing.map(Piece::Token))
                .collect(),
        };
        Tree {
            kind: NodeKind::ArrayInitializer,
            children: std::iter::once(Piece::Token(self.open))
                .chain(elements)
                .chain([Piece::Token(self.close)])
                .collect(),
        }
    }
}

impl Making for AnnotatedName {
    fn kind(&self) -> NodeKind {
        NodeKind::ClassType
    }
}

impl Making for Parenthesized {
    fn kind(&self) -> NodeKind {
        NodeKind::Parenthesized
    }
}

impl Making for Cast {
    fn kind(&self) -> NodeKind {
        NodeKind::Cast
    }
}

impl Rooted for Operand {
    fn root(&self) -> Root {
        match self {
            Operand::Lambda(lambda, rest) => rest.reroot(Root::Node(lambda.kind())),
            Operand::Cast(cast) => Root::Node(cast.kind()),
            Operand::Named(named) => named.root(),
            Operand::Basic(basic) => basic.root(),
            Operand::Parenthesized(parenthesized, rest) => {
                rest.reroot(Root::Node(parenthesized.kind()))
            }
            Operand::Headed(head, rest) => rest.reroot(head.root()),
            Operand::Annotated(split) => Root::Node(split.reference.kind()),
            Operand::AnnotatedName(head) => head
                .rest
                .reroot(head.qualident.reroot(Root::Node(head.kind()))),
            Operand::Prefix(operator, _) => Root::Unary(*operator),
            Operand::Postfix(..) => Root::Node(NodeKind::Postfix),
        }
    }
}

impl From<Operand> for Tree {
    fn from(operand: Operand) -> Self {
        let kind = NodeKind::from(operand.root());
        match operand {
            Operand::Named(named) => Tree::from(*named),
            Operand::Headed(head, rest) => rest
                .into_iter()
                .fold(Tree::from(*head), |selected, rest| rest.on(selected)),
            Operand::AnnotatedName(head) => {
                let start = head.kind();
                let AnnotatedName {
                    name,
                    class,
                    qualident,
                    rest,
                } = *head;
                let base = Tree {
                    kind: start,
                    children: std::iter::once(Piece::Token(name))
                        .chain(class.into_iter().flat_map(|(dot, (annotations, name))| {
                            std::iter::once(Piece::Token(dot))
                                .chain(annotations.into_iter().map(Piece::from))
                                .chain([Piece::Token(name)])
                        }))
                        .collect(),
                };
                rest.into_iter()
                    .fold(qualident.on(base), |selected, rest| rest.on(selected))
            }
            Operand::Annotated(split) => Tree::from(*split),
            Operand::Basic(basic) => Tree::from(*basic),
            Operand::Cast(cast) => {
                let kind = cast.kind();
                let Cast {
                    open,
                    ty,
                    bounds,
                    close,
                    operand,
                } = *cast;
                Tree {
                    kind,
                    children: [Piece::Token(open), Piece::Tree(ty.0.tree())]
                        .into_iter()
                        .chain(
                            bounds.into_iter().flat_map(|(amp, ty)| {
                                [Piece::Token(amp), Piece::Tree(ty.0.tree())]
                            }),
                        )
                        .chain([Piece::Token(close), Tree::from(operand).into()])
                        .collect(),
                }
            }
            Operand::Parenthesized(parenthesized, rest) => {
                let start = parenthesized.kind();
                let Parenthesized {
                    open,
                    expression,
                    close,
                } = *parenthesized;
                let tree = Tree {
                    kind: start,
                    children: vec![
                        Piece::Token(open),
                        Tree::from(expression).into(),
                        Piece::Token(close),
                    ],
                };
                rest.into_iter()
                    .fold(tree, |selected, rest| rest.on(selected))
            }
            Operand::Lambda(lambda, rest) => rest
                .into_iter()
                .fold(Tree::from(*lambda), |selected, rest| rest.on(selected)),
            Operand::Prefix(operator, operand) => Tree {
                kind,
                children: vec![Piece::Token(operator), Tree::from(*operand).into()],
            },
            Operand::Postfix(operand, operator) => Tree {
                kind,
                children: vec![Tree::from(*operand).into(), Piece::Token(operator)],
            },
        }
    }
}

impl From<AnnotatedReference> for Tree {
    fn from(split: AnnotatedReference) -> Self {
        let AnnotatedReference {
            annotations: (first, more),
            qualifier,
            reference,
        } = split;
        let Tree { kind, children } = reference.on(Tree::from(qualifier));
        let mut children = children.into_iter();
        let annotated = children
            .next()
            .map(|qualifier| annotated(qualifier, std::iter::once(first).chain(more).collect()))
            .into_iter()
            .flatten();
        Tree {
            kind,
            children: annotated.chain(children).collect(),
        }
    }
}

impl From<Qualifier> for Tree {
    fn from(qualifier: Qualifier) -> Self {
        let named = |name, read| {
            Tree::from(Named {
                name,
                read,
                rest: Vec::new(),
            })
        };
        match qualifier {
            Qualifier::Names { name, fields } => named(name, Read::Referenced { fields }),
            Qualifier::Super(keyword) => Tree {
                kind: NodeKind::Super,
                children: vec![Piece::Token(keyword)],
            },
            Qualifier::QualifiedSuper {
                name,
                segments,
                dot,
                keyword,
            } => Tree {
                kind: NodeKind::Super,
                children: vec![
                    named(
                        name,
                        Read::Qualified(Qualident {
                            segments,
                            end: None,
                        }),
                    )
                    .into(),
                    Piece::Token(dot),
                    Piece::Token(keyword),
                ],
            },
            Qualifier::Selected(selected) => Tree::from(match selected {
                Selected::Lambda(lambda, rest) => Operand::Lambda(lambda, rest),
                Selected::Named { name, read, rest } => Operand::Named(Box::new(Named {
                    name,
                    read: match *read {
                        Unreferenced::Typed { fields, typed } => Read::Typed { fields, typed },
                        Unreferenced::ClassLiteral { fields, literal } => {
                            Read::ClassLiteral { fields, literal }
                        }
                        Unreferenced::Qualified(qualident) => Read::Qualified(qualident),
                    },
                    rest,
                })),
                Selected::Referenced {
                    name,
                    fields,
                    reference,
                    rest,
                } => Operand::Named(Box::new(Named {
                    name,
                    read: Read::Referenced { fields },
                    rest: std::iter::once(Rest::Reference(reference))
                        .chain(rest)
                        .collect(),
                })),
                Selected::Basic(basic) => Operand::Basic(basic),
                Selected::Parenthesized(parenthesized, rest) => {
                    Operand::Parenthesized(parenthesized, rest)
                }
                Selected::Headed(head, rest) => Operand::Headed(head, rest),
            }),
        }
    }
}

impl Making for Target {
    fn kind(&self) -> NodeKind {
        NodeKind::InstanceOf
    }
}

impl Tree {
    fn tested(left: Self, keyword: Lexeme, target: Target) -> Self {
        let kind = target.kind();
        let target = match target {
            Target::Type(tested) => {
                let (modifiers, ty) = tested.pieces();
                vec![modifiers, ty]
            }
            Target::Binding(tested, name) => {
                let (modifiers, ty) = tested.pieces();
                vec![Piece::Tree(Tree {
                    kind: NodeKind::TypePattern,
                    children: vec![modifiers, ty, Piece::Token(name)],
                })]
            }
            Target::Record(tested, components) => {
                let (modifiers, ty) = tested.pieces();
                vec![Piece::Tree(Tree {
                    kind: NodeKind::RecordPattern,
                    children: [modifiers, ty]
                        .into_iter()
                        .chain(Vec::from(*components))
                        .collect(),
                })]
            }
        };
        Tree {
            kind,
            children: [left.into(), Piece::Token(keyword)]
                .into_iter()
                .chain(target)
                .collect(),
        }
    }
}

impl Rooted for Operation {
    fn root(&self) -> Root {
        match self {
            Operation::Operand(operand) => operand.root(),
            Operation::Binary(..) => Root::Node(NodeKind::Binary),
            Operation::TypeTest(_, _, target) => Root::Node(target.kind()),
        }
    }
}

impl From<Operation> for Tree {
    fn from(operation: Operation) -> Self {
        let kind = NodeKind::from(operation.root());
        match operation {
            Operation::Operand(operand) => Tree::from(operand),
            Operation::Binary(left, operator, .., right) => Tree {
                kind,
                children: vec![
                    Tree::from(*left).into(),
                    Piece::Token(operator),
                    Tree::from(*right).into(),
                ],
            },
            Operation::TypeTest(operand, keyword, target) => {
                Tree::tested(Tree::from(*operand), keyword, target)
            }
        }
    }
}

impl Making for Branches {
    fn kind(&self) -> NodeKind {
        NodeKind::Conditional
    }
}

impl Rooted for Conditioned {
    fn root(&self) -> Root {
        self.branches.reroot(self.condition.root())
    }
}

impl From<Conditioned> for Tree {
    fn from(conditioned: Conditioned) -> Self {
        Tree::from((Tree::from(conditioned.condition), conditioned.branches))
    }
}

impl From<(Tree, Option<Branches>)> for Tree {
    fn from((condition, branches): (Tree, Option<Branches>)) -> Self {
        match branches {
            Some(branches) => Tree {
                kind: branches.kind(),
                children: vec![
                    condition.into(),
                    Piece::Token(branches.question),
                    Tree::from(*branches.then).into(),
                    Piece::Token(branches.colon),
                    Tree::from(*branches.otherwise).into(),
                ],
            },
            None => condition,
        }
    }
}

impl From<Box<Assigned>> for Piece {
    fn from(assigned: Box<Assigned>) -> Self {
        Piece::Tree(Tree::from(*assigned))
    }
}

impl Making for (Lexeme, Box<Assigned>) {
    fn kind(&self) -> NodeKind {
        NodeKind::Assignment
    }
}

impl Rooted for Assigned {
    fn root(&self) -> Root {
        self.value.reroot(self.target.root())
    }
}

impl From<Assigned> for Tree {
    fn from(assigned: Assigned) -> Self {
        Tree::from((Tree::from(assigned.target), assigned.value))
    }
}

impl From<(Tree, Option<(Lexeme, Box<Assigned>)>)> for Tree {
    fn from((target, value): (Tree, Option<(Lexeme, Box<Assigned>)>)) -> Self {
        match value {
            Some(assigned) => {
                let kind = assigned.kind();
                let (operator, value) = assigned;
                Tree {
                    kind,
                    children: vec![
                        target.into(),
                        Piece::Token(operator),
                        Tree::from(*value).into(),
                    ],
                }
            }
            None => target,
        }
    }
}

impl From<Implicit> for Vec<Piece> {
    fn from(parameter: Implicit) -> Self {
        parameter
            .name
            .map(Piece::Token)
            .into_iter()
            .chain(
                parameter
                    .dimensions
                    .into_iter()
                    .map(|dimension| Piece::Tree(project(Construct::Dimension(dimension)))),
            )
            .collect()
    }
}

impl From<Explicit> for Vec<Piece> {
    fn from(parameter: Explicit) -> Self {
        let (annotations, ellipsis) = parameter
            .varargs
            .map_or((Vec::new(), None), |(annotations, ellipsis)| {
                (Vec::<Piece>::from(annotations), Some(ellipsis))
            });
        let children = [
            Piece::from(parameter.modifiers),
            Piece::Tree(
                parameter
                    .rest
                    .on(project(Construct::TypeOrVoid(parameter.declared))),
            ),
        ]
        .into_iter()
        .chain(annotations)
        .chain(ellipsis.map(Piece::Token))
        .chain(parameter.name.map(Piece::Token))
        .chain(
            parameter
                .dimensions
                .into_iter()
                .map(|dimension| Piece::Tree(project(Construct::Dimension(dimension)))),
        )
        .collect();
        vec![Piece::Tree(Tree {
            kind: NodeKind::FormalParameter,
            children,
        })]
    }
}

impl<P: Into<Vec<Piece>>> From<Enclosed<Listed<P>>> for Vec<Piece> {
    fn from(enclosed: Enclosed<Listed<P>>) -> Self {
        let (first, rest) = enclosed.listed;
        std::iter::once(Piece::Token(enclosed.open))
            .chain(first.into())
            .chain(rest.into_iter().flat_map(|(comma, parameter)| {
                std::iter::once(Piece::Token(comma)).chain(parameter.into())
            }))
            .chain([Piece::Token(enclosed.close)])
            .collect()
    }
}

impl Making for Lambda {
    fn kind(&self) -> NodeKind {
        NodeKind::Lambda
    }
}

impl From<Lambda> for Tree {
    fn from(lambda: Lambda) -> Self {
        let kind = lambda.kind();
        let parameters = match lambda.parameters {
            Parameters::Single(name) => vec![Piece::Token(name)],
            Parameters::Implicit(enclosed) => enclosed.into(),
            Parameters::Explicit(declarations) => match *declarations {
                Declarations {
                    open,
                    listed: None,
                    close,
                } => vec![Piece::Token(open), Piece::Token(close)],
                Declarations {
                    open,
                    listed: Some((_, listed)),
                    close,
                } => Enclosed {
                    open,
                    listed,
                    close,
                }
                .into(),
            },
        };
        let body = match lambda.body {
            Body::Block(block) => Piece::Tree(project(Construct::Block(block))),
            Body::Expression(expression) => Tree::from(*expression).into(),
        };
        Tree {
            kind,
            children: vec![
                Piece::Tree(Tree {
                    kind: NodeKind::LambdaParameters,
                    children: parameters,
                }),
                Piece::Token(lambda.arrow),
                body,
            ],
        }
    }
}

impl Making for Typed {
    fn kind(&self) -> NodeKind {
        match self {
            Typed::Array(Arrayed { suffix: None, .. }) => NodeKind::ArrayType,
            Typed::Array(Arrayed {
                suffix: Some(literal),
                ..
            }) => literal.kind(),
            Typed::Generic(generic) => match generic.dimensions.is_empty() {
                true => NodeKind::ClassType,
                false => NodeKind::ArrayType,
            },
        }
    }
}

impl Typed {
    fn on(self, class: Tree) -> Tree {
        let kind = self.kind();
        let dimension =
            |dimension: Dimension| Piece::Tree(project(Construct::Dimension(dimension)));
        match self {
            Typed::Array(Arrayed {
                first,
                dimensions,
                suffix: None,
            }) => Tree {
                kind,
                children: [Piece::Tree(class), dimension(first)]
                    .into_iter()
                    .chain(dimensions.into_iter().map(dimension))
                    .collect(),
            },
            Typed::Array(Arrayed {
                first,
                dimensions,
                suffix: Some(literal),
            }) => literal.on(Typed::Array(Arrayed {
                first,
                dimensions,
                suffix: None,
            })
            .on(class)),
            Typed::Generic(Generic {
                arguments,
                members,
                dimensions,
            }) => match dimensions.is_empty() {
                true => Tree {
                    kind,
                    children: class
                        .children
                        .into_iter()
                        .chain([Piece::Tree(arguments.tree())])
                        .chain(members.into_iter().flat_map(|(dot, (name, arguments))| {
                            [Piece::Token(dot), Piece::Token(name)]
                                .into_iter()
                                .chain(arguments.map(|arguments| Piece::Tree(arguments.tree())))
                        }))
                        .collect(),
                },
                false => Tree {
                    kind,
                    children: std::iter::once(Piece::Tree(
                        Typed::Generic(Generic {
                            arguments,
                            members,
                            dimensions: Vec::new(),
                        })
                        .on(class),
                    ))
                    .chain(dimensions.into_iter().map(dimension))
                    .collect(),
                },
            },
        }
    }
}

impl Read {
    fn start(&self) -> NodeKind {
        match self {
            Read::Qualified(_) => NodeKind::Name,
            Read::Typed { .. } | Read::ClassLiteral { .. } | Read::Referenced { .. } => {
                NodeKind::ClassType
            }
        }
    }
}

impl Rooted for Named {
    fn root(&self) -> Root {
        let start = Root::Node(self.read.start());
        self.rest.reroot(match &self.read {
            Read::Typed { typed, .. } => Root::Node(typed.kind()),
            Read::ClassLiteral { literal, .. } => Root::Node(literal.kind()),
            Read::Referenced { .. } => start,
            Read::Qualified(qualident) => qualident.reroot(start),
        })
    }
}

impl From<Named> for Tree {
    fn from(named: Named) -> Self {
        let Named { name, read, rest } = named;
        let kind = read.start();
        let start = |fields: Vec<(Lexeme, Lexeme)>| Tree {
            kind,
            children: std::iter::once(Piece::Token(name))
                .chain(
                    fields
                        .into_iter()
                        .flat_map(|(dot, field)| [Piece::Token(dot), Piece::Token(field)]),
                )
                .collect(),
        };
        let base = match read {
            Read::Typed { fields, typed } => typed.on(start(fields)),
            Read::ClassLiteral { fields, literal } => literal.on(start(fields)),
            Read::Referenced { fields } => start(fields),
            Read::Qualified(qualident) => qualident.on(start(Vec::new())),
        };
        rest.into_iter()
            .fold(base, |selected, rest| rest.on(selected))
    }
}

impl Rooted for BasicTerm {
    fn root(&self) -> Root {
        match self {
            BasicTerm::Primitive {
                dimensions,
                suffix,
                rest,
                ..
            } => rest.reroot(suffix.reroot(Root::Node(match dimensions.is_empty() {
                true => NodeKind::PrimitiveType,
                false => NodeKind::ArrayType,
            }))),
            BasicTerm::Void { literal, rest, .. } => rest.reroot(Root::Node(literal.kind())),
        }
    }
}

impl From<BasicTerm> for Tree {
    fn from(term: BasicTerm) -> Self {
        let kind = NodeKind::from(term.root());
        match term {
            BasicTerm::Primitive {
                keyword,
                dimensions,
                suffix: None,
                rest,
            } if rest.is_empty() => match dimensions.is_empty() {
                true => Tree {
                    kind,
                    children: vec![Piece::Token(keyword)],
                },
                false => Tree {
                    kind,
                    children: std::iter::once(Piece::Tree(Tree::from(BasicTerm::Primitive {
                        keyword,
                        dimensions: Vec::new(),
                        suffix: None,
                        rest: Vec::new(),
                    })))
                    .chain(
                        dimensions
                            .into_iter()
                            .map(|dimension| Piece::Tree(project(Construct::Dimension(dimension)))),
                    )
                    .collect(),
                },
            },
            BasicTerm::Primitive {
                keyword,
                dimensions,
                suffix,
                rest,
            } => rest.into_iter().fold(
                suffix.on(Tree::from(BasicTerm::Primitive {
                    keyword,
                    dimensions,
                    suffix: None,
                    rest: Vec::new(),
                })),
                |selected, rest| rest.on(selected),
            ),
            BasicTerm::Void {
                keyword,
                literal,
                rest,
            } => rest.into_iter().fold(
                literal.on(Tree {
                    kind: NodeKind::VoidType,
                    children: vec![Piece::Token(keyword)],
                }),
                |selected, rest| rest.on(selected),
            ),
        }
    }
}

impl Tested {
    fn pieces(self) -> (Piece, Piece) {
        let Tested { modifiers, ty } = self;
        let ty = match ty {
            TestedType::Void(void) => Piece::Tree(project(Construct::from(void))),
            TestedType::Type {
                ty,
                arguments,
                rest,
                referenced,
            } => {
                let projected = project(Construct::from(ty));
                let base = match arguments {
                    Some(arguments) => Tree {
                        kind: NodeKind::ClassType,
                        children: vec![Piece::Tree(projected), Piece::Tree(arguments.tree())],
                    },
                    None => projected,
                };
                let bracketed = rest.on(base);
                match referenced {
                    Some(Referenced {
                        rest,
                        postfixes,
                        continued,
                    }) => {
                        let referenced =
                            postfixes
                                .into_iter()
                                .fold(rest.on(bracketed), |selected, operator| Tree {
                                    kind: NodeKind::Postfix,
                                    children: vec![selected.into(), Piece::Token(operator)],
                                });
                        Piece::from(match continued.map(|continued| *continued) {
                            None => referenced,
                            Some(Operated::Conditioned(conditioning, value)) => Tree::from((
                                match conditioning {
                                    Conditioning::Stepped(innermost, enclosings, forks) => {
                                        Tree::from((
                                            std::iter::once(innermost).chain(enclosings).fold(
                                                referenced,
                                                |tree, enclosing| match enclosing {
                                                    Enclosing::Binary(operator, right) => Tree {
                                                        kind: NodeKind::Binary,
                                                        children: vec![
                                                            tree.into(),
                                                            Piece::Token(operator),
                                                            Tree::from(*right).into(),
                                                        ],
                                                    },
                                                    Enclosing::TypeTest(keyword, target) => {
                                                        Tree::tested(tree, keyword, target)
                                                    }
                                                },
                                            ),
                                            forks,
                                        ))
                                    }
                                    Conditioning::Branched(forks) => {
                                        Tree::from((referenced, Some(forks)))
                                    }
                                },
                                value,
                            )),
                            Some(Operated::Assigned(value)) => {
                                Tree::from((referenced, Some(value)))
                            }
                        })
                    }
                    None => Piece::Tree(bracketed),
                }
            }
        };
        (Piece::from(modifiers), ty)
    }
}

fn annotated(piece: Piece, annotations: Vec<Annotation>) -> Vec<Piece> {
    match piece {
        Piece::Tree(Tree {
            kind: kind @ (NodeKind::ClassType | NodeKind::PrimitiveType),
            children,
        }) => vec![Piece::Tree(Tree {
            kind,
            children: annotations
                .into_iter()
                .map(Piece::from)
                .chain(children)
                .collect(),
        })],
        Piece::Tree(Tree {
            kind: NodeKind::ArrayType,
            children,
        }) => {
            let mut children = children.into_iter();
            let first = children
                .next()
                .map(|first| annotated(first, annotations))
                .into_iter()
                .flatten();
            vec![Piece::Tree(Tree {
                kind: NodeKind::ArrayType,
                children: first.chain(children).collect(),
            })]
        }
        piece => annotations
            .into_iter()
            .map(Piece::from)
            .chain([piece])
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use crate::lexer::token::{Punct, TokenKind};
    use crate::parser::names::Named;
    use crate::parser::operators::{Expression, Operand, STATEMENT, Unary};
    use crate::parser::projection::{Root, Rooted, Tree};
    use crate::parser::syntax::{Element, NodeKind};
    use crate::parser::{Parser, Scanned};

    type Child<'c> = (Option<NodeKind>, &'c str);

    #[test]
    fn when_tree_with_brackets_behind_an_implicit_lambda_parameter_then_returns_a_dimension_for_each_behind_the_name()
     {
        let cases: [(&str, &[Child]); 3] = [
            (
                "(a, b) -> 1",
                &[
                    (None, "("),
                    (None, "a"),
                    (None, ","),
                    (None, "b"),
                    (None, ")"),
                ],
            ),
            (
                "(a[], b) -> 1",
                &[
                    (None, "("),
                    (None, "a"),
                    (Some(NodeKind::Dimension), "[]"),
                    (None, ","),
                    (None, "b"),
                    (None, ")"),
                ],
            ),
            (
                "(a, b@X[]@Y(1)[], c) -> 1",
                &[
                    (None, "("),
                    (None, "a"),
                    (None, ","),
                    (None, "b"),
                    (Some(NodeKind::Dimension), "@X[]"),
                    (Some(NodeKind::Dimension), "@Y(1)[]"),
                    (None, ","),
                    (None, "c"),
                    (None, ")"),
                ],
            ),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect(source);
            let mut parser = Parser::from(&scanned);
            let lambda = parser.read(Expression).map(Tree::from).expect(source);

            let woven = parser.weave(lambda);

            let Some(Element::Node(parameters)) = woven.children.first() else {
                panic!("{source}");
            };
            let read: Vec<(Option<NodeKind>, String)> = parameters
                .children
                .iter()
                .map(|child| {
                    let kind = match child {
                        Element::Node(node) => Some(node.kind),
                        Element::Token(_) => None,
                    };
                    let text = child
                        .tokens()
                        .iter()
                        .map(|token| &source[token.start..token.end])
                        .collect();
                    (kind, text)
                })
                .filter(|(_, text)| text != " ")
                .collect();
            assert_eq!(
                read,
                expected
                    .iter()
                    .map(|&(kind, text)| (kind, text.to_owned()))
                    .collect::<Vec<_>>(),
                "{source}"
            );
        }
    }

    #[test]
    fn when_root_with_each_shape_of_expression_then_returns_the_kind_of_the_node_javac_makes_of_it()
    {
        let cases: [(&str, NodeKind); 57] = [
            ("a = b;", NodeKind::Assignment),
            ("a ? b : c;", NodeKind::Conditional),
            ("a + b;", NodeKind::Binary),
            ("a instanceof B;", NodeKind::InstanceOf),
            ("x -> y;", NodeKind::Lambda),
            ("(int) a;", NodeKind::Cast),
            ("a;", NodeKind::Name),
            ("a.b;", NodeKind::FieldAccess),
            ("a.<T>b.class;", NodeKind::ClassLiteral),
            ("a();", NodeKind::MethodCall),
            ("a.b();", NodeKind::MethodCall),
            ("a[0];", NodeKind::ArrayAccess),
            ("a.class;", NodeKind::ClassLiteral),
            ("a.this;", NodeKind::This),
            ("a.super.b();", NodeKind::MethodCall),
            ("a.super.b;", NodeKind::FieldAccess),
            ("a.super::b;", NodeKind::MethodReference),
            ("a.super();", NodeKind::MethodCall),
            ("a.new B();", NodeKind::NewClass),
            ("a.<T>b();", NodeKind::MethodCall),
            ("a::b;", NodeKind::MethodReference),
            ("A[]::new;", NodeKind::MethodReference),
            ("A[].class;", NodeKind::ClassLiteral),
            ("A<B>::new;", NodeKind::MethodReference),
            ("a()[0];", NodeKind::ArrayAccess),
            ("a().b;", NodeKind::FieldAccess),
            ("a().b();", NodeKind::MethodCall),
            ("a()::b;", NodeKind::MethodReference),
            ("a().new B();", NodeKind::NewClass),
            ("a().super();", NodeKind::MethodCall),
            ("int.class;", NodeKind::ClassLiteral),
            ("int[].class;", NodeKind::ClassLiteral),
            ("int[]::new;", NodeKind::MethodReference),
            ("void.class;", NodeKind::ClassLiteral),
            ("void.class.a;", NodeKind::FieldAccess),
            ("(a);", NodeKind::Parenthesized),
            ("(a).b;", NodeKind::FieldAccess),
            ("1;", NodeKind::Literal),
            ("this;", NodeKind::This),
            ("this(a);", NodeKind::MethodCall),
            ("super.a;", NodeKind::FieldAccess),
            ("super.a();", NodeKind::MethodCall),
            ("super::a;", NodeKind::MethodReference),
            ("super(a);", NodeKind::MethodCall),
            ("new A();", NodeKind::NewClass),
            ("new A().b;", NodeKind::FieldAccess),
            ("new int[1];", NodeKind::NewArray),
            ("new int[] {1};", NodeKind::NewArray),
            ("<T>this(a);", NodeKind::MethodCall),
            ("switch (a) { default -> 1; };", NodeKind::SwitchExpr),
            ("@A B::m;", NodeKind::MethodReference),
            ("a.@A B;", NodeKind::ClassType),
            ("a.@A B.c;", NodeKind::FieldAccess),
            ("a.@A B.c();", NodeKind::MethodCall),
            ("a.@A B.c()[0];", NodeKind::ArrayAccess),
            ("a++;", NodeKind::Postfix),
            ("a.b::c;", NodeKind::MethodReference),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect(source);
            let mut parser = Parser::from(&scanned);

            let root = parser.read(STATEMENT).map(|read| read.root());

            assert_eq!(root, Ok(Root::Node(expected)), "{source}");
        }
    }

    #[test]
    fn when_root_with_a_referenced_name_without_its_selectors_then_returns_class_type() {
        let source = "a.b::c;";
        let (scanned, _) = Scanned::new(source).expect(source);
        let mut parser = Parser::from(&scanned);

        let root = parser.read(Unary).map(|operand| match operand {
            Operand::Named(named) => Some(
                Named {
                    rest: Vec::new(),
                    ..*named
                }
                .root(),
            ),
            _ => None,
        });

        assert_eq!(root, Ok(Some(Root::Node(NodeKind::ClassType))));
    }

    #[test]
    fn when_root_with_a_prefix_operator_then_returns_the_unary_node_with_its_operator() {
        let cases = [
            ("++a;", Punct::PlusPlus),
            ("--a;", Punct::MinusMinus),
            ("-a;", Punct::Minus),
            ("+a;", Punct::Plus),
            ("!a;", Punct::Bang),
            ("~a;", Punct::Tilde),
            ("-2147483648;", Punct::Minus),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect(source);
            let mut parser = Parser::from(&scanned);

            let operator = parser.read(STATEMENT).map(|read| match read.root() {
                Root::Unary(operator) => Some((operator.token.kind, operator.at)),
                Root::Node(_) => None,
            });

            assert_eq!(
                operator,
                Ok(Some((TokenKind::Punct(expected), 0))),
                "{source}"
            );
        }
    }
}
