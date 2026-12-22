use crate::gjf::walk::{Construct, Reader, Taken, Walk};
use crate::lexer;
use crate::lexer::token::{Punct, Token, TokenClass, TokenKind};
use crate::lexer::unicode_escapes::Translated;
use crate::parser;
use crate::parser::syntax::{Element, Node, NodeKind};

const EXTENDS: &str = "class X extends ";

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Invalid;

#[derive(Debug, Clone, Copy)]
pub(super) enum Part {
    Module,
    Member,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Typed {
    Type,
    Parameters,
}

struct Names<'a>(&'a Translated);

impl Reader for Names<'_> {
    type Found = String;

    fn read(&self, construct: Construct) -> Vec<String> {
        match construct {
            Construct::Name(name) => vec![self.0.decoded(name.token.start, name.token.end)],
            Construct::CompilationUnit(_)
            | Construct::Module(_)
            | Construct::Member(_)
            | Construct::EmptyItem(_)
            | Construct::Annotation(_)
            | Construct::TypeDeclaration(_)
            | Construct::EnumConstant(_)
            | Construct::Anonymous(_)
            | Construct::Statements(_)
            | Construct::Lambda(_) => Vec::new(),
        }
    }

    fn take(&self, taken: Taken) -> Vec<String> {
        taken.walk(self)
    }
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

fn typed(part: &str) -> Result<Vec<String>, Invalid> {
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
        Some(token) if token.start >= EXTENDS.len() + part.len() => {
            Ok(unit.unit.walk(&Names(&unit.text)))
        }
        _ => Err(Invalid),
    }
}

fn parameters(text: &str) -> Result<Vec<String>, Invalid> {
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
    let (start, from, names) = tokens
        .iter()
        .enumerate()
        .filter(|(_, token)| token.kind == TokenKind::Punct(Punct::Comma))
        .fold(
            (0, 0, Vec::new()),
            |(start, from, names), (at, comma)| match parameter(
                start,
                comma.start,
                &tokens[from..at],
            ) {
                Ok(read) => (
                    comma.end,
                    at + 1,
                    names.into_iter().chain(read).collect::<Vec<String>>(),
                ),
                Err(Invalid) => (start, from, names),
            },
        );
    match tokens
        .iter()
        .any(|token| token.kind == TokenKind::Punct(Punct::At))
    {
        true => Err(Invalid),
        false => parameter(start, replaced.len(), &tokens[from..])
            .map(|last| names.into_iter().chain(last).collect()),
    }
}

pub(super) fn names(typed_part: Typed, units: &[u16]) -> Result<Vec<String>, Invalid> {
    let text = String::from_utf16(units).map_err(|_| Invalid)?;
    match typed_part {
        Typed::Type => typed(&text),
        Typed::Parameters => parameters(&text),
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
    }
}

