use super::selectors::REST;
use super::{Expected, ParseError, Parsed, Parser};
use crate::lexer::token::{Keyword, Punct, TokenKind};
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

    pub(super) fn primary(&mut self) -> Result<Node, ParseError> {
        let mut children = Vec::new();
        let base = match self.kind(0) {
            TokenKind::Keyword(Keyword::Switch) => {
                self.bump(&mut children);
                self.expect(Expected::LParen, &mut children)?;
                children.push(self.expression()?);
                self.expect(Expected::RParen, &mut children)?;
                children.push(self.switch_block(Self::expression_rule)?);
                Node {
                    kind: NodeKind::SwitchExpr,
                    children,
                }
            }
            TokenKind::Keyword(Keyword::Underscore) => {
                return self.fail("underscore not allowed here");
            }
            TokenKind::Keyword(Keyword::Assert) => return self.fail(super::ASSERT_KEYWORD),
            TokenKind::Keyword(Keyword::Enum) => return self.fail(super::ENUM_KEYWORD),
            _ => return self.fail("illegal start of expression"),
        };
        self.select(base, REST)
    }
}
