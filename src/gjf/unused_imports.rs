mod doc_comment_parser;
mod reference_parser;
mod references;
mod unicode_identifier_table;

use std::borrow::Cow;
use std::cell::LazyCell;
use std::collections::{HashMap, HashSet};

use super::escapes;
use super::visitor::declarations::{
    member_start, module_start, type_declaration_start, unit_start, unmodified_start,
};
use super::visitor::types::annotated_start;
use super::walk::{Construct, Reader, Taken, Walk};
use crate::lexer::token::{Token, TokenClass, TokenKind};
use crate::lexer::unicode_escapes::Translated;
use crate::parser::compilation_unit::Item;
use crate::parser::declarations::Member;
use crate::parser::grammar::Lexeme;
use crate::parser::units::{Import, ImportTail};
use crate::parser::{self, Unit};
use crate::pipeline::{Position, Rejection};
use doc_comment_parser::{Found, Thrown, traditional};
use references::references;

enum Imported<'a> {
    OnDemand,
    Single(Cow<'a, str>),
}

enum Name<'a> {
    Written { text: &'a str, start: usize },
    Decoded(String),
}

enum Comment {
    Javadoc(String),
    Markdown(Vec<String>),
}

struct Used<'a> {
    text: &'a str,
    decoded: &'a Translated,
    tokens: &'a [Token],
}

impl<'a> Used<'a> {
    fn comment(&self, start: &Token) -> Option<Comment> {
        let before = self
            .tokens
            .partition_point(|token| token.start < start.start);
        let trivia: Vec<&Token> = self.tokens[..before]
            .iter()
            .rev()
            .take_while(|token| matches!(token.kind.class(), TokenClass::Trivia))
            .filter(|token| token.kind != TokenKind::Whitespace)
            .collect();
        let previous =
            std::iter::once(None).chain(trivia.iter().rev().map(|token| Some(token.kind)));
        let (doc, markdown) = trivia.iter().rev().zip(previous).fold(
            (None, None),
            |(doc, markdown): (Option<Comment>, Option<Vec<String>>), (token, previous)| {
                let decoded = self.decoded.decoded(token.start, token.end);
                match (token.kind, decoded.strip_prefix("///"), previous) {
                    (TokenKind::Newline, _, Some(TokenKind::Newline)) => {
                        (markdown.map(Comment::Markdown).or(doc), None)
                    }
                    (TokenKind::LineComment, Some(line), _) => (
                        doc,
                        Some([markdown.unwrap_or_default(), vec![line.to_owned()]].concat()),
                    ),
                    (TokenKind::Newline, _, _) => (doc, markdown),
                    _ if decoded.starts_with("/**") => (Some(Comment::Javadoc(decoded)), None),
                    _ => (markdown.map(Comment::Markdown).or(doc), None),
                }
            },
        );
        markdown.map(Comment::Markdown).or(doc)
    }

    fn documented(
        &self,
        comment: Option<Comment>,
        found: Vec<Result<Name<'a>, Thrown>>,
    ) -> Vec<Result<Name<'a>, Thrown>> {
        let names = match comment {
            None => Ok(Vec::new()),
            Some(Comment::Javadoc(content)) => {
                Ok(traditional::parse(&content).into_iter().flatten().collect())
            }
            Some(Comment::Markdown(lines)) => {
                doc_comment_parser::parse(&lines.iter().map(String::as_str).collect::<Vec<&str>>())
                    .and_then(|found| {
                        found
                            .into_iter()
                            .map(|found| match found? {
                                Found::Reference(signature) => Ok(signature.into_iter().collect()),
                                Found::Markdown(markdown) => references(&markdown),
                            })
                            .collect::<Result<Vec<Vec<String>>, Thrown>>()
                    })
                    .map(|names| names.into_iter().flatten().collect())
            }
        };
        let mut found = found;
        match names {
            Ok(names) => found.extend(names.into_iter().map(Name::Decoded).map(Ok)),
            Err(thrown) => found.push(Err(thrown)),
        }
        found
    }
}

impl<'a> Reader for Used<'a> {
    type Found = Result<Name<'a>, Thrown>;

    fn read(
        &self,
        construct: Construct,
        found: Vec<Result<Name<'a>, Thrown>>,
    ) -> Vec<Result<Name<'a>, Thrown>> {
        match construct {
            Construct::Name(name) => {
                let mut found = found;
                found.push(Ok(Name::Written {
                    text: &self.text[name.token.start..name.token.end],
                    start: name.token.start,
                }));
                found
            }
            Construct::CompilationUnit(unit) => {
                match (&unit.package, unit.items.as_slice(), unit_start(unit)) {
                    (None, [Item::Import { .. }, .., Item::Module(_)], _) => found,
                    (Some(_), _, Some(start)) | (None, [Item::Import { .. }, ..], Some(start)) => {
                        self.documented(self.comment(start), found)
                    }
                    (_, _, _) => found,
                }
            }
            Construct::Module(module) => self.documented(self.comment(module_start(module)), found),
            Construct::TopLevelType {
                semicolon: Some(semicolon),
                ..
            } => self.documented(self.comment(&semicolon.token), found),
            Construct::TopLevelType {
                semicolon: None,
                declaration,
            }
            | Construct::TypeDeclaration(declaration) => {
                self.documented(self.comment(type_declaration_start(declaration)), found)
            }
            Construct::EnumConstant(constant) => self.documented(
                self.comment(annotated_start(&constant.annotations, &constant.name)),
                found,
            ),
            Construct::TopLevelMember { semicolon, member } => {
                let start = semicolon.map_or(member_start(member), |semicolon| &semicolon.token);
                let comment = self
                    .comment(start)
                    .or_else(|| self.comment(unmodified_start(member)));
                self.documented(comment, found)
            }
            Construct::Member(
                member @ (Member::Field(_) | Member::Method(_) | Member::Compact { .. }),
            ) => self.documented(self.comment(member_start(member)), found),
            Construct::Member(Member::Empty(_) | Member::Type(_) | Member::Initializer { .. })
            | Construct::EmptyItem(_)
            | Construct::Annotation(_)
            | Construct::Anonymous(_)
            | Construct::Statements(_)
            | Construct::Lambda(_) => found,
        }
    }

    fn take(
        &self,
        taken: Taken,
        found: Vec<Result<Name<'a>, Thrown>>,
    ) -> Vec<Result<Name<'a>, Thrown>> {
        taken.walk(self, found)
    }
}

pub fn remove(text: &str) -> Result<String, Rejection> {
    let unit = parser::parse(text).map_err(Rejection::from)?;
    kept(text, &unit, &unit.tokens())
}

