use super::grammar::{Closing, Lexeme, Woven};
use super::syntax::{Element, NodeKind};
use super::types::{
    Argument, Base, BaseKind, ClassType, CreatorArguments, Dimension, Type, TypeArguments,
    TypeOrVoid,
};
use super::units::{Directive, Import, ImportTail, ModuleBody, PackageBody, QualifiedName};

pub(super) struct Tree {
    pub(super) kind: NodeKind,
    pub(super) children: Vec<Piece>,
}

pub(super) enum Piece {
    Token(Lexeme),
    Split(Lexeme),
    Tree(Tree),
    Woven(Woven),
    Element(Element),
}

pub(super) enum Construct {
    Package {
        modifiers: Vec<Element>,
        keyword: Lexeme,
        body: PackageBody,
    },
    Import {
        keyword: Lexeme,
        body: Import,
    },
    Module {
        modifiers: Vec<Element>,
        open: Option<Lexeme>,
        keyword: Lexeme,
        body: ModuleBody,
    },
    Dimension(Dimension),
    Type(Type),
    ClassType(ClassType<TypeArguments>),
    CreatedType(Type<CreatorArguments>),
    TypeArguments(TypeArguments),
    TypeOrVoid(TypeOrVoid),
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
            children: modifiers
                .into_iter()
                .map(Piece::Element)
                .chain([token(keyword), qualified(body.name), token(body.semicolon)])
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
                children: modifiers
                    .into_iter()
                    .map(Piece::Element)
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
                .map(Piece::Woven)
                .chain([token(dimension.open), token(dimension.close)])
                .collect(),
        },
        Construct::Type(ty) => ty.tree(),
        Construct::CreatedType(ty) => ty.tree(),
        Construct::ClassType(class) => class.tree(),
        Construct::TypeArguments(arguments) => arguments.tree(),
        Construct::TypeOrVoid(TypeOrVoid::Void {
            annotations,
            keyword,
        }) => Tree {
            kind: NodeKind::VoidType,
            children: annotations
                .into_iter()
                .map(Piece::Woven)
                .chain([token(keyword)])
                .collect(),
        },
        Construct::TypeOrVoid(TypeOrVoid::Type(ty)) => ty.tree(),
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
        let annotations = self.annotations.into_iter().map(Piece::Woven);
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
                std::iter::once(Piece::Token(member.dot))
                    .chain(member.annotations.into_iter().map(Piece::Woven))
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

impl Projected for TypeArguments {
    fn tree(self) -> Tree {
        let close = match self.close {
            Closing::Whole(close) => Piece::Token(close),
            Closing::Split(close) => Piece::Split(close),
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

impl Projected for CreatorArguments {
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
            Argument::Type(ty) => project(Construct::TypeOrVoid(ty)),
            Argument::Wildcard {
                annotations,
                question,
                bound,
            } => Tree {
                kind: NodeKind::Wildcard,
                children: annotations
                    .into_iter()
                    .map(Piece::Woven)
                    .chain([Piece::Token(question)])
                    .chain(bound.into_iter().flat_map(|(keyword, ty)| {
                        [
                            Piece::Token(keyword),
                            Piece::Tree(project(Construct::TypeOrVoid(ty))),
                        ]
                    }))
                    .collect(),
            },
        }
    }
}
