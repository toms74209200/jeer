use super::super::builder::{Op, Unformatted};
use super::declarations::NODE;
use super::expressions::{self, Argued, Head, Indexed, Link, TypeArgued};
use super::primaries::{AnnotatedType, Primary, TypeHead};
use super::types::TypeAnnotations;
use super::{BREAK, CLOSE, FILL_SPACE, OPEN_PLUS_FOUR, Visitor, ZERO};
use crate::lexer::token::Token;
use crate::parser::creators::Inner;
use crate::parser::grammar::{Closing, Lexeme};
use crate::parser::modifiers::Annotation;
use crate::parser::pretty::{Printing, Unprinted};
use crate::parser::selectors::{
    Call, ClassLiteral, Dotted, End, Index, Invoked, Qualified, Reference, Rest, Segment, Select,
    SuperSuffix,
};
use crate::parser::syntax::{Element, Node, NodeKind};
use crate::parser::types::{ArgumentType, TypeArguments};
use std::ops::ControlFlow;

pub(super) type Qualifier<'a, 'q> =
    &'q dyn Fn(&mut Visitor<'a>, &'a Node) -> Result<(), Unformatted>;

type Pair<'a> = (&'a Token, &'a Token, Part);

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

#[derive(Clone, Copy)]
pub(super) enum Leader<'a> {
    Name(&'a Token),
    Annotated(AnnotatedType<'a>),
}

#[derive(Clone, Copy)]
pub(super) enum Base<'a> {
    Name(Leader<'a>, Named<'a>),
    Primary(Primary<'a>),
    Literal(&'a Token, &'a [(Lexeme, Lexeme)], &'a ClassLiteral),
    Referenced(&'a Token, &'a [(Lexeme, Lexeme)], &'a Reference),
    Classed(TypeHead<'a>, &'a ClassLiteral),
}

#[derive(Clone, Copy)]
pub(super) enum Qualifying<'a> {
    Names(&'a Token, &'a [(Lexeme, Lexeme)]),
    Selected(&'a [Rest], Base<'a>),
}

#[derive(Clone, Copy)]
pub(super) struct Referenced<'a> {
    pub(super) qualifier: Qualifying<'a>,
    pub(super) reference: &'a Reference,
}

#[derive(Clone, Copy)]
pub(super) struct Enclosed<'a> {
    pub(super) qualifier: Qualifying<'a>,
    pub(super) dot: &'a Token,
    pub(super) inner: &'a Inner,
}

enum Selected<'a> {
    Referenced(Referenced<'a>),
    Enclosed(Enclosed<'a>),
}

enum Selection<'a> {
    Based(Vec<&'a Index>, Vec<Field<'a>>),
    Selected(Selected<'a>, Vec<&'a Index>, Vec<Field<'a>>),
}

#[derive(Clone, Copy)]
enum Ended<'a> {
    Named,
    Index(&'a Index),
    Call(Called<'a>),
}

#[derive(Clone, Copy)]
enum Ending<'a> {
    Ends(Ended<'a>),
    Selected(&'a Token, &'a Token, Suffix<'a>),
}

#[derive(Clone, Copy)]
enum Part {
    Field,
    Typed,
}

impl From<Part> for Suffix<'_> {
    fn from(part: Part) -> Self {
        match part {
            Part::Field => Suffix::Field,
            Part::Typed => Suffix::Typed,
        }
    }
}

#[derive(Clone, Copy)]
enum Suffix<'a> {
    Field,
    Typed,
    Invoked(Called<'a>),
    Super(&'a Call),
}

struct Field<'a> {
    dot: &'a Token,
    name: &'a Token,
    suffix: Suffix<'a>,
    indices: Vec<&'a Index>,
}

impl<'a> Base<'a> {
    pub(super) fn start(self) -> &'a Token {
        match self {
            Base::Name(_, Named::Called((Some(arguments), _))) => &arguments.open.token,
            Base::Name(Leader::Name(name), _)
            | Base::Literal(name, ..)
            | Base::Referenced(name, ..) => name,
            Base::Name(Leader::Annotated(annotated), _) => annotated.name,
            Base::Primary(primary) => primary.start(),
            Base::Classed(head, _) => Primary::Type(head).start(),
        }
    }
}

impl<'a> Qualifying<'a> {
    fn start(self) -> &'a Token {
        match self {
            Qualifying::Names(name, _) => name,
            Qualifying::Selected(_, base) => base.start(),
        }
    }
}

