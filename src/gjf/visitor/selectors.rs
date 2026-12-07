use super::super::builder::{Op, Unformatted};
use super::declarations::NODE;
use super::expressions::{self, Argued, Head, Indexed, Link, TypeArgued};
use super::primaries::{Primary, TypeHead};
use super::{BREAK, CLOSE, FILL_SPACE, OPEN_PLUS_FOUR, Visitor, ZERO};
use crate::lexer::token::Token;
use crate::parser::grammar::{Closing, Lexeme};
use crate::parser::selectors::{
    Call, ClassLiteral, Dotted, End, Index, Invoked, Qualified, Reference, Rest, Segment, Select,
    SuperSuffix,
};
use crate::parser::syntax::{Element, Node};
use crate::parser::types::{ArgumentType, TypeArguments};

pub(super) type Qualifier<'a, 'q> =
    &'q dyn Fn(&mut Visitor<'a>, &'a Node) -> Result<(), Unformatted>;

type Pair<'a> = (&'a Token, &'a Token);

type Called<'a> = (Option<&'a TypeArguments<ArgumentType>>, &'a Call);

#[derive(Clone, Copy)]
pub(super) enum Named<'a> {
    Qualident(&'a [(Lexeme, Segment)], Option<&'a End>),
    Super {
        segments: &'a [(Lexeme, Segment)],
        dot: &'a Token,
        keyword: &'a Token,
    },
    Called(Called<'a>),
    Selected(&'a Token, &'a Select),
}

