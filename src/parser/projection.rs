use super::grammar::{Lexeme, Woven};
use super::syntax::{Element, NodeKind};
use super::types::{Base, BaseKind, ClassType, Dimension, Type, TypeOrVoid};
use super::units::{Directive, Import, ImportTail, ModuleBody, PackageBody, QualifiedName};

pub(super) struct Tree {
    pub(super) kind: NodeKind,
    pub(super) children: Vec<Piece>,
}

pub(super) enum Piece {
    Token(Lexeme),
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
    Base(Base),
    ClassType(ClassType),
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
        Construct::Type(ty) => {
            let base = project(Construct::Base(ty.base));
            match ty.dimensions.is_empty() {
                true => base,
                false => {
                    Tree {
                        kind: NodeKind::ArrayType,
                        children: std::iter::once(Piece::Tree(base))
                            .chain(ty.dimensions.into_iter().map(|dimension| {
                                Piece::Tree(project(Construct::Dimension(dimension)))
                            }))
                            .collect(),
                    }
                }
            }
        }
        Construct::Base(Base {
            annotations,
            kind: BaseKind::Primitive(keyword),
        }) => Tree {
            kind: NodeKind::PrimitiveType,
            children: annotations
                .into_iter()
                .map(Piece::Woven)
                .chain([token(keyword)])
                .collect(),
        },
        Construct::Base(Base {
            annotations,
            kind: BaseKind::Class(class),
        }) => {
            let class = project(Construct::ClassType(class));
            Tree {
                kind: class.kind,
                children: annotations
                    .into_iter()
                    .map(Piece::Woven)
                    .chain(class.children)
                    .collect(),
            }
        }
        Construct::ClassType(class) => Tree {
            kind: NodeKind::ClassType,
            children: std::iter::once(token(class.name.lexeme))
                .chain(class.arguments.map(Piece::Woven))
                .chain(class.members.into_iter().flat_map(|member| {
                    std::iter::once(token(member.dot))
                        .chain(member.annotations.into_iter().map(Piece::Woven))
                        .chain([token(member.name)])
                        .chain(member.arguments.map(Piece::Woven))
                }))
                .collect(),
        },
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
        Construct::TypeOrVoid(TypeOrVoid::Type(ty)) => project(Construct::Type(ty)),
    }
}