pub fn kept(text: &str, unit: &Unit, tokens: &[Token]) -> Result<String, Rejection> {
    let names = unit.unit.walk(
        &Used {
            text,
            decoded: &unit.text,
            tokens,
        },
        Vec::new(),
    );
    let used = names
        .iter()
        .map(|found| match found {
            Ok(name @ Name::Written { text, .. }) => Ok((*text, name)),
            Ok(name @ Name::Decoded(text)) => Ok((text.as_str(), name)),
            Err(thrown) => Err(thrown),
        })
        .collect::<Result<HashMap<&str, &Name>, &Thrown>>()
        .map_err(|thrown| Rejection {
            position: Position::Placed(None),
            message: match thrown {
                Thrown::OutOfBounds { begin, length } => {
                    format!("Range [{begin}, {length}) out of bounds for length {length} (...)")
                }
                Thrown::Endless => {
                    "javac's doc comment parser does not terminate on this list marker".to_owned()
                }
                Thrown::NullDescription => {
                    r#"Cannot invoke "java.util.List.stream()" because "trees" is null (...)"#
                        .to_owned()
                }
                Thrown::NullNode => {
                    r#"Cannot invoke "jdk.internal.org.commonmark.node.Node.getSourceSpans()" because "node" is null (...)"#
                        .to_owned()
                }
                Thrown::NoSourceSpan => "java.util.NoSuchElementException (...)".to_owned(),
            },
        })?;
    let held = |lexeme: &Lexeme| {
        escapes::name(
            &text[lexeme.token.start..lexeme.token.end],
            lexeme.token.start,
            &unit.text,
        )
    };
    let rewritten = LazyCell::new(|| -> HashSet<String> {
        used.values()
            .map(|name| match name {
                Name::Written { text, start } => escapes::name(text, *start, &unit.text),
                Name::Decoded(text) => escapes::visible(text),
            })
            .filter_map(|name| match name {
                Cow::Owned(name) => Some(name),
                Cow::Borrowed(_) => None,
            })
            .collect()
    });
    let package = unit.unit.package.as_ref().map(|package| {
        std::iter::once(&package.body.name.first)
            .chain(package.body.name.rest.iter().map(|(_, part)| part))
            .map(held)
            .collect::<Vec<Cow<str>>>()
    });
    let removals = unit.unit.items.iter().filter_map(|item| match item {
        Item::Import { keyword, body } => match body.as_ref() {
            Import::Module { .. } => None,
            Import::Type {
                first,
                tail,
                semicolon,
                ..
            } => {
                let (qualifier, imported) = match tail {
                    ImportTail::Star(_) => (vec![first], Imported::OnDemand),
                    ImportTail::Names { name, more, star } => {
                        let (qualifier, last) = more
                            .iter()
                            .fold((vec![first], name), |(qualifier, last), (_, part)| {
                                ([qualifier, vec![last]].concat(), part)
                            });
                        match star {
                            Some(_) => ([qualifier, vec![last]].concat(), Imported::OnDemand),
                            None => (qualifier, Imported::Single(held(last))),
                        }
                    }
                };
                let unused = match imported {
                    _ if qualifier.iter().copied().map(held).eq(["java", "lang"]) => true,
                    _ if package.as_ref().is_some_and(|package| {
                        qualifier
                            .iter()
                            .copied()
                            .map(held)
                            .eq(package.iter().map(|part| &**part))
                    }) =>
                    {
                        true
                    }
                    Imported::OnDemand => false,
                    Imported::Single(simple) => {
                        !used.contains_key(&*simple) && !rewritten.contains(&*simple)
                    }
                };
                let stop = semicolon.token.end;
                let stop = text[stop..]
                    .find(|c| c != ' ')
                    .map_or(stop, |skip| stop + skip);
                let stop = match text[stop..].starts_with('\n') && stop + 1 < text.len() {
                    true => stop + 1,
                    false => stop,
                };
                unused.then_some((keyword.token.start, stop))
            }
        },
        Item::Empty(_) | Item::Module(_) | Item::Declaration(_) | Item::Member(_) => None,
    });
    let (position, kept) = removals.fold(
        (0, String::with_capacity(text.len())),
        |(position, kept), (start, stop)| (stop, kept + &text[position..start]),
    );
    Ok(kept + &text[position..])
}

#[cfg(test)]
mod tests {
    use super::{Name, Used, Walk, remove};
    use crate::parser::compilation_unit::Item;
    use crate::parser::declarations::{Initializer, Member};
    use crate::parser::lambdas::{Enclosed, Explicit, Implicit, Lambda, Parameters};
    use crate::parser::operators::{Operand, Operation};
    use crate::parser::type_declarations::Form;
    use crate::pipeline::{Position, Rejection};
    use std::collections::BTreeSet;

    #[test]
    fn when_walk_with_each_named_shape_then_returns_the_first_identifier_of_each_name() {
        let cases: [(&str, &[&str]); 23] = [
            (
                "sealed class C extends D implements E permits F, G.H { I i; }",
                &["D", "E", "F", "G", "I"],
            ),
            ("sealed interface C extends D permits E.F {}", &["D", "E"]),
            ("@P(v = Q.R) package a.b;", &["P", "Q", "a", "v"]),
            (
                "@P module m.n { requires a.b; exports c.d to e.f, g; uses h.I; provides j.K with l.M, N; }",
                &["N", "P", "a", "c", "e", "g", "h", "j", "l", "m"],
            ),
            ("class C { Object o = x.y(z); }", &["Object", "x", "z"]),
            ("class C { Object o = @A a.B::m; }", &["A", "Object", "a"]),
            (
                "class C { Object o = @A a.B.super::m; }",
                &["A", "Object", "a"],
            ),
            ("class C { Object o = @A f().g::m; }", &["A", "Object", "f"]),
            ("class C { Object o = @A a::m::n; }", &["A", "Object", "a"]),
            (
                "class C { Object o = new D<E>() {}; }",
                &["D", "E", "Object"],
            ),
            ("class C { void f() { a.@A B.c(); } }", &["A", "a"]),
            ("class C { void f(@A D this) {} }", &["A", "D"]),
            ("class C { C(@A D.E E.this) {} }", &["A", "D", "E"]),
            ("class C { C(D<E> F.G.H.this) {} }", &["D", "E", "F"]),
            ("class C { void f(D[].@A F E.this) {} }", &["A", "D", "E"]),
            ("enum C { D }", &["C"]),
            (
                "enum C implements I { @A D(x) { E e; }, F; G g; }",
                &["A", "C", "E", "G", "I", "x"],
            ),
            ("enum C { D { enum E { F } } }", &["C", "E"]),
            ("enum C {}", &[]),
            ("enum C { ; D d; enum E { ; } }", &["D"]),
            ("class C {\n  /// {@link \\u0042}\n  void f() {}\n}", &["B"]),
            (
                "class C {\n  /** {@link \\u0042} */\n  void f() {}\n}",
                &["B"],
            ),
            (
                "class C {\n  /** {@link \\\\u0042} */\n  void f() {}\n}",
                &[],
            ),
        ];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).expect("the source parses");
            let tokens = unit.tokens();

            let names = unit
                .unit
                .walk(
                    &Used {
                        text: source,
                        decoded: &unit.text,
                        tokens: &tokens,
                    },
                    Vec::new(),
                )
                .into_iter()
                .map(|name| {
                    name.map(|name| match name {
                        Name::Written { text, .. } => text.to_owned(),
                        Name::Decoded(text) => text,
                    })
                })
                .collect::<Result<Vec<String>, _>>()
                .map(|mut names| {
                    names.sort();
                    names
                });