fn link_end(name: &Token, call: Option<&Call>, indices: &[&Index]) -> usize {
    match (indices.last(), call) {
        (Some(index), _) => index.close.token.end,
        (None, Some(call)) => call.close.token.end,
        (None, None) => name.end,
    }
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
                        ..,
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
        let selection = match rest.iter().enumerate().rev().try_fold(
            (Vec::new(), Vec::new()),
            |(pending, later): (Vec<&'a Index>, Vec<Field<'a>>), (at, selector)| {
                let (dot, name, suffix) = match selector {
                    Rest::Index(index) => {
                        return ControlFlow::Continue((
                            std::iter::once(index).chain(pending).collect(),
                            later,
                        ));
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
                    Rest::Dotted(dot, Dotted::Created(inner)) => {
                        return ControlFlow::Break(Selection::Selected(
                            Selected::Enclosed(Enclosed {
                                qualifier: Qualifying::Selected(rest.split_at(at).0, *base),
                                dot: &dot.token,
                                inner,
                            }),
                            pending,
                            later,
                        ));
                    }
                    Rest::Reference(reference) => {
                        return ControlFlow::Break(Selection::Selected(
                            Selected::Referenced(Referenced {
                                qualifier: Qualifying::Selected(rest.split_at(at).0, *base),
                                reference,
                            }),
                            pending,
                            later,
                        ));
                    }
                };
                ControlFlow::Continue((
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
            },
        ) {
            ControlFlow::Continue((pending, later)) => Selection::Based(pending, later),
            ControlFlow::Break(selection) => selection,
        };
        let typed_links = |selects: &[Field<'a>], node: &'a Node| {
            selects
                .iter()
                .rev()
                .try_fold((node, Vec::new()), |(outer, later), select| {
                    let end = link_end(
                        select.name,
                        match select.suffix {
                            Suffix::Invoked((_, call)) | Suffix::Super(call) => Some(call),
                            Suffix::Field | Suffix::Typed => None,
                        },
                        &select.indices,
                    );
                    let (access, indices) = typed_indices(&select.indices, outer)?;
                    let (inner, call) = match (select.suffix, access.children.as_slice()) {
                        (
                            Suffix::Field,
                            [
                                Element::Node(inner),
                                ..,
                                Element::Token(_),
                                Element::Token(_),
                            ],
                        )
                        | (
                            Suffix::Typed,
                            [
                                Element::Node(inner),
                                ..,
                                Element::Token(_),
                                Element::Node(_),
                                Element::Token(_),
                            ],
                        ) => (inner, None),
                        (
                            Suffix::Invoked((None, call)),
                            [
                                Element::Node(inner),
                                ..,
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
                                ..,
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
                            [
                                Element::Node(inner),
                                ..,
                                Element::Token(_),
                                Element::Token(_),
                            ] => (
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
        let typed_selected = |visitor: &mut Visitor<'a>,
                              selected: Selected<'a>,
                              pending: Vec<&'a Index>,
                              later: Vec<Field<'a>>| {
            match (pending.as_slice(), later.as_slice()) {
                ([], []) => match selected {
                    Selected::Referenced(referenced) => visitor.typed_reference(
                        referenced.reference,
                        node,
                        &|visitor, qualifier| {
                            visitor.typed_qualifier(&referenced.qualifier, qualifier)
                        },
                    ),
                    Selected::Enclosed(enclosed) => {
                        visitor.typed_qualified_creation(&enclosed, node)
                    }
                },
                ([_, ..], _) | (_, [_, ..]) => {
                    let (receiver, links) = typed_links(&later, node)?;
                    let (selector, indices) = typed_indices(&pending, receiver)?;
                    let start = match &selected {
                        Selected::Referenced(referenced) => referenced.qualifier.start(),
                        Selected::Enclosed(enclosed) => enclosed.qualifier.start(),
                    }
                    .start;
                    visitor.builder.add(Op::Sync(start))?;
                    let head = match selected {
                        Selected::Referenced(referenced) => {
                            Head::Reference(referenced, selector, indices)
                        }
                        Selected::Enclosed(enclosed) => Head::Enclosed(enclosed, selector, indices),
                    };
                    visitor.dotted(Some(head), links, start)
                }
            }
        };
        let opening = base.start();
        match (selection, base) {
            (Selection::Selected(selected, pending, later), _) => {
                typed_selected(self, selected, pending, later)
            }
            (Selection::Based(pending, later), Base::Name(leader, named)) => {
                let (segments, through, ending): (
                    &'a [(Lexeme, Segment)],
                    Vec<Pair<'a>>,
                    Ending<'a>,
                ) = match *named {
                    Named::Called(called) => (&[], Vec::new(), Ending::Ends(Ended::Call(called))),
                    Named::Selected(dot, Select::Field(name)) => (
                        &[],
                        Vec::new(),
                        Ending::Selected(dot, &name.token, Suffix::Field),
                    ),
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
                        Ending::Selected(
                            dot,
                            &name.token,
                            Suffix::Invoked((arguments.as_ref(), call)),
                        ),
                    ),
                    Named::Qualident(segments, None) => {
                        (segments, Vec::new(), Ending::Ends(Ended::Named))
                    }
                    Named::Super {
                        segments,
                        dot,
                        keyword,
                    } => (
                        segments,
                        Vec::new(),
                        Ending::Selected(dot, keyword, Suffix::Field),
                    ),
                    Named::Qualident(segments, Some(End::Index(index))) => {
                        (segments, Vec::new(), Ending::Ends(Ended::Index(index)))
                    }
                    Named::Qualident(segments, Some(End::Call(call))) => (
                        segments,
                        Vec::new(),
                        Ending::Ends(Ended::Call((None, call))),
                    ),
                    Named::Qualident(segments, Some(End::Dotted(dot, qualified))) => {
                        match qualified.as_ref() {
                            Qualified::Invoked(Invoked {
                                arguments,
                                name,
                                call,
                            }) => (
                                segments,
                                Vec::new(),
                                Ending::Selected(
                                    &dot.token,
                                    &name.token,
                                    Suffix::Invoked((arguments.as_ref(), call)),
                                ),
                            ),
                            Qualified::This(this) => (
                                segments,
                                Vec::new(),
                                Ending::Selected(&dot.token, &this.token, Suffix::Field),
                            ),
                            Qualified::Super(
                                keyword,
                                SuperSuffix::Select(selected, Select::Field(name)),
                            ) => (
                                segments,
                                vec![(&dot.token, &keyword.token, Part::Field)],
                                Ending::Selected(&selected.token, &name.token, Suffix::Field),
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
                                vec![(&dot.token, &keyword.token, Part::Field)],
                                Ending::Selected(
                                    &selected.token,
                                    &name.token,
                                    Suffix::Invoked((arguments.as_ref(), call)),
                                ),
                            ),
                            Qualified::Super(keyword, SuperSuffix::Call(call)) => (
                                segments,
                                Vec::new(),
                                Ending::Selected(&dot.token, &keyword.token, Suffix::Super(call)),
                            ),
                            Qualified::Super(keyword, SuperSuffix::Reference(reference)) => {
                                return typed_selected(
                                    self,
                                    Selected::Referenced(Referenced {
                                        qualifier: Qualifying::Selected(
                                            &[],
                                            Base::Name(
                                                *leader,
                                                Named::Super {
                                                    segments,
                                                    dot: &dot.token,
                                                    keyword: &keyword.token,
                                                },
                                            ),
                                        ),
                                        reference,
                                    }),
                                    pending,
                                    later,
                                );
                            }
                            Qualified::Created(inner) => {
                                return typed_selected(
                                    self,
                                    Selected::Enclosed(Enclosed {
                                        qualifier: Qualifying::Selected(
                                            &[],
                                            Base::Name(*leader, Named::Qualident(segments, None)),
                                        ),
                                        dot: &dot.token,
                                        inner,
                                    }),
                                    pending,
                                    later,
                                );
                            }
                            Qualified::Class(class) => (
                                segments,
                                Vec::new(),
                                Ending::Selected(&dot.token, &class.token, Suffix::Field),
                            ),
                        }
                    }
                };
                let named: Vec<Pair<'a>> = segments
                    .iter()
                    .map(|(dot, segment)| match segment {
                        Segment::Field(name) => (&dot.token, &name.token, Part::Field),
                        Segment::Typed(_, name) => (&dot.token, &name.token, Part::Typed),
                    })
                    .chain(through)
                    .collect();
                let fields = |before: &[Pair<'a>], last: Field<'a>, later: Vec<Field<'a>>| {
                    before
                        .iter()
                        .map(|&(dot, name, part)| Field {
                            dot,
                            name,
                            suffix: Suffix::from(part),
                            indices: Vec::new(),
                        })
                        .chain(std::iter::once(last))
                        .chain(later)
                        .collect::<Vec<Field<'a>>>()
                };
                let ((head_call, head), selects): (
                    (Option<Called<'a>>, Vec<&'a Index>),
                    Vec<Field<'a>>,
                ) = match ending {
                    Ending::Selected(dot, last, suffix) => (
                        (None, Vec::new()),
                        fields(
                            &named,
                            Field {
                                dot,
                                name: last,
                                suffix,
                                indices: pending,
                            },
                            later,
                        ),
                    ),
                    Ending::Ends(ended) => {
                        let (called, trailing): (Option<Called<'a>>, Vec<&'a Index>) = match ended {
                            Ended::Named => (None, pending),
                            Ended::Index(index) => {
                                (None, std::iter::once(index).chain(pending).collect())
                            }
                            Ended::Call(call) => (Some(call), pending),
                        };
                        match named.split_last() {
                            None => ((called, trailing), later),
                            Some((&(dot, last, part), before)) => (
                                (None, Vec::new()),
                                fields(
                                    before,
                                    Field {
                                        dot,
                                        name: last,
                                        suffix: called.map_or(Suffix::from(part), Suffix::Invoked),
                                        indices: trailing,
                                    },
                                    later,
                                ),
                            ),
                        }
                    }
                };
                match (*leader, head_call, head.as_slice(), selects.as_slice()) {
                    (Leader::Name(name), None, [], []) => {
                        self.builder.add(Op::Sync(opening.start))?;
                        self.token(name, ZERO, None)
                    }
                    (Leader::Annotated(annotated), None, [], []) => {
                        self.typed_head(&Primary::Annotated(annotated), node)
                    }
                    (Leader::Annotated(annotated), Some(_), _, _) => {
                        self.builder.add(Op::Sync(opening.start))?;
                        let decoded = self.decoded;
                        let select = annotated.class.iter().try_fold(
                            decoded.decoded(annotated.name.start, annotated.name.end),
                            |selected, (_, (annotations, name))| {
                                annotations
                                    .iter()
                                    .try_fold(format!("{selected}."), |printed, annotation| {
                                        String::try_from(Printing(annotation, decoded))
                                            .map(|annotation| format!("{printed}{annotation} "))
                                            .map_err(|Unprinted| Unformatted::Deferred)
                                    })
                                    .map(|printed| {
                                        printed + &decoded.decoded(name.token.start, name.token.end)
                                    })
                            },
                        )?;
                        Err(Unformatted::Rejected {
                            offset: self.builder.input_position,
                            message: format!(
                                "java.lang.AssertionError: {} (...)",
                                select
                                    .split_once('\n')
                                    .map_or(select.as_str(), |(line, _)| line)
                            ),
                        })
                    }
                    (Leader::Annotated(annotated), None, _, _) => {
                        let (receiver, links) = typed_links(&selects, node)?;
                        let (base, indices) = typed_indices(&head, receiver)?;
                        self.builder.add(Op::Sync(opening.start))?;
                        self.dotted(
                            Some(Head::Primary(Primary::Annotated(annotated), base, indices)),
                            links,
                            annotated.name.start,
                        )
                    }
                    (Leader::Name(name), Some(_), _, _)
                    | (Leader::Name(name), _, [_, ..], _)
                    | (Leader::Name(name), _, _, [_, ..]) => {
                        let (receiver, links) = typed_links(&selects, node)?;
                        let end = link_end(name, head_call.map(|(_, call)| call), &head);
                        let (base, indices) = typed_indices(&head, receiver)?;
                        let call = match (head_call, base.children.as_slice()) {
                            (None, [Element::Token(_)]) => None,
                            (Some((None, call)), [Element::Node(_), Element::Node(arguments)]) => {
                                Some(expressions::Call {
                                    type_arguments: None,
                                    arguments: Argued::Typed(call, arguments),
                                })
                            }
                            (
                                Some((Some(explicit), call)),
                                [
                                    Element::Node(type_arguments),
                                    Element::Token(_),
                                    Element::Node(arguments),
                                ],
                            ) => Some(expressions::Call {
                                type_arguments: Some(TypeArgued::Typed(explicit, type_arguments)),
                                arguments: Argued::Typed(call, arguments),
                            }),
                            _ => return Err(Unformatted::Deferred),
                        };
                        self.builder.add(Op::Sync(opening.start))?;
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
            (Selection::Based(pending, later), Base::Primary(primary)) => {
                match (pending.as_slice(), later.as_slice()) {
                    ([], []) => self.typed_head(primary, node),
                    (indices @ [_, ..], []) => {
                        let (base, visited) = typed_indices(indices, node)?;
                        self.builder.add(Op::Sync(opening.start))?;
                        self.builder.add(OPEN_PLUS_FOUR)?;
                        self.typed_head(primary, base)?;
                        self.builder.add(BREAK)?;
                        self.indices(&visited)?;
                        self.builder.add(CLOSE)
                    }
                    (head, [_, ..]) => {
                        let (receiver, links) = typed_links(&later, node)?;
                        let (base, indices) = typed_indices(head, receiver)?;
                        self.builder.add(Op::Sync(opening.start))?;
                        self.dotted(
                            Some(Head::Primary(*primary, base, indices)),
                            links,
                            opening.start,
                        )
                    }
                }
            }
            (Selection::Based(pending, later), Base::Literal(name, fields, literal)) => {
                let (receiver, links) = typed_links(&later, node)?;
                let end = link_end(&literal.keyword.token, None, &pending);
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
                self.builder.add(Op::Sync(opening.start))?;
                self.dotted(None, named, name.start)
            }
            (Selection::Based(pending, later), Base::Classed(head, literal)) => {
                let (receiver, links) = typed_links(&later, node)?;
                let end = link_end(&literal.keyword.token, None, &pending);
                let (classed, indices) = typed_indices(&pending, receiver)?;
                self.builder.add(Op::Sync(opening.start))?;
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
                        opening.start,
                    )?;
                }
                Ok(())
            }
            (Selection::Based(pending, later), Base::Referenced(name, fields, reference)) => {
                typed_selected(
                    self,
                    Selected::Referenced(Referenced {
                        qualifier: Qualifying::Names(name, fields),
                        reference,
                    }),
                    pending,
                    later,
                )
            }
        }
    }

    pub(super) fn typed_qualifier(
        &mut self,
        qualifying: &Qualifying<'a>,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        match *qualifying {
            Qualifying::Names(name, fields) => {
                self.builder.add(Op::Sync(name.start))?;
                self.typed_names(name, fields.iter().map(|(dot, field)| (dot, field)))
            }
            Qualifying::Selected(rest, base) => self.typed_selectors(rest, node, &base),
        }
    }

    pub(super) fn typed_annotated_type(
        &mut self,
        annotations: &'a [Annotation],
        qualifying: &Qualifying<'a>,
        operand: &'a Node,
        qualifier: &'a Node,
    ) -> Result<(), Unformatted> {
        let annotated =
            std::iter::successors(Some(operand), |outer| match outer.children.first() {
                Some(Element::Node(first)) if first.kind != NodeKind::Annotation => Some(first),
                Some(Element::Node(_) | Element::Token(_)) | None => None,
            })
            .last()
            .unwrap_or(operand);
        match *qualifying {
            Qualifying::Names(_, [_, ..])
            | Qualifying::Selected([.., Rest::Dotted(_, Dotted::Select(Select::Field(_)))], _)
            | Qualifying::Selected(
                [],
                Base::Name(_, Named::Super { .. } | Named::Selected(_, Select::Field(_)))
                | Base::Literal(..)
                | Base::Classed(..)
                | Base::Primary(Primary::Type(
                    TypeHead::Basic(_, [_, ..])
                    | TypeHead::Array(..)
                    | TypeHead::Generic(_, _, _, [_, ..], _)
                    | TypeHead::Generic(_, _, _, _, [_, ..]),
                )),
            ) => self.builder.add(Op::Sync(qualifying.start().start)),
            Qualifying::Selected(
                [],
                Base::Name(_, Named::Qualident(_, Some(End::Dotted(_, qualified)))),
            ) if matches!(
                qualified.as_ref(),
                Qualified::This(_)
                    | Qualified::Class(_)
                    | Qualified::Super(_, SuperSuffix::Select(_, Select::Field(_)))
            ) =>
            {
                self.builder.add(Op::Sync(qualifying.start().start))
            }
            _ => {
                self.type_annotations(TypeAnnotations::Own(annotations), annotated)?;
                self.typed_qualifier(qualifying, qualifier)
            }
        }
    }

    pub(super) fn typed_qualified_creation(
        &mut self,
        enclosed: &Enclosed<'a>,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        let parts: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
        self.builder
            .add(Op::Sync(enclosed.qualifier.start().start))?;
        for outer in parts.iter().take(1) {
            self.typed_class_creation(
                &enclosed.inner.new,
                &enclosed.inner.arguments,
                &enclosed.inner.instance,
                parts.split_at(1).1,
                &|visitor| {
                    visitor.typed_qualifier(&enclosed.qualifier, outer)?;
                    visitor.builder.add(BREAK)?;
                    visitor.token(enclosed.dot, ZERO, None)
                },
            )?;
        }
        Ok(())
    }

    pub(super) fn typed_names(
        &mut self,
        name: &'a Token,
        fields: impl Iterator<Item = (&'a Lexeme, &'a Lexeme)>,
    ) -> Result<(), Unformatted> {
        let links: Vec<Link<'a>> = std::iter::once(Link {
            dot: None,
            name,
            call: None,
            indices: Vec::new(),
            end: name.end,
        })
        .chain(fields.map(|(dot, field)| Link {
            dot: Some(&dot.token),
            name: &field.token,
            call: None,
            indices: Vec::new(),
            end: field.token.end,
        }))
        .collect();
        match links.as_slice() {
            [_] => self.token(name, ZERO, None),
            _ => self.dotted(None, links, name.start),
        }
    }

    pub(super) fn typed_annotated_member_select(
        &mut self,
        annotated: AnnotatedType<'a>,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        let fields = |segments: &'a [(Lexeme, (Vec<Annotation>, Lexeme))]| {
            segments.iter().map(|(dot, (_, field))| (dot, field))
        };
        match annotated
            .class
            .iter()
            .enumerate()
            .rfind(|(_, (_, (annotations, _)))| !annotations.is_empty())
        {
            None => self.typed_names(annotated.name, fields(annotated.class)),
            Some((at, (dot, (annotations, name)))) => match annotated.class.split_at(at + 1) {
                (_, []) => {
                    self.typed_annotated_member_select(
                        AnnotatedType {
                            name: annotated.name,
                            class: &annotated.class[..at],
                        },
                        node,
                    )?;
                    self.token(&dot.token, ZERO, None)?;
                    let annotation_nodes = node
                        .children
                        .iter()
                        .skip_while(|child| match child {
                            Element::Token(token) => token.start != dot.token.start,
                            Element::Node(_) => true,
                        })
                        .filter_map(NODE);
                    for (annotation, annotation_node) in annotations.iter().zip(annotation_nodes) {
                        self.typed_annotation(annotation, annotation_node)?;
                        self.builder.add(FILL_SPACE)?;
                    }
                    self.token(&name.token, ZERO, None)
                }
                (through, after @ [_, ..]) => self.dotted(
                    Some(Head::Primary(
                        Primary::Annotated(AnnotatedType {
                            name: annotated.name,
                            class: through,
                        }),
                        node,
                        Vec::new(),
                    )),
                    fields(after)
                        .map(|(dot, field)| Link {
                            dot: Some(&dot.token),
                            name: &field.token,
                            call: None,
                            indices: Vec::new(),
                            end: field.token.end,
                        })
                        .collect(),
                    annotated.name.start,
                ),
            },
        }
    }

    pub(super) fn typed_reference(
        &mut self,
        reference: &'a Reference,
        node: &'a Node,
        qualifier: Qualifier<'a, '_>,
    ) -> Result<(), Unformatted> {
        let parts: Vec<&'a Node> = node
            .children
            .iter()
            .filter_map(NODE)
            .filter(|part| part.kind != NodeKind::Annotation)
            .collect();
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

#[cfg(test)]
mod tests {
    use super::{Base, Qualifying, link_end};
    use crate::gjf::visitor::primaries::Primary;
    use crate::parser::compilation_unit::Item;
    use crate::parser::declarations::{Initializer, Member};
    use crate::parser::names::Read;
    use crate::parser::operators::{Operand, Operation};
    use crate::parser::selectors::{End, Qualident, Rest};

    #[test]
    fn when_qualifying_start_with_names_or_a_selected_base_then_returns_its_first_token() {
        let cases = ["Object x = b.c::d;", "Object x = (b).c::d;"];
        let starts: Vec<&str> = cases
            .iter()
            .map(|source| {
                let unit = crate::parser::parse(source).expect("the source parses");
                let [Item::Member(member)] = unit.unit.items.as_slice() else {
                    panic!("{source}");
                };
                let Member::Field(field) = member.as_ref() else {
                    panic!("{source}");
                };
                let Some((_, Initializer::Expression(assigned))) =
                    &field.declarators.first.initializer
                else {
                    panic!("{source}");
                };

                let start = match &assigned.target.condition {
                    Operation::Operand(Operand::Named(named)) => match &named.read {
                        Read::Referenced { fields } => {
                            Qualifying::Names(&named.name.token, fields).start().start
                        }
                        _ => panic!("{source}"),
                    },
                    Operation::Operand(Operand::Parenthesized(parenthesized, _)) => {
                        Qualifying::Selected(
                            &[],
                            Base::Primary(Primary::Parenthesized(parenthesized)),
                        )
                        .start()
                        .start
                    }
                    _ => panic!("{source}"),
                };

                &source[start..start + 1]
            })
            .collect();

        assert_eq!(starts, ["b", "("]);
    }

    #[test]
    fn when_link_end_with_a_name_a_call_or_indices_then_returns_the_end_of_its_last_token() {
        let cases = [
            ("b", "b"),
            ("b(c)", "b(c)"),
            ("b[0]", "b[0]"),
            ("b(c)[0][1]", "b(c)[0][1]"),
        ];
        for (expression, expected) in cases {
            let source = format!("Object x = {expression};");
            let unit = crate::parser::parse(&source).expect("the source parses");
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{expression}");
            };
            let Member::Field(field) = member.as_ref() else {
                panic!("{expression}");
            };
            let Some((_, Initializer::Expression(assigned))) = &field.declarators.first.initializer
            else {
                panic!("{expression}");
            };
            let Operation::Operand(Operand::Named(named)) = &assigned.target.condition else {
                panic!("{expression}");
            };
            let Read::Qualified(Qualident { segments, end }) = &named.read else {
                panic!("{expression}");
            };
            let [] = segments.as_slice() else {
                panic!("{expression}");
            };
            let call = match end {
                Some(End::Call(call)) => Some(call),
                _ => None,
            };
            let indices: Vec<_> = match end {
                Some(End::Index(index)) => Some(index),
                _ => None,
            }
            .into_iter()
            .chain(named.rest.iter().filter_map(|rest| match rest {
                Rest::Index(index) => Some(index),
                _ => None,
            }))
            .collect();

            let end = link_end(&named.name.token, call, &indices);

            let start = named.name.token.start;
            assert_eq!(&source[start..end], expected, "{expression}");
        }
    }
}