pub(super) enum Base<'a> {
    Name(&'a Token, Named<'a>),
    Primary(Primary<'a>),
    Literal(&'a Token, &'a [(Lexeme, Lexeme)], &'a ClassLiteral),
    Fields(&'a Token, &'a [(Lexeme, Lexeme)]),
    Classed(TypeHead<'a>, &'a ClassLiteral),
    Selected,
}

#[derive(Clone, Copy)]
enum Ending<'a> {
    Named,
    Index(&'a Index),
    Call(Called<'a>),
    Selected(&'a Token, &'a Token),
    Invoked(&'a Token, &'a Token, Called<'a>),
    Super(&'a Token, &'a Token, &'a Call),
}

#[derive(Clone, Copy)]
enum Suffix<'a> {
    Field,
    Invoked(Called<'a>),
    Super(&'a Call),
}

struct Field<'a> {
    dot: &'a Token,
    name: &'a Token,
    suffix: Suffix<'a>,
    indices: Vec<&'a Index>,
}

impl<'a> Visitor<'a> {
    pub(super) fn typed_selectors(
        &mut self,
        rest: &'a [Rest],
        node: &'a Node,
        base: &Base<'a>,
    ) -> Result<(), Unformatted> {
        let typed_indices = |indices: &[&'a Index], node: &'a Node| {
            indices.iter().rev().try_fold(
                (node, Vec::new()),
                |(access, visited): (&'a Node, Vec<expressions::Index<'a>>), index| match access
                    .children
                    .as_slice()
                {
                    [
                        Element::Node(base),
                        Element::Token(_),
                        Element::Node(inner),
                        Element::Token(_),
                    ] => Ok((
                        base,
                        std::iter::once(expressions::Index {
                            open: &index.open.token,
                            index: Indexed::Typed(&index.index, inner),
                            close: &index.close.token,
                        })
                        .chain(visited)
                        .collect(),
                    )),
                    _ => Err(Unformatted::Deferred),
                },
            )
        };
        let selected = || -> Option<(Vec<&'a Index>, Vec<Field<'a>>)> {
            rest.iter()
                .rev()
                .try_fold((Vec::new(), Vec::new()), |(pending, later), selector| {
                    let (dot, name, suffix) = match selector {
                        Rest::Index(index) => {
                            return Some((std::iter::once(index).chain(pending).collect(), later));
                        }
                        Rest::Dotted(dot, Dotted::Select(Select::Field(name))) => {
                            (dot, name, Suffix::Field)
                        }
                        Rest::Dotted(
                            dot,
                            Dotted::Select(Select::Invoked(Invoked {
                                arguments,
                                name,
                                call,
                            })),
                        ) => (dot, name, Suffix::Invoked((arguments.as_ref(), call))),
                        Rest::Dotted(dot, Dotted::Super(keyword, call)) => {
                            (dot, keyword, Suffix::Super(call))
                        }
                        Rest::Dotted(_, Dotted::Created(_)) | Rest::Reference(_) => return None,
                    };
                    Some((
                        Vec::new(),
                        std::iter::once(Field {
                            dot: &dot.token,
                            name: &name.token,
                            suffix,
                            indices: pending,
                        })
                        .chain(later)
                        .collect(),
                    ))
                })
        };
        let typed_links = |visitor: &Visitor<'a>, selects: &[Field<'a>], node: &'a Node| {
            selects
                .iter()
                .rev()
                .try_fold((node, Vec::new()), |(outer, later), select| {
                    let (_, end) = visitor.span(outer)?;
                    let (access, indices) = typed_indices(&select.indices, outer)?;
                    let (inner, call) = match (select.suffix, access.children.as_slice()) {
                        (
                            Suffix::Field,
                            [Element::Node(inner), Element::Token(_), Element::Token(_)],
                        ) => (inner, None),
                        (
                            Suffix::Invoked((None, call)),
                            [
                                Element::Node(inner),
                                Element::Token(_),
                                Element::Token(_),
                                Element::Node(arguments),
                            ],
                        ) => (
                            inner,
                            Some(expressions::Call {
                                type_arguments: None,
                                arguments: Argued::Typed(call, arguments),
                            }),
                        ),
                        (
                            Suffix::Invoked((Some(explicit), call)),
                            [
                                Element::Node(inner),
                                Element::Token(_),
                                Element::Node(type_arguments),
                                Element::Token(_),
                                Element::Node(arguments),
                            ],
                        ) => (
                            inner,
                            Some(expressions::Call {
                                type_arguments: Some(TypeArgued::Typed(explicit, type_arguments)),
                                arguments: Argued::Typed(call, arguments),
                            }),
                        ),
                        (
                            Suffix::Super(call),
                            [Element::Node(callee), Element::Node(arguments)],
                        ) => match callee.children.as_slice() {
                            [Element::Node(inner), Element::Token(_), Element::Token(_)] => (
                                inner,
                                Some(expressions::Call {
                                    type_arguments: None,
                                    arguments: Argued::Typed(call, arguments),
                                }),
                            ),
                            _ => return Err(Unformatted::Deferred),
                        },
                        _ => return Err(Unformatted::Deferred),
                    };
                    Ok((
                        inner,
                        std::iter::once(Link {
                            dot: Some(select.dot),
                            name: select.name,
                            call,
                            indices,
                            end,
                        })
                        .chain(later)
                        .collect::<Vec<Link<'a>>>(),
                    ))
                })
        };
        match (rest, base) {
            ([before @ .., Rest::Reference(reference)], _) => {
                self.typed_reference(reference, node, &|visitor, qualifier| {
                    visitor.typed_selectors(before, qualifier, base)
                })
            }
            ([] | [.., Rest::Index(_) | Rest::Dotted(..)], Base::Name(name, named)) => {
                let (segments, through, ending): (
                    &'a [(Lexeme, Segment)],
                    Vec<Pair<'a>>,
                    Ending<'a>,
                ) = match *named {
                    Named::Called(called) => (&[], Vec::new(), Ending::Call(called)),
                    Named::Selected(dot, Select::Field(name)) => {
                        (&[], Vec::new(), Ending::Selected(dot, &name.token))
                    }
                    Named::Selected(
                        dot,
                        Select::Invoked(Invoked {
                            arguments,
                            name,
                            call,
                        }),
                    ) => (
                        &[],
                        Vec::new(),
                        Ending::Invoked(dot, &name.token, (arguments.as_ref(), call)),
                    ),
                    Named::Qualident(segments, None) => (segments, Vec::new(), Ending::Named),
                    Named::Super {
                        segments,
                        dot,
                        keyword,
                    } => (segments, Vec::new(), Ending::Selected(dot, keyword)),
                    Named::Qualident(segments, Some(End::Index(index))) => {
                        (segments, Vec::new(), Ending::Index(index))
                    }
                    Named::Qualident(segments, Some(End::Call(call))) => {
                        (segments, Vec::new(), Ending::Call((None, call)))
                    }
                    Named::Qualident(segments, Some(End::Dotted(dot, qualified))) => {
                        match qualified.as_ref() {
                            Qualified::Invoked(Invoked {
                                arguments,
                                name,
                                call,
                            }) => (
                                segments,
                                Vec::new(),
                                Ending::Invoked(
                                    &dot.token,
                                    &name.token,
                                    (arguments.as_ref(), call),
                                ),
                            ),
                            Qualified::This(this) => (
                                segments,
                                Vec::new(),
                                Ending::Selected(&dot.token, &this.token),
                            ),
                            Qualified::Super(
                                keyword,
                                SuperSuffix::Select(selected, Select::Field(name)),
                            ) => (
                                segments,
                                vec![(&dot.token, &keyword.token)],
                                Ending::Selected(&selected.token, &name.token),
                            ),
                            Qualified::Super(
                                keyword,
                                SuperSuffix::Select(
                                    selected,
                                    Select::Invoked(Invoked {
                                        arguments,
                                        name,
                                        call,
                                    }),
                                ),
                            ) => (
                                segments,
                                vec![(&dot.token, &keyword.token)],
                                Ending::Invoked(
                                    &selected.token,
                                    &name.token,
                                    (arguments.as_ref(), call),
                                ),
                            ),
                            Qualified::Super(keyword, SuperSuffix::Call(call)) => (
                                segments,
                                Vec::new(),
                                Ending::Super(&dot.token, &keyword.token, call),
                            ),
                            Qualified::Super(keyword, SuperSuffix::Reference(reference)) => {
                                return match rest {
                                    [] => self.typed_reference(
                                        reference,
                                        node,
                                        &|visitor, qualifier| {
                                            visitor.typed_selectors(
                                                &[],
                                                qualifier,
                                                &Base::Name(
                                                    name,
                                                    Named::Super {
                                                        segments,
                                                        dot: &dot.token,
                                                        keyword: &keyword.token,
                                                    },
                                                ),
                                            )
                                        },
                                    ),
                                    [_, ..] => self.scan(node),
                                };
                            }
                            Qualified::Class(_) | Qualified::Created(_) => return self.scan(node),
                        }
                    }
                };
                let named: Option<Vec<Pair<'a>>> = segments
                    .iter()
                    .map(|(dot, segment)| match segment {
                        Segment::Field(name) => Some((&dot.token, &name.token)),
                        Segment::Typed(..) => None,
                    })
                    .chain(through.into_iter().map(Some))
                    .chain(
                        match ending {
                            Ending::Invoked(dot, name, _)
                            | Ending::Selected(dot, name)
                            | Ending::Super(dot, name, _) => vec![(dot, name)],
                            Ending::Named | Ending::Index(_) | Ending::Call(_) => Vec::new(),
                        }
                        .into_iter()
                        .map(Some),
                    )
                    .collect();
                let suffix = match ending {
                    Ending::Call(call) | Ending::Invoked(_, _, call) => Suffix::Invoked(call),
                    Ending::Super(_, _, call) => Suffix::Super(call),
                    Ending::Named | Ending::Index(_) | Ending::Selected(..) => Suffix::Field,
                };
                match (named, selected()) {
                    (None, _) | (_, None) => self.scan(node),
                    (Some(named), Some((pending, later))) => {
                        let trailing: Vec<&'a Index> = match ending {
                            Ending::Index(index) => Some(index),
                            Ending::Named
                            | Ending::Call(_)
                            | Ending::Selected(..)
                            | Ending::Invoked(..)
                            | Ending::Super(..) => None,
                        }
                        .into_iter()
                        .chain(pending)
                        .collect();
                        let ((head_call, head), selects): (
                            (Suffix<'a>, Vec<&'a Index>),
                            Vec<Field<'a>>,
                        ) = match named.split_last() {
                            None => ((suffix, trailing), later),
                            Some((&(dot, last), before)) => (
                                (Suffix::Field, Vec::new()),
                                before
                                    .iter()
                                    .map(|&(dot, name)| Field {
                                        dot,
                                        name,
                                        suffix: Suffix::Field,
                                        indices: Vec::new(),
                                    })
                                    .chain(std::iter::once(Field {
                                        dot,
                                        name: last,
                                        suffix,
                                        indices: trailing,
                                    }))
                                    .chain(later)
                                    .collect(),
                            ),
                        };
                        match (head_call, head.as_slice(), selects.as_slice()) {
                            (Suffix::Field, [], []) => {
                                self.sync(node)?;
                                self.token(name, ZERO, None)
                            }
                            (Suffix::Invoked(_) | Suffix::Super(_), _, _)
                            | (_, [_, ..], _)
                            | (_, _, [_, ..]) => {
                                let (receiver, links) = typed_links(self, &selects, node)?;
                                let (_, end) = self.span(receiver)?;
                                let (base, indices) = typed_indices(&head, receiver)?;
                                let call = match (head_call, base.children.as_slice()) {
                                    (Suffix::Field, [Element::Token(_)]) => None,
                                    (
                                        Suffix::Invoked((None, call)),
                                        [Element::Node(_), Element::Node(arguments)],
                                    ) => Some(expressions::Call {
                                        type_arguments: None,
                                        arguments: Argued::Typed(call, arguments),
                                    }),
                                    (
                                        Suffix::Invoked((Some(explicit), call)),
                                        [
                                            Element::Node(type_arguments),
                                            Element::Token(_),
                                            Element::Node(arguments),
                                        ],
                                    ) => Some(expressions::Call {
                                        type_arguments: Some(TypeArgued::Typed(
                                            explicit,
                                            type_arguments,
                                        )),
                                        arguments: Argued::Typed(call, arguments),
                                    }),
                                    _ => return Err(Unformatted::Deferred),
                                };
                                self.sync(node)?;
                                self.dotted(
                                    None,
                                    std::iter::once(Link {
                                        dot: None,
                                        name,
                                        call,
                                        indices,
                                        end,
                                    })
                                    .chain(links)
                                    .collect(),
                                    name.start,
                                )
                            }
                        }
                    }
                }
            }
            ([] | [.., Rest::Index(_) | Rest::Dotted(..)], Base::Primary(primary)) => {
                match selected() {
                    None => self.scan(node),
                    Some((pending, later)) => match (pending.as_slice(), later.as_slice()) {
                        ([], []) => self.typed_head(primary, node),
                        (indices @ [_, ..], []) => {
                            let (base, visited) = typed_indices(indices, node)?;
                            self.sync(node)?;
                            self.builder.add(OPEN_PLUS_FOUR)?;
                            self.typed_head(primary, base)?;
                            self.builder.add(BREAK)?;
                            self.indices(&visited)?;
                            self.builder.add(CLOSE)
                        }
                        (head, [_, ..]) => {
                            let (start, _) = self.span(node)?;
                            let (receiver, links) = typed_links(self, &later, node)?;
                            let (base, indices) = typed_indices(head, receiver)?;
                            self.sync(node)?;
                            self.dotted(Some(Head::Primary(*primary, base, indices)), links, start)
                        }
                    },
                }
            }
            (
                [] | [.., Rest::Index(_) | Rest::Dotted(..)],
                Base::Literal(name, fields, literal),
            ) => match selected() {
                None => self.scan(node),
                Some((pending, later)) => {
                    let (receiver, links) = typed_links(self, &later, node)?;
                    let (_, end) = self.span(receiver)?;
                    let (_, indices) = typed_indices(&pending, receiver)?;
                    let named: Vec<Link<'a>> = std::iter::once(Link {
                        dot: None,
                        name,
                        call: None,
                        indices: Vec::new(),
                        end: name.end,
                    })
                    .chain(fields.iter().map(|(dot, field)| Link {
                        dot: Some(&dot.token),
                        name: &field.token,
                        call: None,
                        indices: Vec::new(),
                        end: field.token.end,
                    }))
                    .chain(std::iter::once(Link {
                        dot: Some(&literal.dot.token),
                        name: &literal.keyword.token,
                        call: None,
                        indices,
                        end,
                    }))
                    .chain(links)
                    .collect();
                    self.sync(node)?;
                    self.dotted(None, named, name.start)
                }
            },
            ([] | [.., Rest::Index(_) | Rest::Dotted(..)], Base::Classed(head, literal)) => {
                match selected() {
                    None => self.scan(node),
                    Some((pending, later)) => {
                        let (start, _) = self.span(node)?;
                        let (receiver, links) = typed_links(self, &later, node)?;
                        let (_, end) = self.span(receiver)?;
                        let (classed, indices) = typed_indices(&pending, receiver)?;
                        self.sync(node)?;
                        for (ty, (indices, links)) in classed
                            .children
                            .iter()
                            .filter_map(NODE)
                            .zip(std::iter::once((indices, links)))
                        {
                            self.dotted(
                                Some(Head::Primary(Primary::Type(*head), ty, Vec::new())),
                                std::iter::once(Link {
                                    dot: Some(&literal.dot.token),
                                    name: &literal.keyword.token,
                                    call: None,
                                    indices,
                                    end,
                                })
                                .chain(links)
                                .collect(),
                                start,
                            )?;
                        }
                        Ok(())
                    }
                }
            }
            ([], Base::Fields(name, fields)) => {
                self.sync(node)?;
                self.typed_names(name, fields)
            }
            ([.., Rest::Index(_) | Rest::Dotted(..)], Base::Fields(..))
            | ([] | [.., Rest::Index(_) | Rest::Dotted(..)], Base::Selected) => self.scan(node),
        }
    }

    pub(super) fn typed_names(
        &mut self,
        name: &'a Token,
        fields: &'a [(Lexeme, Lexeme)],
    ) -> Result<(), Unformatted> {
        match fields {
            [] => self.token(name, ZERO, None),
            [_, ..] => self.dotted(
                None,
                std::iter::once(Link {
                    dot: None,
                    name,
                    call: None,
                    indices: Vec::new(),
                    end: name.end,
                })
                .chain(fields.iter().map(|(dot, field)| Link {
                    dot: Some(&dot.token),
                    name: &field.token,
                    call: None,
                    indices: Vec::new(),
                    end: field.token.end,
                }))
                .collect(),
                name.start,
            ),
        }
    }

    pub(super) fn typed_reference(
        &mut self,
        reference: &'a Reference,
        node: &'a Node,
        qualifier: Qualifier<'a, '_>,
    ) -> Result<(), Unformatted> {
        let parts: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
        self.sync(node)?;
        self.builder.add(OPEN_PLUS_FOUR)?;
        for base in parts.iter().take(1) {
            qualifier(self, base)?;
        }
        self.builder.add(BREAK)?;
        self.token(&reference.colons.token, ZERO, None)?;
        for (arguments, arguments_node) in reference.arguments.iter().zip(parts.iter().skip(1)) {
            self.typed_type_argument_list(arguments, arguments_node, OPEN_PLUS_FOUR)?;
        }
        self.token(&reference.name.token, ZERO, None)?;
        self.builder.add(CLOSE)
    }

    pub(super) fn typed_type_argument_list(
        &mut self,
        arguments: &'a TypeArguments<ArgumentType>,
        node: &'a Node,
        opener: Op<'static>,
    ) -> Result<(), Unformatted> {
        let listed = std::iter::once((None, arguments.first.as_ref())).chain(
            arguments
                .rest
                .iter()
                .map(|(comma, argument)| (Some(comma), argument)),
        );
        let nodes: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
        if nodes.len() != 1 + arguments.rest.len() {
            return Err(Unformatted::Deferred);
        }
        self.token(&arguments.open.token, ZERO, None)?;
        self.builder.add(opener)?;
        self.builder.add(Op::Fence)?;
        for ((comma, argument), argument_node) in listed.zip(nodes) {
            if let Some(comma) = comma {
                self.token(&comma.token, ZERO, None)?;
                self.builder.add(FILL_SPACE)?;
            }
            self.typed_argument_type(argument, argument_node)?;
        }
        self.builder.add(CLOSE)?;
        match &arguments.close {
            Closing::Whole(close) | Closing::Split(close) => self.token(&close.token, ZERO, None),
        }
    }
}
