use super::super::builder::{Op, Unformatted, rejected};
use super::super::escapes;
use super::annotations::AnnotationKind;
use super::expressions::{Anonymous, Head, Link};
use super::primaries::{AnnotatedType, Primary, TypeHead};
use super::{BREAK, CLOSE, FILL_SPACE, OPEN_PLUS_FOUR, Visitor, ZERO};
use crate::lexer::token::Token;
use crate::parser::creators::{Created, Inner, Instance};
use crate::parser::grammar::{Closing, Lexeme};
use crate::parser::modifiers::Annotation;
use crate::parser::pretty::Printing;
use crate::parser::selectors::{
    Call, ClassLiteral, Dotted, End, Index, Invoked, Qualified, Reference, Rest, Segment, Select,
    SuperSuffix,
};
use crate::parser::types::{ArgumentType, TypeArguments};
use std::collections::VecDeque;
use std::ops::ControlFlow;

pub(super) type Qualifier<'a, 'q> = &'q dyn Fn(&mut Visitor<'a>) -> Result<(), Unformatted>;

type Pair<'a> = (&'a Token, &'a Token, Part);

pub(super) type Called<'a> = (Option<&'a TypeArguments<ArgumentType>>, &'a Call);

#[derive(Clone, Copy)]
pub(super) enum Named<'a> {
    Qualident(&'a [(Lexeme, Segment)], Option<&'a End>),
    Fields(&'a [(Lexeme, Lexeme)]),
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

enum Names<'a> {
    Segments(&'a [(Lexeme, Segment)], Vec<Pair<'a>>),
    Fields(&'a [(Lexeme, Lexeme)]),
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
    pub(super) fn start(self) -> &'a Token {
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
        base: &Base<'a>,
    ) -> Result<(), Unformatted> {
        let selection = match rest.iter().enumerate().rev().try_fold(
            (VecDeque::new(), VecDeque::with_capacity(rest.len())),
            |(mut pending, mut later): (VecDeque<&'a Index>, VecDeque<Field<'a>>),
             (at, selector)| {
                let (dot, name, suffix) = match selector {
                    Rest::Index(index) => {
                        pending.push_front(index);
                        return ControlFlow::Continue((pending, later));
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
                            Vec::from(pending),
                            Vec::from(later),
                        ));
                    }
                    Rest::Reference(reference) => {
                        return ControlFlow::Break(Selection::Selected(
                            Selected::Referenced(Referenced {
                                qualifier: Qualifying::Selected(rest.split_at(at).0, *base),
                                reference,
                            }),
                            Vec::from(pending),
                            Vec::from(later),
                        ));
                    }
                };
                later.push_front(Field {
                    dot: &dot.token,
                    name: &name.token,
                    suffix,
                    indices: Vec::from(pending),
                });
                ControlFlow::Continue((VecDeque::new(), later))
            },
        ) {
            ControlFlow::Continue((pending, later)) => {
                Selection::Based(Vec::from(pending), Vec::from(later))
            }
            ControlFlow::Break(selection) => selection,
        };
        let typed_links = |selects: Vec<Field<'a>>| {
            selects
                .into_iter()
                .map(|select| {
                    let call = match select.suffix {
                        Suffix::Field | Suffix::Typed => None,
                        Suffix::Invoked(called) => Some(called),
                        Suffix::Super(call) => Some((None, call)),
                    };
                    Link {
                        dot: Some(select.dot),
                        name: select.name,
                        call,
                        end: link_end(select.name, call.map(|(_, call)| call), &select.indices),
                        indices: select.indices,
                    }
                })
                .collect::<Vec<Link<'a>>>()
        };
        let typed_selected = |visitor: &mut Visitor<'a>,
                              selected: Selected<'a>,
                              pending: Vec<&'a Index>,
                              later: Vec<Field<'a>>| {
            match (pending.as_slice(), later.as_slice()) {
                ([], []) => match selected {
                    Selected::Referenced(referenced) => visitor
                        .typed_reference(referenced.reference, &|visitor| {
                            visitor.typed_qualifier(&referenced.qualifier)
                        }),
                    Selected::Enclosed(enclosed) => visitor.typed_qualified_creation(&enclosed),
                },
                ([_, ..], _) | (_, [_, ..]) => {
                    let start = match &selected {
                        Selected::Referenced(referenced) => referenced.qualifier.start(),
                        Selected::Enclosed(enclosed) => enclosed.qualifier.start(),
                    }
                    .start;
                    visitor.builder.add(Op::Sync(start))?;
                    let head = match (selected, pending.as_slice(), later.as_slice()) {
                        (Selected::Enclosed(enclosed), [], [first, ..])
                            if enclosed.inner.instance.body.is_some() =>
                        {
                            Head::Anonymous(Anonymous::Enclosed(enclosed), first.dot)
                        }
                        (Selected::Referenced(referenced), _, _) => {
                            Head::Reference(referenced, pending)
                        }
                        (Selected::Enclosed(enclosed), _, _) => Head::Enclosed(enclosed, pending),
                    };
                    visitor.dotted(Some(head), typed_links(later), start)
                }
            }
        };
        let opening = base.start();
        match (selection, base) {
            (Selection::Selected(selected, pending, later), _) => {
                typed_selected(self, selected, pending, later)
            }
            (Selection::Based(pending, later), Base::Name(leader, named)) => {
                let (names, ending): (Names<'a>, Ending<'a>) = match *named {
                    Named::Called(called) => (
                        Names::Segments(&[], Vec::new()),
                        Ending::Ends(Ended::Call(called)),
                    ),
                    Named::Selected(dot, Select::Field(name)) => (
                        Names::Segments(&[], Vec::new()),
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
                        Names::Segments(&[], Vec::new()),
                        Ending::Selected(
                            dot,
                            &name.token,
                            Suffix::Invoked((arguments.as_ref(), call)),
                        ),
                    ),
                    Named::Qualident(segments, None) => (
                        Names::Segments(segments, Vec::new()),
                        Ending::Ends(Ended::Named),
                    ),
                    Named::Fields(fields) => (Names::Fields(fields), Ending::Ends(Ended::Named)),
                    Named::Super {
                        segments,
                        dot,
                        keyword,
                    } => (
                        Names::Segments(segments, Vec::new()),
                        Ending::Selected(dot, keyword, Suffix::Field),
                    ),
                    Named::Qualident(segments, Some(End::Index(index))) => (
                        Names::Segments(segments, Vec::new()),
                        Ending::Ends(Ended::Index(index)),
                    ),
                    Named::Qualident(segments, Some(End::Call(call))) => (
                        Names::Segments(segments, Vec::new()),
                        Ending::Ends(Ended::Call((None, call))),
                    ),
                    Named::Qualident(segments, Some(End::Dotted(dot, qualified))) => {
                        match qualified.as_ref() {
                            Qualified::Invoked(Invoked {
                                arguments,
                                name,
                                call,
                            }) => (
                                Names::Segments(segments, Vec::new()),
                                Ending::Selected(
                                    &dot.token,
                                    &name.token,
                                    Suffix::Invoked((arguments.as_ref(), call)),
                                ),
                            ),
                            Qualified::This(this) => (
                                Names::Segments(segments, Vec::new()),
                                Ending::Selected(&dot.token, &this.token, Suffix::Field),
                            ),
                            Qualified::Super(
                                keyword,
                                SuperSuffix::Select(selected, Select::Field(name)),
                            ) => (
                                Names::Segments(
                                    segments,
                                    vec![(&dot.token, &keyword.token, Part::Field)],
                                ),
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
                                Names::Segments(
                                    segments,
                                    vec![(&dot.token, &keyword.token, Part::Field)],
                                ),
                                Ending::Selected(
                                    &selected.token,
                                    &name.token,
                                    Suffix::Invoked((arguments.as_ref(), call)),
                                ),
                            ),
                            Qualified::Super(keyword, SuperSuffix::Call(call)) => (
                                Names::Segments(segments, Vec::new()),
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
                                Names::Segments(segments, Vec::new()),
                                Ending::Selected(&dot.token, &class.token, Suffix::Field),
                            ),
                        }
                    }
                };
                let named: Vec<Pair<'a>> = match names {
                    Names::Segments(segments, through) => segments
                        .iter()
                        .map(|(dot, segment)| match segment {
                            Segment::Field(name) => (&dot.token, &name.token, Part::Field),
                            Segment::Typed(_, name) => (&dot.token, &name.token, Part::Typed),
                        })
                        .chain(through)
                        .collect(),
                    Names::Fields(fields) => fields
                        .iter()
                        .map(|(dot, field)| (&dot.token, &field.token, Part::Field))
                        .collect(),
                };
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
                        self.typed_head(&Primary::Annotated(annotated))
                    }
                    (Leader::Annotated(annotated), Some(_), _, _) => {
                        self.builder.add(Op::Sync(opening.start))?;
                        let decoded = self.decoded;
                        let name = |token: &Token| {
                            escapes::name(
                                &self.source[token.start..token.end],
                                token.start,
                                decoded,
                            )
                        };
                        let select = annotated.class.iter().fold(
                            name(annotated.name).into_owned(),
                            |selected, (_, (annotations, segment))| {
                                annotations.iter().fold(
                                    format!("{selected}."),
                                    |printed, annotation| {
                                        format!("{printed}{} ", Printing(annotation, decoded))
                                    },
                                ) + &name(&segment.token)
                            },
                        );
                        Err(rejected(
                            self.builder.input_position,
                            format!(
                                "java.lang.AssertionError: {} (...)",
                                select
                                    .split_once('\n')
                                    .map_or(select.as_str(), |(line, _)| line)
                            ),
                        ))
                    }
                    (Leader::Annotated(annotated), None, _, _) => {
                        self.builder.add(Op::Sync(opening.start))?;
                        self.dotted(
                            Some(Head::Primary(Primary::Annotated(annotated), head)),
                            typed_links(selects),
                            annotated.name.start,
                        )
                    }
                    (Leader::Name(name), Some(_), _, _)
                    | (Leader::Name(name), _, [_, ..], _)
                    | (Leader::Name(name), _, _, [_, ..]) => {
                        let end = link_end(name, head_call.map(|(_, call)| call), &head);
                        self.builder.add(Op::Sync(opening.start))?;
                        self.dotted(
                            None,
                            std::iter::once(Link {
                                dot: None,
                                name,
                                call: head_call,
                                indices: head,
                                end,
                            })
                            .chain(typed_links(selects))
                            .collect(),
                            name.start,
                        )
                    }
                }
            }
            (Selection::Based(pending, later), Base::Primary(primary)) => {
                match (pending.as_slice(), later.as_slice()) {
                    ([], []) => self.typed_head(primary),
                    ([_, ..], []) => {
                        self.builder.add(Op::Sync(opening.start))?;
                        self.builder.add(OPEN_PLUS_FOUR)?;
                        self.typed_head(primary)?;
                        self.builder.add(BREAK)?;
                        self.indices(&pending)?;
                        self.builder.add(CLOSE)
                    }
                    (_, [first, ..]) => {
                        self.builder.add(Op::Sync(opening.start))?;
                        let head = match (primary, pending.as_slice()) {
                            (Primary::Created(creator), [])
                                if matches!(
                                    creator.created,
                                    Created::Class(Instance { body: Some(_), .. })
                                ) =>
                            {
                                Head::Anonymous(Anonymous::Created(creator), first.dot)
                            }
                            _ => Head::Primary(*primary, pending),
                        };
                        self.dotted(Some(head), typed_links(later), opening.start)
                    }
                }
            }
            (Selection::Based(pending, later), Base::Literal(name, fields, literal)) => {
                let end = link_end(&literal.keyword.token, None, &pending);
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
                    indices: pending,
                    end,
                }))
                .chain(typed_links(later))
                .collect();
                self.builder.add(Op::Sync(opening.start))?;
                self.dotted(None, named, name.start)
            }
            (Selection::Based(pending, later), Base::Classed(head, literal)) => {
                let end = link_end(&literal.keyword.token, None, &pending);
                self.builder.add(Op::Sync(opening.start))?;
                self.dotted(
                    Some(Head::Primary(Primary::Type(*head), Vec::new())),
                    std::iter::once(Link {
                        dot: Some(&literal.dot.token),
                        name: &literal.keyword.token,
                        call: None,
                        indices: pending,
                        end,
                    })
                    .chain(typed_links(later))
                    .collect(),
                    opening.start,
                )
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
    ) -> Result<(), Unformatted> {
        match *qualifying {
            Qualifying::Names(name, fields) => {
                self.typed_names(name, fields.iter().map(|(dot, field)| (dot, field)))
            }
            Qualifying::Selected(rest, base) => self.typed_selectors(rest, &base),
        }
    }

    pub(super) fn typed_annotated_type(
        &mut self,
        annotations: &'a (Annotation, Vec<Annotation>),
        qualifying: &Qualifying<'a>,
    ) -> Result<(), Unformatted> {
        let start = match *qualifying {
            Qualifying::Names(_, [_, ..])
            | Qualifying::Selected([.., Rest::Dotted(_, Dotted::Select(Select::Field(_)))], _)
            | Qualifying::Selected(
                [],
                Base::Name(_, Named::Super { .. } | Named::Selected(_, Select::Field(_)))
                | Base::Literal(..)
                | Base::Classed(..)
                | Base::Primary(Primary::Type(TypeHead::Generic(.., [.., (_, (_, None))], []))),
            ) => qualifying.start(),
            Qualifying::Selected(
                [],
                Base::Primary(Primary::Type(
                    TypeHead::Basic(_, [outermost, ..])
                    | TypeHead::Array(_, _, outermost, _)
                    | TypeHead::Generic(.., [outermost, ..]),
                )),
            ) if outermost.annotations.is_empty() => qualifying.start(),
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
                qualifying.start()
            }
            _ => &annotations.0.at.token,
        };
        self.builder.add(Op::Sync(start.start))?;
        self.type_annotations(std::iter::once(&annotations.0).chain(&annotations.1))?;
        self.typed_qualifier(qualifying)
    }

    pub(super) fn typed_qualified_creation(
        &mut self,
        enclosed: &Enclosed<'a>,
    ) -> Result<(), Unformatted> {
        self.builder
            .add(Op::Sync(enclosed.qualifier.start().start))?;
        self.typed_class_creation(
            &enclosed.inner.new,
            &enclosed.inner.arguments,
            &enclosed.inner.instance,
            &|visitor| {
                visitor.typed_qualifier(&enclosed.qualifier)?;
                visitor.builder.add(BREAK)?;
                visitor.token(enclosed.dot, ZERO, None)
            },
        )
    }

    pub(super) fn typed_names(
        &mut self,
        name: &'a Token,
        fields: impl Iterator<Item = (&'a Lexeme, &'a Lexeme)>,
    ) -> Result<(), Unformatted> {
        self.builder.add(Op::Sync(name.start))?;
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
                    self.typed_annotated_member_select(AnnotatedType {
                        name: annotated.name,
                        class: &annotated.class[..at],
                    })?;
                    self.token(&dot.token, ZERO, None)?;
                    for annotation in annotations {
                        self.typed_annotation(annotation, AnnotationKind::Type)?;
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
        qualifier: Qualifier<'a, '_>,
    ) -> Result<(), Unformatted> {
        self.builder.add(OPEN_PLUS_FOUR)?;
        qualifier(self)?;
        self.builder.add(BREAK)?;
        self.token(&reference.colons.token, ZERO, None)?;
        if let Some(arguments) = &reference.arguments {
            self.typed_type_argument_list(arguments, OPEN_PLUS_FOUR)?;
        }
        self.token(&reference.name.token, ZERO, None)?;
        self.builder.add(CLOSE)
    }

    pub(super) fn typed_type_argument_list(
        &mut self,
        arguments: &'a TypeArguments<ArgumentType>,
        opener: Op<'static>,
    ) -> Result<(), Unformatted> {
        let listed = std::iter::once((None, arguments.first.as_ref())).chain(
            arguments
                .rest
                .iter()
                .map(|(comma, argument)| (Some(comma), argument)),
        );
        self.token(&arguments.open.token, ZERO, None)?;
        self.builder.add(opener)?;
        self.builder.add(Op::Fence)?;
        for (comma, argument) in listed {
            if let Some(comma) = comma {
                self.token(&comma.token, ZERO, None)?;
                self.builder.add(FILL_SPACE)?;
            }
            self.typed_argument_type(argument)?;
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
