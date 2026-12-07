use super::super::builder::{Op, Unformatted};
use super::declarations::NODE;
use super::expressions::{self, Indexed, Link};
use super::{BREAK, CLOSE, FILL_SPACE, OPEN_PLUS_FOUR, Visitor, ZERO};
use crate::lexer::token::Token;
use crate::parser::grammar::Closing;
use crate::parser::grammar::Lexeme;
use crate::parser::selectors::{Dotted, Index, Reference, Rest, Segment, Select};
use crate::parser::syntax::{Element, Node};

pub(super) type Qualifier<'a, 'q> =
    &'q dyn Fn(&mut Visitor<'a>, &'a Node) -> Result<(), Unformatted>;

pub(super) enum Base<'a, 'q> {
    Name(&'a Token, &'a [(Lexeme, Segment)], Option<&'a Index>),
    Primary(Qualifier<'a, 'q>),
    Selected,
}

#[derive(Clone, Copy)]
enum Start<'a> {
    Name(&'a Token),
    Segment(&'a Lexeme, &'a Segment),
    Select(&'a Lexeme, &'a Lexeme),
}

#[derive(Clone, Copy)]
enum Step<'a> {
    Start(Start<'a>),
    Index(&'a Index),
}

struct Field<'a> {
    start: Start<'a>,
    indices: Vec<&'a Index>,
}

impl<'a> Visitor<'a> {
    pub(super) fn typed_selectors(
        &mut self,
        rest: &'a [Rest],
        node: &'a Node,
        base: &Base<'a, '_>,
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
        match (rest, base) {
            ([before @ .., Rest::Reference(reference)], _) => {
                self.typed_reference(reference, node, &|visitor, qualifier| {
                    visitor.typed_selectors(before, qualifier, base)
                })
            }
            ([] | [.., Rest::Index(_) | Rest::Dotted(..)], Base::Name(name, segments, index)) => {
                let steps: Option<Vec<Step<'a>>> = segments
                    .iter()
                    .map(|(dot, segment)| Some(Step::Start(Start::Segment(dot, segment))))
                    .chain(index.iter().map(|index| Some(Step::Index(index))))
                    .chain(rest.iter().map(|selector| match selector {
                        Rest::Index(index) => Some(Step::Index(index)),
                        Rest::Dotted(dot, Dotted::Select(Select::Field(name))) => {
                            Some(Step::Start(Start::Select(dot, name)))
                        }
                        Rest::Dotted(
                            _,
                            Dotted::Select(Select::Invoked(_))
                            | Dotted::Super(..)
                            | Dotted::Created(_),
                        )
                        | Rest::Reference(_) => None,
                    }))
                    .collect();
                match steps.as_deref() {
                    None => self.scan(node),
                    Some([]) => {
                        self.sync(node)?;
                        self.token(name, ZERO, None)
                    }
                    Some(steps @ [_, ..]) => {
                        let fields = steps.iter().fold(
                            vec![Field {
                                start: Start::Name(name),
                                indices: Vec::new(),
                            }],
                            |mut fields, step| {
                                match step {
                                    Step::Start(start) => fields.push(Field {
                                        start: *start,
                                        indices: Vec::new(),
                                    }),
                                    Step::Index(index) => {
                                        for field in fields.iter_mut().rev().take(1) {
                                            field.indices.push(index);
                                        }
                                    }
                                }
                                fields
                            },
                        );
                        let (_, links) = fields.iter().rev().try_fold(
                            (node, Vec::new()),
                            |(outer, later), field| {
                                let (_, end) = self.span(outer)?;
                                let (receiver, indices) = typed_indices(&field.indices, outer)?;
                                let (inner, dot, name) =
                                    match (field.start, receiver.children.as_slice()) {
                                        (
                                            Start::Segment(dot, Segment::Field(name))
                                            | Start::Select(dot, name),
                                            [
                                                Element::Node(inner),
                                                Element::Token(_),
                                                Element::Token(_),
                                            ],
                                        ) => (inner, Some(&dot.token), &name.token),
                                        (Start::Name(name), [Element::Token(_)]) => {
                                            (receiver, None, name)
                                        }
                                        _ => return Err(Unformatted::Deferred),
                                    };
                                Ok((
                                    inner,
                                    std::iter::once(Link {
                                        dot,
                                        name,
                                        call: None,
                                        indices,
                                        end,
                                    })
                                    .chain(later)
                                    .collect(),
                                ))
                            },
                        )?;
                        self.sync(node)?;
                        self.chain(None, links, name.start)
                    }
                }
            }
            ([] | [.., Rest::Index(_) | Rest::Dotted(..)], Base::Primary(qualifier)) => {
                let indices: Option<Vec<&'a Index>> = rest
                    .iter()
                    .map(|selector| match selector {
                        Rest::Index(index) => Some(index),
                        Rest::Dotted(..) | Rest::Reference(_) => None,
                    })
                    .collect();
                match indices.as_deref() {
                    None => self.scan(node),
                    Some([]) => qualifier(self, node),
                    Some(indices @ [_, ..]) => {
                        let (primary, visited) = typed_indices(indices, node)?;
                        self.sync(node)?;
                        self.builder.add(OPEN_PLUS_FOUR)?;
                        qualifier(self, primary)?;
                        self.builder.add(BREAK)?;
                        self.indices(&visited)?;
                        self.builder.add(CLOSE)
                    }
                }
            }
            ([] | [.., Rest::Index(_) | Rest::Dotted(..)], Base::Selected) => self.scan(node),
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
            let listed = std::iter::once((None, arguments.first.as_ref())).chain(
                arguments
                    .rest
                    .iter()
                    .map(|(comma, argument)| (Some(comma), argument)),
            );
            self.token(&arguments.open.token, ZERO, None)?;
            self.builder.add(OPEN_PLUS_FOUR)?;
            self.builder.add(Op::Fence)?;
            for ((comma, argument), argument_node) in
                listed.zip(arguments_node.children.iter().filter_map(NODE))
            {
                if let Some(comma) = comma {
                    self.token(&comma.token, ZERO, None)?;
                    self.builder.add(FILL_SPACE)?;
                }
                self.typed_argument_type(argument, argument_node)?;
            }
            self.builder.add(CLOSE)?;
            match &arguments.close {
                Closing::Whole(close) | Closing::Split(close) => {
                    self.token(&close.token, ZERO, None)?;
                }
            }
        }
        self.token(&reference.name.token, ZERO, None)?;
        self.builder.add(CLOSE)
    }
}
