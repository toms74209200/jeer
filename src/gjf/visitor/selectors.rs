use super::super::builder::{Op, Unformatted};
use super::declarations::NODE;
use super::expressions::{self, Indexed, Link};
use super::{BREAK, CLOSE, FILL_SPACE, OPEN_PLUS_FOUR, Visitor, ZERO};
use crate::lexer::token::Token;
use crate::parser::grammar::Closing;
use crate::parser::selectors::{Index, Reference, Rest};
use crate::parser::syntax::{Element, Node};

pub(super) type Qualifier<'a, 'q> =
    &'q dyn Fn(&mut Visitor<'a>, &'a Node) -> Result<(), Unformatted>;

pub(super) enum Base<'a, 'q> {
    Name(&'a Token, Option<&'a Index>),
    Primary(Qualifier<'a, 'q>),
    Selected,
}

impl<'a> Visitor<'a> {
    pub(super) fn typed_selectors(
        &mut self,
        rest: &'a [Rest],
        node: &'a Node,
        base: &Base<'a, '_>,
    ) -> Result<(), Unformatted> {
        let trailing: Vec<&'a Index> = rest
            .iter()
            .rev()
            .map_while(|selector| match selector {
                Rest::Index(index) => Some(index),
                Rest::Reference(_) | Rest::Dotted(..) => None,
            })
            .collect();
        let before = &rest[..rest.len() - trailing.len()];
        let indices: Vec<&'a Index> = match (base, before) {
            (Base::Name(_, leading), []) => leading.iter().copied().collect(),
            (Base::Name(..), [_, ..]) | (Base::Primary(_) | Base::Selected, _) => Vec::new(),
        }
        .into_iter()
        .chain(trailing.iter().rev().copied())
        .collect();
        match rest {
            [before @ .., Rest::Reference(reference)] => {
                self.typed_reference(reference, node, &|visitor, qualifier| {
                    visitor.typed_selectors(before, qualifier, base)
                })
            }
            [] | [.., Rest::Index(_) | Rest::Dotted(..)] => {
                let (primary, visited) = indices.iter().rev().try_fold(
                    (node, Vec::new()),
                    |(access, visited), index| match access.children.as_slice() {
                        [
                            Element::Node(inner_base),
                            Element::Token(_),
                            Element::Node(inner),
                            Element::Token(_),
                        ] => Ok((
                            inner_base,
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
                )?;
                match (before, base, indices.as_slice()) {
                    ([], Base::Name(name, _), []) => {
                        self.sync(node)?;
                        self.token(name, ZERO, None)
                    }
                    ([], Base::Name(name, _), [_, ..]) => {
                        self.sync(node)?;
                        let (_, end) = self.span(node)?;
                        self.chain(
                            None,
                            vec![Link {
                                dot: None,
                                name,
                                call: None,
                                indices: visited,
                                end,
                            }],
                            name.start,
                        )
                    }
                    ([], Base::Primary(qualifier), []) => qualifier(self, node),
                    ([], Base::Primary(qualifier), [_, ..]) => {
                        self.sync(node)?;
                        self.builder.add(OPEN_PLUS_FOUR)?;
                        qualifier(self, primary)?;
                        self.builder.add(BREAK)?;
                        self.indices(&visited)?;
                        self.builder.add(CLOSE)
                    }
                    (_, Base::Selected, _) | ([_, ..], _, _) => self.scan(node),
                }
            }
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
