use crate::lexer;
use crate::lexer::token::{Punct, Token, TokenClass, TokenKind};
use crate::parser;
use crate::parser::syntax::{Element, Node, NodeKind};

const EXTENDS: &str = "class X extends ";

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Invalid;

#[derive(Debug, Clone, Copy)]
pub(super) enum Part {
    Module,
    Member,
    Type,
    Parameters,
}

fn extends_clause(node: &Node) -> Option<&Node> {
    match node.kind {
        NodeKind::ExtendsClause => Some(node),
        _ => node.children.iter().find_map(|element| match element {
            Element::Node(child) => extends_clause(child),
            Element::Token(_) => None,
        }),
    }
}

fn typed(part: &str) -> Result<(), Invalid> {
    let wrapper = format!("{EXTENDS}{part}\n{{}}");
    let unit = parser::parse(&wrapper).map_err(|_| Invalid)?;
    let significant = |token: &Token| matches!(token.kind.class(), TokenClass::Significant);
    let tree = Node::from(&unit);
    let next = extends_clause(&tree)
        .and_then(|clause| clause.tokens().into_iter().rfind(significant))
        .and_then(|last| {
            unit.tokens()
                .into_iter()
                .filter(significant)
                .find(|token| token.start >= last.end)
        });
    match next {
        Some(token) if token.start >= EXTENDS.len() + part.len() => Ok(()),
        _ => Err(Invalid),
    }
}

fn parameters(text: &str) -> Result<(), Invalid> {
    let replaced = text.replace("...", "[]");
    let tokens: Vec<Token> = lexer::scan(&replaced)
        .map_err(|_| Invalid)?
        .tokens
        .into_iter()
        .filter(|token| matches!(token.kind.class(), TokenClass::Significant))
        .collect();
    let parameter = |start: usize, end: usize, read: &[Token]| {
        typed(&replaced[start..end]).or_else(|Invalid| match read.last() {
            Some(name) if name.kind == TokenKind::Identifier => typed(&replaced[start..name.start]),
            _ => Err(Invalid),
        })
    };
    let (start, from) = tokens
        .iter()
        .enumerate()
        .filter(|(_, token)| token.kind == TokenKind::Punct(Punct::Comma))
        .fold((0, 0), |(start, from), (at, comma)| {
            match parameter(start, comma.start, &tokens[from..at]) {
                Ok(()) => (comma.end, at + 1),
                Err(Invalid) => (start, from),
            }
        });
    match tokens
        .iter()
        .any(|token| token.kind == TokenKind::Punct(Punct::At))
    {
        true => Err(Invalid),
        false => parameter(start, replaced.len(), &tokens[from..]),
    }
}

pub(super) fn read(part: Part, units: &[u16]) -> Result<(), Invalid> {
    let text = String::from_utf16(units).map_err(|_| Invalid)?;
    let names = || -> Result<Vec<TokenKind>, Invalid> {
        Ok(lexer::scan(&text)
            .map_err(|_| Invalid)?
            .tokens
            .iter()
            .filter(|token| matches!(token.kind.class(), TokenClass::Significant))
            .map(|token| token.kind)
            .collect())
    };
    match part {
        Part::Module => match names()?.split_first() {
            Some((TokenKind::Identifier, rest))
                if rest
                    .chunks(2)
                    .all(|pair| pair == [TokenKind::Punct(Punct::Dot), TokenKind::Identifier]) =>
            {
                Ok(())
            }
            _ => Err(Invalid),
        },
        Part::Member => match names()?.as_slice() {
            [TokenKind::Identifier] => Ok(()),
            _ => Err(Invalid),
        },
        Part::Type => typed(&text),
        Part::Parameters => parameters(&text),
    }
}

#[cfg(test)]
mod tests {
    use super::{Invalid, Part, read};