            assert_eq!(
                names,
                Ok(expected.iter().map(|&name| name.to_owned()).collect()),
                "{source}"
            );
        }
    }

    #[test]
    fn when_walk_with_each_nested_shape_then_returns_the_names_the_oracle_keeps_an_import_of() {
        let cases: [(&str, &[&str]); 49] = [
            (
                "class C { void f() { x = a instanceof int.s<D>(B b); } }",
                &["B", "D", "a", "x"],
            ),
            ("class C<T extends D & E> {}", &["D", "E"]),
            ("record C(int.x @A [] a) {}", &["A"]),
            (
                "class C { void f() { x = @A b.class[d]::m; } }",
                &["A", "b", "d", "x"],
            ),
            (
                "class C { Object o = a instanceof B<T>[]::m ? d : e = g; }",
                &["B", "Object", "T", "a", "d", "e", "g"],
            ),
            ("class C { C(D d) { (d).super(g); } }", &["D", "d", "g"]),
            ("class C { Object o = a.B.this; }", &["Object", "a"]),
            ("class C { Object o = int @A []::new; }", &["A", "Object"]),
            (
                "class C { Object o = a().new B<>(c); }",
                &["B", "Object", "a", "c"],
            ),
            (
                "class C { Object o = new D @A [e] @B []; }",
                &["A", "B", "D", "Object", "e"],
            ),
            ("class C { void f() { for (a(), b();;) {} } }", &["a", "b"]),
            (
                "class C { void f() { x = @A int.class[d]::m; } }",
                &["A", "d", "x"],
            ),
            (
                "class C { void f() { try {} catch (E e @A []) {} } }",
                &["A", "E"],
            ),
            (
                "class C { Object o = a instanceof B<T>[]::m instanceof D; }",
                &["B", "D", "Object", "T", "a"],
            ),
            (
                "class C { void f() { switch (a) { case R(_) -> {} default -> {} } } }",
                &["R", "a"],
            ),
            ("record C(@A int a) {}", &["A"]),
            ("@P({Q.R, S.T}) class C {}", &["P", "Q", "S"]),
            ("record C(int @A ... a) {}", &["A"]),
            ("record C<T extends D>() {}", &["D"]),
            ("interface C<T extends D> {}", &["D"]),
            ("class C { Object o = \"s\"[b]; }", &["Object", "b"]),
            ("class C { Object o = B::<D>e; }", &["B", "D", "Object"]),
            ("class C { C() { <D>this(b); } }", &["D", "b"]),
            ("record R() { <T extends D> R {} }", &["D"]),
            ("class C { void f(int a @A []) {} }", &["A"]),
            ("class C { Object o = (D d) -> 1; }", &["D", "Object"]),
            ("class C { Object o = new D[] {e}; }", &["D", "Object", "e"]),
            ("class C { void f(int.@A x<D> a) {} }", &["A", "D"]),
            (
                "class C { Object o = B<D>.E<F>::new; }",
                &["B", "D", "F", "Object"],
            ),
            (
                "class C { Object o = @A \"s\".c(d)::m; }",
                &["A", "Object", "d"],
            ),
            ("class C { void f() { while (a) b(); } }", &["a", "b"]),
            ("class C { Object o = void.class.d(e); }", &["Object", "e"]),
            (
                "class C { Object o = new D() { E e; }; }",
                &["D", "E", "Object"],
            ),
            ("class C { void f() { try (B<D>.g) {} } }", &["B", "D"]),
            ("class C { void f() { x = b -> {}[e]; } }", &["e", "x"]),
            (
                "class C { Object o = b<D>.E @A [] []::e; }",
                &["A", "D", "Object", "b"],
            ),
            (
                "class C { void f() { x = @A b::m[c]::n; } }",
                &["A", "b", "c", "x"],
            ),
            (
                "class C { Object o = a instanceof B[]<T>; }",
                &["B", "Object", "T", "a"],
            ),
            ("class C { <T extends @A void> void f() {} }", &["A"]),
            (
                "class C { Object o = (int.@A x<D> a) -> 1; }",
                &["A", "D", "Object"],
            ),
            (
                "class C { void f() { for (@A int a : b) {} } }",
                &["A", "b"],
            ),
            (
                "class C { void f() { x = @A b -> {}[c]::m; } }",
                &["A", "c", "x"],
            ),
            (
                "class C { Object o = a instanceof B<T>[]::m[p]; }",
                &["B", "Object", "T", "a", "p"],
            ),
            (
                "class C { Object o = a instanceof R(int.@A x<D> b); }",
                &["A", "D", "Object", "R", "a"],
            ),
            (
                "class C { void f() { x = @A b -> { return d; }::m; } }",
                &["A", "d", "x"],
            ),
            (
                "class C { void f() { x = a instanceof B<T>[]::m = d; } }",
                &["B", "T", "a", "d", "x"],
            ),
            (
                "class C { void f() { x = a instanceof R(int.s<D>(B b)); } }",
                &["B", "D", "R", "a", "x"],
            ),
            (
                "class C { void f() { switch (a) { case b: default: c(); } } }",
                &["a", "b", "c"],
            ),
            (
                "class C { void f() { switch (a) { case null, default -> {} } } }",
                &["a"],
            ),
        ];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).expect("the source parses");
            let tokens = unit.tokens();

            let names = unit
                .unit
                .walk(
                    &Used {
                        text: source,
                        decoded: &unit.text,
                        tokens: &tokens,
                    },
                    Vec::new(),
                )
                .into_iter()
                .map(|name| {
                    name.map(|name| match name {
                        Name::Written { text, .. } => text.to_owned(),
                        Name::Decoded(text) => text,
                    })
                })
                .collect::<Result<BTreeSet<String>, _>>();

            assert_eq!(
                names,
                Ok(expected.iter().map(|&name| name.to_owned()).collect()),
                "{source}"
            );
        }
    }

    #[test]
    fn when_walk_with_a_declaration_of_the_type_var_then_returns_the_names_the_oracle_keeps_an_import_of()
     {
        let cases: [(&str, &[&str]); 29] = [
            ("class C { void f() { var x = b; } }", &["b"]),
            ("class C { void f() { \\u0076ar x = b; } }", &["b"]),
            (
                "class C { void f() { final @A var x @N [] = b; } }",
                &["A", "b"],
            ),
            ("class C { void f() { var @N(D.e) [] x = b; } }", &["b"]),
            ("class C { void f() { var [] x @N [] = b; } }", &["b"]),
            ("class C { void f() { var x; } }", &[]),
            ("class C { void f() { var x = var(b); } }", &["b", "var"]),
            ("class C { void f() { var<B> x = b; } }", &["B", "b", "var"]),
            (
                "class C { void f() { var.@N B x = b; } }",
                &["N", "b", "var"],
            ),
            (
                "class C { void f() { int @N [] x = b, y @M [] = c; } }",
                &["M", "N", "b", "c"],
            ),
            (
                "class C { void f() { for (var @N [] x = b; ; ) {} } }",
                &["b"],
            ),
            ("class C { void f() { for (var x @N [] : b) {} } }", &["b"]),
            (
                "class C { void f() { for (int x @N [] : b) {} } }",
                &["N", "b"],
            ),
            ("class C { void f() { try (var @N [] x = b) {} } }", &["b"]),
            (
                "class C { void f() { switch (a) { case R(@A var x) -> {} } } }",
                &["A", "R", "a"],
            ),
            (
                "class C { void f() { switch (a) { case R(var<B>.@N D x) -> {} } } }",
                &["R", "a"],
            ),
            (
                "class C { void f() { switch (a) { case R(var<B>(D x)) -> {} } } }",
                &["D", "R", "a"],
            ),
            (
                "class C { void f() { switch (a) { case R(a.@N var x) -> {} } } }",
                &["N", "R", "a"],
            ),
            (
                "class C { void f() { switch (a) { case var @N [] x -> {} } } }",
                &["a"],
            ),
            (
                "class C { void f() { x = a instanceof var @N [] y; } }",
                &["N", "a", "var", "x"],
            ),
            (
                "class C { Object o = (@A var x, final var y) -> 1; }",
                &["A", "Object"],
            ),
            (
                "class C { Object o = (var @N [] x) -> 1; }",
                &["N", "Object", "var"],
            ),
            (
                "class C { Object o = (var x @N []) -> 1; }",
                &["N", "Object", "var"],
            ),
            (
                "class C { Object o = (var @N ... x) -> 1; }",
                &["N", "Object", "var"],
            ),
            ("class C { @A var @N [] x @M [] = b; }", &["A", "b"]),
            ("class C { var @N [] x; }", &[]),
            ("class C { var<B> @N [] x = b; }", &["B", "N", "b", "var"]),
            ("class C { void f(var @N [] x) {} }", &["N", "var"]),
            ("var @N [] x = b;", &["b"]),
        ];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).expect("the source parses");
            let tokens = unit.tokens();

            let names = unit
                .unit
                .walk(
                    &Used {
                        text: source,
                        decoded: &unit.text,
                        tokens: &tokens,
                    },
                    Vec::new(),
                )
                .into_iter()
                .map(|name| {
                    name.map(|name| match name {
                        Name::Written { text, .. } => text.to_owned(),
                        Name::Decoded(text) => text,
                    })
                })
                .collect::<Result<BTreeSet<String>, _>>();

            assert_eq!(
                names,
                Ok(expected.iter().map(|&name| name.to_owned()).collect()),
                "{source}"
            );
        }
    }

    #[test]
    fn when_remove_with_each_import_shape_then_returns_the_source_without_the_unused_ones() {
        let cases = [
            (
                "import a.B;\nimport a.C;\nclass A { C c; }\n",
                Some("import a.C;\nclass A { C c; }\n"),
            ),
            (
                "import java.lang.String;\nclass A { String s; }\n",
                Some("class A { String s; }\n"),
            ),
            (
                "package a;\nimport a.B;\nimport b.C;\nclass A { B b; C c; }\n",
                Some("package a;\nimport b.C;\nclass A { B b; C c; }\n"),
            ),
            (
                "package a.b;\nimport a.b.C;\nimport a.b.c.D;\nclass A { C c; D d; }\n",
                Some("package a.b;\nimport a.b.c.D;\nclass A { C c; D d; }\n"),
            ),
            (
                "import a.*;\nclass A {}\n",
                Some("import a.*;\nclass A {}\n"),
            ),
            ("import java.lang.*;\nclass A {}\n", Some("class A {}\n")),
            (
                "import static a.B.*;\nclass A {}\n",
                Some("import static a.B.*;\nclass A {}\n"),
            ),
            ("import static a.B.c;\nclass A {}\n", Some("class A {}\n")),
            (
                "import static a.B.c;\nclass A { int x = c(); }\n",
                Some("import static a.B.c;\nclass A { int x = c(); }\n"),
            ),
            (
                "import module java.base;\nclass A {}\n",
                Some("import module java.base;\nclass A {}\n"),
            ),
            (
                "import a.B;\nimport a.C;\nimport a.D;\nimport a.E;\nrecord A(int b @B [] @E [], int c @D []) {}\n",
                Some(
                    "import a.B;\nimport a.D;\nimport a.E;\nrecord A(int b @B [] @E [], int c @D []) {}\n",
                ),
            ),
            ("import a.B;   \nclass A {}\n", Some("class A {}\n")),
            ("import a.B;\n", Some("\n")),
            ("", Some("")),
            ("// c\n", Some("// c\n")),
            ("@A", Some("@A")),
            ("@A\n", Some("@A\n")),
            ("@A(b = 1)", Some("@A(b = 1)")),
            ("@A @B", Some("@A @B")),
            ("@A public", Some("@A public")),
            ("@sealed", Some("@sealed")),
            ("@X(new B() { })", Some("@X(new B() { })")),
            (
                "@X(new B() { void f() { } })",
                Some("@X(new B() { void f() { } })"),
            ),
            ("@X(new B() { int x; })", Some("@X(new B() { int x; })")),
            (
                "@X(new B() { void f() { int x; } })",
                Some("@X(new B() { void f() { int x; } })"),
            ),
            ("/* c */ @A", Some("/* c */ @A")),
            ("/// -\ta\n@A", Some("/// -\ta\n@A")),
            ("import a.B;\nclass A {\n", None),
            ("import a.f;\nclass A { void g() { <T>f(); } }\n", None),
            (
                "import java.lang.annotation.Retention;\nclass A { Retention r; }\n",
                Some("import java.lang.annotation.Retention;\nclass A { Retention r; }\n"),
            ),
        ];
        for (source, expected) in cases {
            let removed = remove(source).ok();

            assert_eq!(removed.as_deref(), expected, "{source:?}");
        }
    }

    #[test]
    fn when_remove_with_other_modifiers_of_an_initializer_than_static_then_returns_them_kept() {
        let cases = [
            (
                "import a.B; class A { default { } }",
                "class A { default { } }",
            ),
            (
                "import a.B; class A { default { B b; } }",
                "import a.B; class A { default { B b; } }",
            ),
            (
                "import a.B; class A { /** {@link B} */ default static { } }",
                "class A { /** {@link B} */ default static { } }",
            ),
            (
                "import a.B; class A { static /* c */ default { } }",
                "class A { static /* c */ default { } }",
            ),
            (
                "import a.B; class A { sealed static { } }",
                "class A { sealed static { } }",
            ),
            (
                "import a.B; class A { sealed non-sealed static default { } }",
                "class A { sealed non-sealed static default { } }",
            ),
            (
                "import a.B; enum E { A { default { } }; non-sealed static { B.f(); } }",
                "import a.B; enum E { A { default { } }; non-sealed static { B.f(); } }",
            ),
            (
                "import a.B; record R(int a) { default static { } }",
                "record R(int a) { default static { } }",
            ),
        ];
        for (source, expected) in cases {
            let removed = remove(source).ok();

            assert_eq!(removed.as_deref(), Some(expected), "{source:?}");
        }
    }

    #[test]
    fn when_remove_with_a_doc_comment_on_each_construct_then_returns_the_imports_it_references_kept()
     {
        let cases = [
            "/** {@link B} */\nimport a.B;\nclass A {}\n",
            "/** {@link B} */\nimport a.B;\n",
            "/** {@link B} */\nimport a.B;\nvoid main() {}\n",
            "/** {@link B} */\npackage p;\nimport a.B;\n",
            "/** {@link B} */\npackage p;\nimport a.B;\nmodule m {}\n",
            "import a.B;\n/** {@link B} */\nmodule m {}\n",
            "import a.B;\n/** {@link B} */\nopen module m {}\n",
            "import a.B;\n/** {@link B} */\n@X open module m {}\n",
            "import a.B;\n/** {@link B} */\nclass A {}\n",
            "import a.B;\nclass A {\n  void f() {\n    /** {@link B} */\n    class C {}\n  }\n}\n",
            "import a.B;\nenum A {\n  /** {@link B} */\n  X\n}\n",
            "import a.B;\nenum A {\n  X;\n  /** {@link B} */\n  int x;\n}\n",
            "import a.B;\nclass A {\n  /** {@link B} */\n  int x;\n}\n",
            "import a.B;\nclass A {\n  /** {@link B} */\n  void f() {}\n}\n",
            "import a.B;\nclass A {\n  /** {@link B} */\n  A() {}\n}\n",
            "import a.B;\nrecord A(int x) {\n  /** {@link B} */\n  A {}\n}\n",
            "import a.B;\n/** {@link B} */\nvoid main() {}\n",
        ];
        for source in cases {
            let removed = remove(source).ok();

            assert_eq!(removed.as_deref(), Some(source), "{source:?}");
        }
    }

    #[test]
    fn when_remove_with_an_empty_comment_behind_the_doc_comment_of_a_construct_then_returns_its_imports_removed()
     {
        let cases = [
            (
                "import a.B;\nclass A {\n  /** {@link B} */ /**/ int x;\n}\n",
                "class A {\n  /** {@link B} */ /**/ int x;\n}\n",
            ),
            (
                "import a.B;\nclass A {\n  /** {@link B} */ /**/ void f() {}\n}\n",
                "class A {\n  /** {@link B} */ /**/ void f() {}\n}\n",
            ),
            (
                "import a.B;\nenum A {\n  /** {@link B} */ /**/ X\n}\n",
                "enum A {\n  /** {@link B} */ /**/ X\n}\n",
            ),
            (
                "import a.B;\n/** {@link B} */ /**/ module m {}\n",
                "/** {@link B} */ /**/ module m {}\n",
            ),
            (
                "/** {@link B} */ /**/ package p;\nimport a.B;\n",
                "/** {@link B} */ /**/ package p;\n\n",
            ),
            (
                "/** {@link B} */ /**/ import a.B;\nclass A {}\n",
                "/** {@link B} */ /**/ class A {}\n",
            ),
        ];
        for (source, expected) in cases {
            let removed = remove(source).ok();

            assert_eq!(removed.as_deref(), Some(expected), "{source:?}");
        }
    }

    #[test]
    fn when_remove_with_a_doc_comment_behind_the_first_token_of_a_module_then_returns_the_imports_it_references_removed()
     {
        let cases = [
            (
                "import a.B;\nopen /** {@link B} */ module m {}\n",
                "open /** {@link B} */ module m {}\n",
            ),
            (
                "import a.B;\n@X /** {@link B} */ open module m {}\n",
                "@X /** {@link B} */ open module m {}\n",
            ),
            (
                "import a.B;\n@X /** {@link B} */ module m {}\n",
                "@X /** {@link B} */ module m {}\n",
            ),
        ];
        for (source, expected) in cases {
            let removed = remove(source).ok();

            assert_eq!(removed.as_deref(), Some(expected), "{source:?}");
        }
    }

    #[test]
    fn when_remove_with_a_doc_comment_behind_the_modifiers_of_a_top_level_member_then_returns_the_imports_it_references_kept()
     {
        let cases = [
            "import a.B;\n@X /** {@link B} */ int x;\n",
            "import a.B;\npublic /** {@link B} */ void f() {}\n",
            "import a.B;\n@X @Y /** {@link B} */ int x;\n",
            "import a.B;\n@X /** {@link B} */ <T> void f() {}\n",
            "import a.B;\n/* a */ @X /** {@link B} */ int x;\n",
            "import a.B;\nint y;\n@X /** {@link B} */ int x;\n",
            "import a.B;\nclass A {}\n@X /** {@link B} */ int x;\n",
            "import a.B;\n@X /** {@link B} */ int x = 1, y;\n",
            "import a.B;\n@X\n/// {@link B}\nint x;\n",
            "import a.B;\nstatic /** {@link B} */ String[] f() { return null; }\n",
        ];
        for source in cases {
            let removed = remove(source).ok();

            assert_eq!(removed.as_deref(), Some(source), "{source:?}");
        }
    }

    #[test]
    fn when_remove_with_a_doc_comment_elsewhere_behind_the_first_token_of_a_member_then_returns_the_imports_it_references_removed()
     {
        let cases = [
            (
                "import a.B;\n@X <T> /** {@link B} */ void f() {}\n",
                "@X <T> /** {@link B} */ void f() {}\n",
            ),
            (
                "import a.B;\n/** a */ @X /** {@link B} */ int x;\n",
                "/** a */ @X /** {@link B} */ int x;\n",
            ),
            (
                "import a.B;\n@X /** {@link B} */ @Y int x;\n",
                "@X /** {@link B} */ @Y int x;\n",
            ),
            (
                "import a.B;\n@X /** {@link B} */ /**/ int x;\n",
                "@X /** {@link B} */ /**/ int x;\n",
            ),
            (
                "import a.B;\n/**/ @X /** {@link B} */ int x;\n",
                "/**/ @X /** {@link B} */ int x;\n",
            ),
            (
                "import a.B;\nclass A { @X /** {@link B} */ int x; }\n",
                "class A { @X /** {@link B} */ int x; }\n",
            ),
            (
                "import a.B;\nenum A { E; @X /** {@link B} */ int x; }\n",
                "enum A { E; @X /** {@link B} */ int x; }\n",
            ),
            (
                "import a.B;\n@X /** {@link B} */ class A {}\nint x;\n",
                "@X /** {@link B} */ class A {}\nint x;\n",
            ),
            (
                "import a.B;\nint /** {@link B} */ x;\n",
                "int /** {@link B} */ x;\n",
            ),
        ];
        for (source, expected) in cases {
            let removed = remove(source).ok();

            assert_eq!(removed.as_deref(), Some(expected), "{source:?}");
        }
    }

    #[test]
    fn when_remove_with_a_doc_comment_javac_throws_on_that_no_top_level_member_has_then_returns_the_source()
     {
        let cases = [
            "/** c */ ;\n@X\n/// -\ta\nint x;\n",
            "/** c */ ;\n/// -\ta\nint x;\n",
            ";\n/// -\ta\n@X int x;\n",
            "int y;\n;\n/** c */ @X\n/// -\ta\nint x;\n",
            "import a.*;\n/** c */ @X\n/// -\ta\nint x;\n",
        ];
        for source in cases {
            let removed = remove(source).ok();

            assert_eq!(removed.as_deref(), Some(source), "{source:?}");
        }
    }

    #[test]
    fn when_remove_with_a_doc_comment_javac_throws_on_that_a_top_level_member_has_then_returns_its_rejection()
     {
        let cases = [
            "import a.*;\n@X\n/// -\ta\nint x;\n",
            ";\n@X\n/// -\ta\nint x;\n",
            ";\n/** c */ @X\n/// -\ta\nint x;\n",
            ";\n/// -\ta\nint x;\n",
            "int y;\n;\n@X\n/// -\ta\nint x;\n",
            ";\nclass A {}\n@X\n/// -\ta\nint x;\n",
        ];
        for source in cases {
            let removed = remove(source);

            assert_eq!(
                removed,
                Err(Rejection {
                    position: Position::Placed(None),
                    message: "Range [4, 3) out of bounds for length 3 (...)".to_owned(),
                }),
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_remove_with_a_doc_comment_javac_throws_on_that_no_type_has_then_returns_the_source() {
        let cases = [
            ";\n/// -\ta\nclass A {}\n",
            ";\n;\n/// -\ta\n@X enum A {}\n",
            "/** c */\n;\n/// -\ta\ninterface A {}\n",
            ";\n@X\n/// -\ta\nclass A {}\n",
            ";\n/// -\ta\n;\nclass A {}\n",
            ";\nclass A {}\n/// -\ta\n;\nclass B {}\n",
            "import a.*;\n/// -\ta\n;\nclass A {}\n",
            "package p;\n/// -\ta\n;\nclass A {}\n",
            "/// -\ta\n;\n",
            "/// -\ta\n;\n;\n",
            "import a.*;\n/// -\ta\n;\n",
            "package p;\n/// -\ta\n;\n",
        ];
        for source in cases {
            let removed = remove(source).ok();

            assert_eq!(removed.as_deref(), Some(source), "{source:?}");
        }
    }

    #[test]
    fn when_remove_with_a_doc_comment_javac_throws_on_that_a_type_or_the_file_has_then_returns_its_rejection()
     {
        let cases = [
            "/// -\ta\n;\nclass A {}\n",
            "/// -\ta\n;\n;\nclass A {}\n",
            "/// -\ta\n;\n/** c */\nclass A {}\n",
            "/// -\ta\n;\nint x;\n",
            ";\nclass A {}\n/// -\ta\nclass B {}\n",
            ";\nint x;\n/// -\ta\nclass A {}\n",
            ";\nclass A {}\n/// -\ta\nint x;\n",
            ";\nclass A {\n  /// -\ta\n  class B {}\n}\n",
            ";\nclass A {\n  void f() {\n    /// -\ta\n    class B {}\n  }\n}\n",
            "import a.*;\n;\n/// -\ta\nclass A {}\n",
            "package p;\n;\n/// -\ta\nclass A {}\n",
            "/// -\ta\nimport a.*;\n;\n",
            "/// -\ta\npackage p;\n;\n",
        ];
        for source in cases {
            let removed = remove(source);

            assert_eq!(
                removed,
                Err(Rejection {
                    position: Position::Placed(None),
                    message: "Range [4, 3) out of bounds for length 3 (...)".to_owned(),
                }),
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_remove_with_a_doc_comment_above_the_imports_of_a_module_then_returns_the_imports_it_references_removed()
     {
        let cases = [
            (
                "/** {@link B} */\nimport a.B;\nmodule m {}\n",
                "/** {@link B} */\nmodule m {}\n",
            ),
            (
                "/** {@link B} */\nimport a.B;\nopen module m {}\n",
                "/** {@link B} */\nopen module m {}\n",
            ),
            (
                "/** {@link B} */\nimport a.B;\n/** c */\nmodule m {}\n",
                "/** {@link B} */\n/** c */\nmodule m {}\n",
            ),
            (
                "/// {@link B}\nimport a.B;\n@X module m {}\n",
                "/// {@link B}\n@X module m {}\n",
            ),
            (
                "/** {@link B} */\nimport java.io.*;\nimport a.B;\nmodule m {}\n",
                "/** {@link B} */\nimport java.io.*;\nmodule m {}\n",
            ),
            (
                "/// -\ta\nimport java.io.*;\nmodule m {}\n",
                "/// -\ta\nimport java.io.*;\nmodule m {}\n",
            ),
        ];
        for (source, expected) in cases {
            let removed = remove(source).ok();

            assert_eq!(removed.as_deref(), Some(expected), "{source:?}");
        }
    }

    #[test]
    fn when_remove_with_a_doc_comment_on_a_construct_without_one_then_returns_its_imports_removed()
    {
        let cases = [
            (
                "import a.B;\nclass A {\n  /** {@link B} */\n  static {}\n}\n",
                "class A {\n  /** {@link B} */\n  static {}\n}\n",
            ),
            (
                "import a.B;\nclass A {\n  void f() {\n    /** {@link B} */\n    int x;\n  }\n}\n",
                "class A {\n  void f() {\n    /** {@link B} */\n    int x;\n  }\n}\n",
            ),
            (
                "import a.B;\nclass A {\n  void f() {\n    /// -\ta\n    int x;\n  }\n}\n",
                "class A {\n  void f() {\n    /// -\ta\n    int x;\n  }\n}\n",
            ),
        ];
        for (source, expected) in cases {
            let removed = remove(source).ok();

            assert_eq!(removed.as_deref(), Some(expected), "{source:?}");
        }
    }

    #[test]
    fn when_remove_with_comments_before_a_declaration_then_returns_the_imports_its_last_doc_comment_references_kept()
     {
        let cases = [
            (
                "import a.B;\n/// [B]\nclass A {}\n",
                "import a.B;\n/// [B]\nclass A {}\n",
            ),
            (
                "import a.B;\n/// See\n/// [B]\n// c\nclass A {}\n",
                "import a.B;\n/// See\n/// [B]\n// c\nclass A {}\n",
            ),
            (
                "import a.B;\n/** {@link B} */\n/* c */\nclass A {}\n",
                "import a.B;\n/** {@link B} */\n/* c */\nclass A {}\n",
            ),
            (
                "import a.B;\n/** {@link B} */ /**/ class A {}\n",
                "/** {@link B} */ /**/ class A {}\n",
            ),
            (
                "import a.B;\n/** {@link B} */\n// c\n/**/\nclass A {}\n",
                "/** {@link B} */\n// c\n/**/\nclass A {}\n",
            ),
            (
                "import a.B;\n/// {@link B}\n/**/\nclass A {}\n",
                "/// {@link B}\n/**/\nclass A {}\n",
            ),
            (
                "import a.B;\n/** {@link B} */ /\\u002a*/ class A {}\n",
                "/** {@link B} */ /\\u002a*/ class A {}\n",
            ),
            (
                "import a.B;\n/** {@link B} */ /***/ class A {}\n",
                "/** {@link B} */ /***/ class A {}\n",
            ),
            (
                "import a.B;\n/** {@link B} */ /** */ class A {}\n",
                "/** {@link B} */ /** */ class A {}\n",
            ),
            (
                "import a.B;\n/**/ /** {@link B} */ class A {}\n",
                "import a.B;\n/**/ /** {@link B} */ class A {}\n",
            ),
            (
                "import a.B;\n/**/\n/// {@link B}\nclass A {}\n",
                "import a.B;\n/**/\n/// {@link B}\nclass A {}\n",
            ),
            (
                "import a.B;\n/** {@link B} */ public /**/ class A {}\n",
                "import a.B;\n/** {@link B} */ public /**/ class A {}\n",
            ),
            (
                "import a.B;\n/** {@link B} */ @X /**/ class A {}\n",
                "import a.B;\n/** {@link B} */ @X /**/ class A {}\n",
            ),
            (
                "import a.B;\nimport a.C;\n/** {@link B} */\n/// [C]\nclass A {}\n",
                "import a.C;\n/** {@link B} */\n/// [C]\nclass A {}\n",
            ),
            (
                "import a.B;\nimport a.C;\n/// [C]\n/** {@link B} */\nclass A {}\n",
                "import a.B;\n/// [C]\n/** {@link B} */\nclass A {}\n",
            ),
            (
                "import a.B;\n// {@link B}\nclass A {}\n",
                "// {@link B}\nclass A {}\n",
            ),
            (
                "import a.B;\n/// [B]\n  \n/// x\nclass A {}\n",
                "/// [B]\n  \n/// x\nclass A {}\n",
            ),
            (
                "import a.B;\nimport a.C;\n/// [C]\n\n/// [B]\n///\n/// x\nclass A {}\n",
                "import a.B;\n/// [C]\n\n/// [B]\n///\n/// x\nclass A {}\n",
            ),
        ];
        for (source, expected) in cases {
            let removed = remove(source).ok();

            assert_eq!(removed.as_deref(), Some(expected), "{source:?}");
        }
    }

    #[test]
    fn when_remove_with_a_doc_comment_javac_throws_on_then_returns_its_rejection_at_no_line() {
        let cases = [
            (
                "import a.B;\n/// -\ta\nclass A {}\n",
                "Range [4, 3) out of bounds for length 3 (...)",
            ),
            (
                "import a.B;\nclass A {\n  /// 1.\t\ta\n  void f() {}\n}\n",
                "Range [8, 5) out of bounds for length 5 (...)",
            ),
            (
                "import a.B;\n/// - - a\nclass A {}\n",
                "javac's doc comment parser does not terminate on this list marker",
            ),
            (
                "import a.B;\n/// Text.\n///\n/// @serialField x B\nclass A {}\n",
                r#"Cannot invoke "java.util.List.stream()" because "trees" is null (...)"#,
            ),
            (
                "import a.B;\n/// [][B]\nclass A {}\n",
                r#"Cannot invoke "jdk.internal.org.commonmark.node.Node.getSourceSpans()" because "node" is null (...)"#,
            ),
            (
                "import a.B;\n/// [B\n/// ]\nclass A {}\n",
                "java.util.NoSuchElementException (...)",
            ),
            (
                "import a.B;\n/// [B\n/// ]\n/// @serialField x B\nclass A {}\n",
                "java.util.NoSuchElementException (...)",
            ),
            (
                "import a.B;\n/// {@link C} [][B]\n/// @since [B\n/// ]\nclass A {}\n",
                r#"Cannot invoke "jdk.internal.org.commonmark.node.Node.getSourceSpans()" because "node" is null (...)"#,
            ),
        ];
        for (source, message) in cases {
            let removed = remove(source);

            assert_eq!(
                removed,
                Err(Rejection {
                    position: Position::Placed(None),
                    message: message.to_owned(),
                }),
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_remove_with_an_import_spelled_like_each_other_name_then_returns_it_removed_or_kept() {
        let cases = [
            (
                "import a.outer;\nclass A { void f() { outer: for (;;) break outer; } }\n",
                "class A { void f() { outer: for (;;) break outer; } }\n",
            ),
            (
                "import a.x;\nclass A { R r = x -> 1; }\n",
                "class A { R r = x -> 1; }\n",
            ),
            (
                "import a.Node;\nclass A { void Node() {} }\n",
                "class A { void Node() {} }\n",
            ),
            (
                "import a.FOO;\nclass A { void f(E e) { switch (e) { case FOO -> {} } } }\n",
                "import a.FOO;\nclass A { void f(E e) { switch (e) { case FOO -> {} } } }\n",
            ),
            (
                "import a.value;\n@B(value = 1)\nclass A {}\n",
                "import a.value;\n@B(value = 1)\nclass A {}\n",
            ),
        ];
        for (source, expected) in cases {
            let removed = remove(source).ok();

            assert_eq!(removed.as_deref(), Some(expected), "{source:?}");
        }
    }

    #[test]
    fn when_remove_with_ignorable_characters_in_a_keyword_then_returns_what_the_keyword_reads() {
        let cases = [
            ("@A public\u{1a}", "@A public\u{1a}"),
            ("@A public\u{ad}", "@A public\u{ad}"),
            ("@A pri\u{1a}vate", "@A pri\u{1a}vate"),
            (
                "class A { boolean b = true\u{ad}; }",
                "class A { boolean b = true\u{ad}; }",
            ),
            (
                "imp\u{ad}ort a.B;\nclass C { D d; }\n",
                "class C { D d; }\n",
            ),
            (
                "import a.B;\ncl\u{1a}ass C { priv\u{feff}ate D d; }\n",
                "cl\u{1a}ass C { priv\u{feff}ate D d; }\n",
            ),
        ];
        for (source, expected) in cases {
            let removed = remove(source).ok();

            assert_eq!(removed.as_deref(), Some(expected), "{source:?}");
        }
    }

    #[test]
    fn when_remove_with_a_doc_comment_naming_it_in_each_html_or_string_then_returns_it_removed_or_kept()
     {
        let cases = [
            (
                "import a.B;\n/** <a href=\"x@see B\">x</a> */ class A {}\n",
                "/** <a href=\"x@see B\">x</a> */ class A {}\n",
            ),
            (
                "import a.B;\n/** @see \"B\" */\nclass A {}\n",
                "/** @see \"B\" */\nclass A {}\n",
            ),
            (
                "import a.B;\n/** <a title=\"{@link B}\">x</a> */\nclass A {}\n",
                "import a.B;\n/** <a title=\"{@link B}\">x</a> */\nclass A {}\n",
            ),
        ];
        for (source, expected) in cases {
            let removed = remove(source).ok();

            assert_eq!(removed.as_deref(), Some(expected), "{source:?}");
        }
    }

    #[test]
    fn when_remove_with_any_used_and_unused_import_then_returns_the_used_one_alone() {
        let seeds = std::iter::successors(Some(0x9e37_79b9_7f4a_7c15u64), |s| {
            Some(
                s.wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407),
            )
        });
        let cases = seeds.take(64).map(|seed| {
            let letters: String = (0..seed % 8 + 1)
                .map(|i| char::from(b'a' + (seed >> (i * 5) & 0x0f) as u8))
                .collect();
            (format!("U{letters}"), format!("V{letters}"))
        });
        for (used, unused) in cases {
            let source = format!("import p.{used};\nimport p.{unused};\nclass A {{ {used} f; }}\n");

            let removed = remove(&source).ok();

            assert_eq!(
                removed,
                Some(format!("import p.{used};\nclass A {{ {used} f; }}\n")),
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_remove_with_a_name_the_file_uses_as_javac_holds_it_then_returns_the_source_as_it_is() {
        let cases = [
            "import a.B\u{ad}; class A { B b; }",
            "import a.B; class A { B\u{ad} b; }",
            "import a.B\u{ad}; class A { B\u{ad} b; }",
            "import a.B; class A { /** {@link B\u{ad}} */ int x; }",
            "import a.B; class A { \\u0042 m; }",
            "import a.B; class A { @\\u0042 int m; }",
            "import a.B; class A { int m = \\u0042.x; }",
            "import a.Bc; class A { \\u0042c m; }",
            "import a.\\u0042; class A { B m; }",
            "import a.\\u0042; class A { /** {@link B} */ int x; }",
            "import static a.A.B; class A { int x = \\u0042; }",
            "import a.\\u0042; class A { \\u0042 m; }",
            "import a.B; class A { /** {@link \\u0042} */ int x; }",
            "import a.B; /// [B\u{ad}]\nclass A { }",
            "import a.B; /// {@link B\u{ad}#x}\nclass A { }",
            "import a.B; class A { /** @see B\u{ad} */ int x; }",
            "import a.B; class A { /** @throws B\u{ad} x */ void f() { } }",
            "import a.B; class A { /** {@value B\u{ad}#x} */ int x; }",
            "import a.B; class A { /** {@link C#f(B\u{ad}, B\u{ad} c)} */ int x; }",
            "import a.B; class A { /** {@link m/B\u{ad}} */ int x; }",
            "import a.B; class A { /** {@link B\u{ad}\u{ad}<C>} */ int x; }",
            "import a.B; class A { /** {@link B\\u00ad} */ int x; }",
            "import a.B; class A { /** {@link B\u{1a}} */ int x; }",
            "import a.B; class A { /** {@link \\u005cu0042} */ int x; }",
            "import a.B; class A { /** {@link B\\u005cu00ad} */ int x; }",
            "import a.B\u{e0001}; class A { B\u{e0001} b; }",
            "import a.B; module m { uses B\u{ad}; }",
            "import a.B; module m { provides a.C with \\u0042; }",
            "import module B\u{ad}; class A { }",
            "@B\u{ad} package p; import a.B;",
            "import a.B; @\\u0042 module B\u{ad} { }",
        ];
        for source in cases {
            let kept = remove(source);

            assert_eq!(kept.as_deref(), Ok(source), "{source:?}");
        }
    }

    #[test]
    fn when_remove_with_a_name_that_is_unused_as_javac_holds_it_then_returns_the_source_without_its_import()
     {
        let cases = [
            ("import a.B\u{ad}; class A { }", "class A { }"),
            ("import a.\\u0042; class A { }", "class A { }"),
            (
                "import java.la\u{ad}ng.B; class A { B b; }",
                "class A { B b; }",
            ),
            ("import java\u{ad}.lang.*; class A { }", "class A { }"),
            (
                "import java.l\\u0061ng.B; class A { B b; }",
                "class A { B b; }",
            ),
            (
                "package p\u{ad}.q; import p.q.B; class A { B b; }",
                "package p\u{ad}.q; class A { B b; }",
            ),
            (
                "package p.q; import p.\\u0071.B; class A { B b; }",
                "package p.q; class A { B b; }",
            ),
            (
                "package p.q; import p\u{ad}.q.*; class A { B b; }",
                "package p.q; class A { B b; }",
            ),
            (
                "import java.lang\\u002eB; class A { B b; }",
                "class A { B b; }",
            ),
            (
                "import a.B\u{ad}; class A { /** {@link B\\\\u00ad} */ int x; }",
                "class A { /** {@link B\\\\u00ad} */ int x; }",
            ),
            (
                "import a.B; class A { /** {@link \\\\u0042} */ int x; }",
                "class A { /** {@link \\\\u0042} */ int x; }",
            ),
            (
                "import a.B; class A { /** {@link \u{ad}B} */ int x; }",
                "class A { /** {@link \u{ad}B} */ int x; }",
            ),
            (
                "import a.B; class A { /** {@li\u{ad}nk B} */ int x; }",
                "class A { /** {@li\u{ad}nk B} */ int x; }",
            ),
            (
                "import a.B; class A { String s = \"\\u0042\"; /* B\u{ad} */ C.B\u{ad} b; }",
                "class A { String s = \"\\u0042\"; /* B\u{ad} */ C.B\u{ad} b; }",
            ),
            (
                "import a.B; class A { BC\u{ad} b; }",
                "class A { BC\u{ad} b; }",
            ),
            (
                "import a.B; class A { B\u{e0001} b; }",
                "class A { B\u{e0001} b; }",
            ),
            ("import a.B\u{e0001}; class A { B b; }", "class A { B b; }"),
            ("import a.B\u{301}; class A { B b; }", "class A { B b; }"),
            (
                "import a.B\u{ad}\\u003b   \nimport a.C\u{ad}; class A { C c; }",
                "import a.C\u{ad}; class A { C c; }",
            ),
            (
                "import a.\\u0042;\n\nimport static a.C.\\u0042x;\nclass A { Bx c; }",
                "\nimport static a.C.\\u0042x;\nclass A { Bx c; }",
            ),
            (
                "import a.B; class A { int B\u{ad}; }",
                "class A { int B\u{ad}; }",
            ),
            ("import a.B; class B\u{ad} { }", "class B\u{ad} { }"),
        ];
        for (source, expected) in cases {
            let kept = remove(source);

            assert_eq!(kept.as_deref(), Ok(expected), "{source:?}");
        }
    }

    #[test]
    fn when_walk_with_brackets_behind_an_implicit_lambda_parameter_then_returns_the_names_of_their_annotations()
     {
        let cases: [(&str, &[&str]); 8] = [
            ("class C { Object o = (int a @X [], int b) -> 1; }", &["X"]),
            (
                "class C { Object o = (int a, int b [] @Y [], int c) -> { }; }",
                &["Y"],
            ),
            (
                "class C { Object o = (int a, int b, int c @Y [], int d) -> 1; }",
                &["Y"],
            ),
            (
                "class C { Object o = (int a @X(Z.class) [], int b) -> 1; }",
                &["X", "Z"],
            ),
            (
                "class C { Object o = (int a, int b [] @p.X [], int c) -> { }; }",
                &["p"],
            ),
            (
                "class C { Object o = (int a @X @Y [], int b @Z [], int c) -> d; }",
                &["X", "Y", "Z", "d"],
            ),
            ("class C { Object o = (int a [], int b) -> 1; }", &[]),
            ("class C { Object o = (int a, int b) -> 1; }", &[]),
        ];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).expect("the source parses");
            let tokens = unit.tokens();
            let [Item::Declaration(declaration)] = unit.unit.items.as_slice() else {
                panic!("{source}");
            };
            let Form::Class { body, .. } = &declaration.form else {
                panic!("{source}");
            };
            let [Member::Field(field)] = body.members.as_slice() else {
                panic!("{source}");
            };
            let Some((_, Initializer::Expression(value))) = &field.declarators.first.initializer
            else {
                panic!("{source}");
            };
            let Operation::Operand(Operand::Lambda(lambda, _)) = &value.target.condition else {
                panic!("{source}");
            };
            let Parameters::Explicit(declarations) = &lambda.parameters else {
                panic!("{source}");
            };
            let Some((_, (first, rest))) = &declarations.listed else {
                panic!("{source}");
            };
            let untyped = |parameter: &Explicit| Implicit {
                name: parameter.name,
                dimensions: parameter.dimensions.clone().into(),
            };
            let implicit = Lambda {
                parameters: Parameters::Implicit(Enclosed {
                    open: declarations.open,
                    listed: (
                        untyped(first),
                        rest.iter()
                            .map(|(comma, parameter)| (*comma, untyped(parameter)))
                            .collect(),
                    ),
                    close: declarations.close,
                }),
                arrow: lambda.arrow,
                body: lambda.body.clone(),
            };

            let names = implicit
                .walk(
                    &Used {
                        text: source,
                        decoded: &unit.text,
                        tokens: &tokens,
                    },
                    Vec::new(),
                )
                .into_iter()
                .map(|name| {
                    name.map(|name| match name {
                        Name::Written { text, .. } => text.to_owned(),
                        Name::Decoded(text) => text,
                    })
                })
                .collect::<Result<Vec<String>, _>>();

            assert_eq!(
                names,
                Ok(expected.iter().map(|&name| name.to_owned()).collect()),
                "{source}"
            );
        }
    }
}