#[cfg(test)]
mod tests {
    use super::{Invalid, Part, Typed, names, read};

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
        ];
        for (part, text, expected) in cases {
            let units: Vec<u16> = text.encode_utf16().collect();

            let verdict = read(part, &units);

            assert_eq!(verdict, expected, "{part:?} {text:?}");
        }
    }

    #[test]
    fn when_names_with_each_typed_part_then_returns_the_names_of_its_types() {
        let cases = [
            (Typed::Type, "A", Ok(vec!["A"])),
            (Typed::Type, "int", Ok(vec![])),
            (Typed::Type, "void", Ok(vec![])),
            (Typed::Type, "A<int>", Ok(vec!["A"])),
            (Typed::Type, "A<? super B>", Ok(vec!["A", "B"])),
            (Typed::Type, "A/**/", Ok(vec!["A"])),
            (Typed::Type, "A<B>/**/", Ok(vec!["A", "B"])),
            (Typed::Type, "1", Err(Invalid)),
            (Typed::Type, "var", Err(Invalid)),
            (Typed::Type, "yield", Err(Invalid)),
            (Typed::Type, "A.class", Err(Invalid)),
            (Typed::Type, "A{", Err(Invalid)),
            (Typed::Type, "A<{>", Err(Invalid)),
            (Typed::Type, "A<B>implements/**/C", Err(Invalid)),
            (Typed::Type, "A<B>/**/C", Err(Invalid)),
            (Typed::Type, "A<B>>", Err(Invalid)),
            (Typed::Type, "A/*", Err(Invalid)),
            (Typed::Type, "A{}class/**/Y/**/extends/**/B", Err(Invalid)),
            (Typed::Parameters, "int", Ok(vec![])),
            (Typed::Parameters, "void", Ok(vec![])),
            (Typed::Parameters, "int...", Ok(vec![])),
            (Typed::Parameters, "int[] b", Ok(vec![])),
            (Typed::Parameters, "int var", Ok(vec![])),
            (Typed::Parameters, "a.b c", Ok(vec!["a"])),
            (Typed::Parameters, "int... b, C c", Ok(vec!["C"])),
            (Typed::Parameters, "int..., int", Ok(vec![])),
            (Typed::Parameters, "A<B,C> d, int", Ok(vec!["A", "B", "C"])),
            (
                Typed::Parameters,
                "A<B<C,D>>, int",
                Ok(vec!["A", "B", "C", "D"]),
            ),
            (
                Typed::Parameters,
                "A<B<C<D,E>>>, int",
                Ok(vec!["A", "B", "C", "D", "E"]),
            ),
            (
                Typed::Parameters,
                "A<B<C,D>> e, int f",
                Ok(vec!["A", "B", "C", "D"]),
            ),
            (Typed::Parameters, "A/*,*/ b", Ok(vec!["A"])),
            (Typed::Parameters, "A<B,C> d e", Err(Invalid)),
            (Typed::Parameters, "int a b", Err(Invalid)),
            (Typed::Parameters, "int b[]", Err(Invalid)),
            (Typed::Parameters, "int _", Err(Invalid)),
            (Typed::Parameters, "int this", Err(Invalid)),
            (Typed::Parameters, "int.", Err(Invalid)),
            (Typed::Parameters, "var", Err(Invalid)),
            (Typed::Parameters, "int,", Err(Invalid)),
            (Typed::Parameters, ",int", Err(Invalid)),
            (Typed::Parameters, "1, int", Err(Invalid)),
            (Typed::Parameters, "A/*", Err(Invalid)),
            (Typed::Parameters, "java.lang.@B String", Err(Invalid)),
            (Typed::Parameters, "B<@B C>", Err(Invalid)),
            (Typed::Parameters, "int, @B int", Err(Invalid)),
            (
                Typed::Parameters,
                "A{}class/**/Y/**/extends/**/B",
                Err(Invalid),
            ),
            (
                Typed::Type,
                "A<@B(c + d) E>",
                Ok(vec!["A", "B", "c", "d", "E"]),
            ),
            (Typed::Type, "a.b.C", Ok(vec!["a"])),
            (Typed::Type, "\\u0042", Ok(vec!["B"])),
            (Typed::Parameters, "A B, C D", Ok(vec!["A", "C"])),
        ];
        for (part, text, expected) in cases {
            let units: Vec<u16> = text.encode_utf16().collect();

            let read = names(part, &units);

            assert_eq!(
                read,
                expected
                    .map(|names: Vec<&str>| names.iter().map(|name| name.to_string()).collect()),
                "{part:?} {text:?}"
            );
        }
    }

    #[test]
    fn when_read_with_a_lone_surrogate_then_returns_invalid() {
        let parts = [Part::Module, Part::Member];
        for part in parts {
            let verdict = read(part, &[0xD800]);

            assert_eq!(verdict, Err(Invalid), "{part:?}");
        }
    }

    #[test]
    fn when_names_with_a_lone_surrogate_then_returns_invalid() {
        let parts = [Typed::Type, Typed::Parameters];
        for part in parts {
            let read = names(part, &[0xD800]);

            assert_eq!(read, Err(Invalid), "{part:?}");
        }
    }
}
