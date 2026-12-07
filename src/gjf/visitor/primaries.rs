use super::super::builder::{Op, Unformatted};
use super::declarations::NODE;
use super::selectors::Base;
use super::{
    CLOSE, FILL_SPACE, OPEN_PLUS_FOUR, OPEN_ZERO, PLUS_FOUR, SPACE, SPACE_BREAK, Visitor, ZERO,
};
use crate::lexer::token::{Punct, TokenKind};
use crate::parser::creators::Created;
use crate::parser::names::Read;
use crate::parser::operators::Operand;
use crate::parser::selectors::{End, Head, Qualident, SuperSuffix};
use crate::parser::syntax::Node;

impl<'a> Visitor<'a> {
    pub(super) fn typed_operand(
        &mut self,
        operand: &'a Operand,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        match operand {
            Operand::Headed(head, rest) => match head.as_ref() {
                Head::This(keyword, None) => {
                    self.typed_selectors(rest, node, &Base::Name(&keyword.token, None))
                }
                Head::This(_, Some(_))
                | Head::Super(_, SuperSuffix::Call(_) | SuperSuffix::Select(..))
                | Head::Invocation { .. } => self.typed_selectors(rest, node, &Base::Selected),
                Head::Literal(_)
                | Head::Negative(..)
                | Head::Created(_)
                | Head::Switch(_)
                | Head::Super(_, SuperSuffix::Reference(_)) => self.typed_selectors(
                    rest,
                    node,
                    &Base::Primary(&|visitor, base| visitor.typed_head(head, base)),
                ),
            },
            Operand::Named(named) => {
                let base = match &named.read {
                    Read::Qualified(Qualident {
                        segments,
                        end: None,
                    }) if segments.is_empty() => Base::Name(&named.name.token, None),
                    Read::Qualified(Qualident {
                        segments,
                        end: Some(End::Index(index)),
                    }) if segments.is_empty() => Base::Name(&named.name.token, Some(index)),
                    Read::Referenced { fields } if fields.is_empty() => {
                        Base::Name(&named.name.token, None)
                    }
                    Read::Qualified(_)
                    | Read::Referenced { .. }
                    | Read::Typed { .. }
                    | Read::ClassLiteral { .. } => Base::Selected,
                };
                self.typed_selectors(&named.rest, node, &base)
            }
            Operand::Parenthesized(parenthesized, rest) => self.typed_selectors(
                rest,
                node,
                &Base::Primary(&|visitor, base| {
                    visitor.sync(base)?;
                    visitor.token(&parenthesized.open.token, ZERO, None)?;
                    for inner in base.children.iter().filter_map(NODE) {
                        visitor.typed_expression(&parenthesized.expression, inner)?;
                    }
                    visitor.token(&parenthesized.close.token, ZERO, None)
                }),
            ),
            Operand::Prefix(operator, operand) => {
                self.sync(node)?;
                self.token(&operator.token, ZERO, None)?;
                let signed = matches!(
                    operator.token.kind,
                    TokenKind::Punct(Punct::Minus | Punct::Plus)
                );
                let unary = match operand.as_ref() {
                    Operand::Prefix(..) => true,
                    Operand::Headed(head, rest) => {
                        rest.is_empty() && matches!(head.as_ref(), Head::Negative(..))
                    }
                    _ => false,
                };
                if signed && unary {
                    self.builder.add(SPACE)?;
                }
                for inner in node.children.iter().filter_map(NODE) {
                    self.typed_operand(operand, inner)?;
                }
                Ok(())
            }
            Operand::Postfix(operand, operator) => {
                self.sync(node)?;
                for inner in node.children.iter().filter_map(NODE) {
                    self.typed_operand(operand, inner)?;
                }
                self.token(&operator.token, ZERO, None)
            }
            Operand::Lambda(lambda, rest) if rest.is_empty() => self.typed_lambda(lambda, node),
            Operand::Cast(cast) => {
                self.sync(node)?;
                let parts: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.token(&cast.open.token, ZERO, None)?;
                if !cast.bounds.is_empty() {
                    self.builder.add(OPEN_PLUS_FOUR)?;
                }
                for ty in parts.iter().take(1) {
                    self.typed_type_or_void(cast.ty.as_ref(), ty)?;
                }
                for ((amp, bound), ty) in cast.bounds.iter().zip(parts.iter().skip(1)) {
                    self.builder.add(FILL_SPACE)?;
                    self.token(&amp.token, ZERO, None)?;
                    self.builder.add(SPACE)?;
                    self.typed_type_or_void(bound.as_ref(), ty)?;
                }
                if !cast.bounds.is_empty() {
                    self.builder.add(CLOSE)?;
                }
                self.token(&cast.close.token, ZERO, None)?;
                self.builder.add(SPACE_BREAK)?;
                for operand in parts.iter().skip(1 + cast.bounds.len()) {
                    self.typed_operand(&cast.operand, operand)?;
                }
                self.builder.add(CLOSE)
            }
            _ => self.scan(node),
        }
    }

    fn typed_head(&mut self, head: &'a Head, node: &'a Node) -> Result<(), Unformatted> {
        match head {
            Head::Literal(literal) => {
                self.sync(node)?;
                self.token(&literal.token, ZERO, None)
            }
            Head::Switch(switch) => {
                self.builder.add(Op::Sync(switch.keyword.token.start))?;
                for (selector, block) in node
                    .children
                    .iter()
                    .filter_map(NODE)
                    .zip(node.children.iter().filter_map(NODE).skip(1))
                    .take(1)
                {
                    self.typed_switch(switch, selector, block)?;
                }
                Ok(())
            }
            Head::Created(creator) => match &creator.created {
                Created::Class(instance) => {
                    self.sync(node)?;
                    let generic = creator.arguments.iter().count();
                    let parts: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
                    self.builder.add(OPEN_ZERO)?;
                    self.token(&creator.new.token, ZERO, None)?;
                    self.builder.add(SPACE)?;
                    for type_arguments in parts.iter().take(generic) {
                        self.type_argument_list(type_arguments, OPEN_PLUS_FOUR)?;
                    }
                    for (created, arguments) in parts
                        .iter()
                        .skip(generic)
                        .zip(parts.iter().skip(generic + 1))
                        .take(1)
                    {
                        if instance.body.is_some() {
                            self.do_not_hug(arguments);
                        }
                        self.scan(created)?;
                        self.arguments(arguments, PLUS_FOUR, ZERO)?;
                    }
                    self.builder.add(CLOSE)?;
                    for (body, body_node) in
                        instance.body.iter().zip(parts.iter().skip(generic + 2))
                    {
                        self.typed_class_body(body, body_node)?;
                    }
                    Ok(())
                }
                Created::Initialized {
                    first,
                    more,
                    initializer,
                    ..
                } => self.typed_initialized_array(&creator.new, (first, more), initializer, node),
                Created::Sized {
                    first, more, empty, ..
                } => self.typed_sized_array(&creator.new, (first, more), empty, node),
            },
            Head::Super(keyword, SuperSuffix::Reference(reference)) => {
                self.typed_reference(reference, node, &|visitor, base| {
                    visitor.sync(base)?;
                    visitor.token(&keyword.token, ZERO, None)
                })
            }
            Head::Negative(minus, literal) => {
                self.sync(node)?;
                self.token(&minus.token, ZERO, None)?;
                self.builder.add(Op::Token {
                    text: self.source[minus.token.end..literal.token.end].trim(),
                    comments_indent: ZERO,
                    trailing: None,
                })
            }
            _ => self.scan(node),
        }
    }
}