    #[test]
    fn when_read_with_each_part_then_returns_whether_javac_reads_it_to_its_end() {
        let cases = [
            (Part::Module, "a.b", Ok(())),
            (Part::Module, "a.yield", Ok(())),
            (Part::Module, "m", Ok(())),
            (Part::Module, "a.", Err(Invalid)),
            (Part::Module, "_", Err(Invalid)),
            (Part::Module, "a._", Err(Invalid)),
            (Part::Module, "a b", Err(Invalid)),
            (Part::Module, "#a(int", Err(Invalid)),
            (Part::Member, "a", Ok(())),
            (Part::Member, "record", Ok(())),
            (Part::Member, "1", Err(Invalid)),
            (Part::Member, "_", Err(Invalid)),
            (Part::Member, "this", Err(Invalid)),
            (Part::Member, "\\uD800", Err(Invalid)),
            (Part::Type, "A", Ok(())),
            (Part::Type, "int", Ok(())),
            (Part::Type, "void", Ok(())),
            (Part::Type, "A<int>", Ok(())),
            (Part::Type, "A<? super B>", Ok(())),
            (Part::Type, "A/**/", Ok(())),
            (Part::Type, "A<B>/**/", Ok(())),
            (Part::Type, "1", Err(Invalid)),
            (Part::Type, "var", Err(Invalid)),
            (Part::Type, "yield", Err(Invalid)),
            (Part::Type, "A.class", Err(Invalid)),
            (Part::Type, "A{", Err(Invalid)),
            (Part::Type, "A<{>", Err(Invalid)),
            (Part::Type, "A<B>implements/**/C", Err(Invalid)),
            (Part::Type, "A<B>/**/C", Err(Invalid)),
            (Part::Type, "A<B>>", Err(Invalid)),
            (Part::Type, "A/*", Err(Invalid)),
            (Part::Type, "A{}class/**/Y/**/extends/**/B", Err(Invalid)),
            (Part::Parameters, "int", Ok(())),
            (Part::Parameters, "void", Ok(())),
            (Part::Parameters, "int...", Ok(())),
            (Part::Parameters, "int[] b", Ok(())),
            (Part::Parameters, "int var", Ok(())),
            (Part::Parameters, "a.b c", Ok(())),
            (Part::Parameters, "int... b, C c", Ok(())),
            (Part::Parameters, "int..., int", Ok(())),
            (Part::Parameters, "A<B,C> d, int", Ok(())),
            (Part::Parameters, "A<B<C,D>>, int", Ok(())),
            (Part::Parameters, "A<B<C<D,E>>>, int", Ok(())),
            (Part::Parameters, "A<B<C,D>> e, int f", Ok(())),
            (Part::Parameters, "A/*,*/ b", Ok(())),
            (Part::Parameters, "A<B,C> d e", Err(Invalid)),
            (Part::Parameters, "int a b", Err(Invalid)),
            (Part::Parameters, "int b[]", Err(Invalid)),
            (Part::Parameters, "int _", Err(Invalid)),
            (Part::Parameters, "int this", Err(Invalid)),
            (Part::Parameters, "int.", Err(Invalid)),
            (Part::Parameters, "var", Err(Invalid)),
            (Part::Parameters, "int,", Err(Invalid)),
            (Part::Parameters, ",int", Err(Invalid)),
            (Part::Parameters, "1, int", Err(Invalid)),
            (Part::Parameters, "A/*", Err(Invalid)),
            (Part::Parameters, "java.lang.@B String", Err(Invalid)),
            (Part::Parameters, "B<@B C>", Err(Invalid)),
            (Part::Parameters, "int, @B int", Err(Invalid)),
            (
                Part::Parameters,
                "A{}class/**/Y/**/extends/**/B",
                Err(Invalid),
            ),
        ];
        for (part, text, expected) in cases {
            let units: Vec<u16> = text.encode_utf16().collect();

            let verdict = read(part, &units);

            assert_eq!(verdict, expected, "{part:?} {text:?}");
        }
    }

    #[test]
    fn when_read_with_a_lone_surrogate_then_returns_invalid() {
        let parts = [Part::Module, Part::Member, Part::Type, Part::Parameters];
        for part in parts {
            let verdict = read(part, &[0xD800]);

            assert_eq!(verdict, Err(Invalid), "{part:?}");
        }
    }
}
