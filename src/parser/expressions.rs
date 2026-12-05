use super::{Expected, Parsed, Parser};
use crate::lexer::token::{Punct, TokenKind};
use crate::parser::syntax::{Element, Node, NodeKind};

impl Parser<'_> {
    pub(super) fn annotation_end(&self, at: usize) -> usize {
        match self.kind(at + 1) {
            TokenKind::Punct(Punct::Dot) => self.annotation_end(at + 2),
            TokenKind::Punct(Punct::LParen) => self
                .scan
                .closing
                .get(self.pos + at + 1)
                .copied()
                .flatten()
                .map_or(self.scan.significant.len() - self.pos, |close| {
                    close - self.pos
                }),
            _ => at,
        }
    }

    pub(super) fn arguments(&mut self) -> Parsed {
        let mut children = Vec::new();
        self.expect(Expected::LParen, &mut children)?;
        match self.kind(0) {
            TokenKind::Punct(Punct::RParen) => {}
            _ => loop {
                children.push(self.expression()?);
                match self.kind(0) {
                    TokenKind::Punct(Punct::Comma) => self.bump(&mut children),
                    _ => break,
                }
            },
        }
        self.expect(Expected::RParen, &mut children)?;
        Ok(Element::Node(Node {
            kind: NodeKind::Arguments,
            children,
        }))
    }
}
