use super::super::builder::{Op, Unformatted};
use super::declarations::NODE;
use super::{BREAK, CLOSE, FILL_SPACE, OPEN_PLUS_FOUR, Visitor, ZERO};
use crate::parser::grammar::Closing;
use crate::parser::selectors::{Reference, Rest};
use crate::parser::syntax::Node;

pub(super) type Qualifier<'a, 'q> =
    &'q dyn Fn(&mut Visitor<'a>, &'a Node) -> Result<(), Unformatted>;

impl<'a> Visitor<'a> {
    pub(super) fn typed_selectors(
        &mut self,
        rest: &'a [Rest],
        node: &'a Node,
        base: Qualifier<'a, '_>,
    ) -> Result<(), Unformatted> {
        match rest {
            [] => base(self, node),
            [before @ .., Rest::Reference(reference)] => {
                self.typed_reference(reference, node, &|visitor, qualifier| {
                    visitor.typed_selectors(before, qualifier, base)
                })
            }
            [.., Rest::Index(_) | Rest::Dotted(..)] => self.scan(node),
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
