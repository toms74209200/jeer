use std::cell::LazyCell;
use std::collections::BTreeMap;

use super::builder::Unformatted;
use super::walk::Walk;
use super::{input, reflow};
use crate::lexer::identifier::{self, CharClass};
use crate::lexer::token::{Keyword, Punct, Token, TokenKind};
use crate::lexer::{self};
use crate::parser::Unit;
use crate::pipeline::Located;

mod requested;

#[derive(Debug, Clone, Copy)]
enum Request {
    Semicolon(usize),
    Range(usize, usize),
}

struct Context<'a> {
    semicolons: &'a [usize],
    comments: &'a [usize],
    unread_semicolons: &'a [usize],
}

fn merge(deletions: BTreeMap<usize, usize>, (low, high): (usize, usize)) -> BTreeMap<usize, usize> {
    let touching = deletions
        .range(..=high)
        .next_back()
        .map(|(&start, &end)| (start, end))
        .filter(|&(_, end)| low <= end);
    let mut deletions = deletions;
    match touching {
        Some((start, end)) => {
            deletions.remove(&start);
            merge(deletions, (low.min(start), high.max(end)))
        }
        None => {
            deletions.insert(low, high);
            deletions
        }
    }
}

fn semicolon_range(
    source: &str,
    line_ends: &[usize],
    deletions: &BTreeMap<usize, usize>,
    semicolon: usize,
) -> (usize, usize) {
    let bytes = source.as_bytes();
    let horizontal = |byte: &&u8| matches!(byte, b' ' | b'\t');
    let start = semicolon
        - bytes[..semicolon]
            .iter()
            .rev()
            .take_while(horizontal)
            .count();
    let line_begin = line_ends[..line_ends.partition_point(|&line_end| line_end < start)]
        .last()
        .map_or(0, |line_end| line_end + 1);
    let end = semicolon + 1 + bytes[semicolon + 1..].iter().take_while(horizontal).count();
    let nothing_before = start == line_begin
        || deletions
            .range(..=line_begin)
            .next_back()
            .is_some_and(|(_, &high)| start <= high);
    let end = match (nothing_before, bytes.get(end), bytes.get(end + 1)) {
        (true, Some(b'\r'), Some(b'\n')) => end + 2,
        (true, Some(b'\r' | b'\n'), _) => end + 1,
        (_, _, _) => end,
    };
    (start, end)
}

pub fn ast_cleanups(source: &str, unit: &Unit, tokens: &[Token]) -> String {
    let positions = |kinds: &[TokenKind]| -> Vec<usize> {
        tokens
            .iter()
            .filter(|token| kinds.contains(&token.kind))
            .map(|token| token.start)
            .collect()
    };
    let semicolons = positions(&[TokenKind::Punct(Punct::Semicolon)]);
    let comments = positions(&[
        TokenKind::LineComment,
        TokenKind::BlockComment,
        TokenKind::JavadocComment,
    ]);
    let unread_semicolons: Vec<usize> = tokens
        .iter()
        .rev()
        .map_while(|token| match token.kind {
            TokenKind::Whitespace | TokenKind::Newline | TokenKind::Eof => Some(token.start),
            _ => None,
        })
        .last()
        .filter(|&start| !source[start..].starts_with(char::is_whitespace))
        .into_iter()
        .flat_map(|start| {
            source[start..]
                .match_indices(';')
                .map(move |(at, _)| start + at)
        })
        .collect();
    let context = Context {
        semicolons: &semicolons,
        comments: &comments,
        unread_semicolons: &unread_semicolons,
    };
    let line_ends = LazyCell::new(|| -> Vec<usize> {
        source
            .bytes()
            .enumerate()
            .filter(|(_, byte)| matches!(byte, b'\n' | b'\r'))
            .map(|(position, _)| position)
            .collect()
    });
    let deletions = unit.unit.walk(&context, Vec::new()).into_iter().fold(
        BTreeMap::new(),
        |deletions, request| {
            let range = match request {
                Request::Semicolon(semicolon) => {
                    semicolon_range(source, &line_ends, &deletions, semicolon)
                }
                Request::Range(start, end) => (start, end),
            };
            merge(deletions, range)
        },
    );
    let identifier_part = |c: Option<char>| {
        c.filter(|c| c.len_utf16() == 1)
            .is_some_and(|c| identifier::class(c) != CharClass::Other)
    };
    let (cleaned, cursor) =
        deletions
            .iter()
            .fold((String::new(), 0), |(cleaned, cursor), (&start, &end)| {
                let separator = match (
                    identifier_part(source[..start].chars().next_back()),
                    identifier_part(source[end..].chars().next()),
                ) {
                    (true, true) => " ",
                    (_, _) => "",
                };
                (cleaned + &source[cursor..start] + separator, end)
            });
    cleaned + &source[cursor..]
}

pub fn reorder_modifiers(
    source: &str,
    tokens: &[Token],
    cleaned: &str,
) -> Result<String, Unformatted> {
    let comment = |tok: &&input::Tok| {
        matches!(
            tok.kind,
            input::TokKind::Comment(..) | input::TokKind::UnreadComment(_)
        )
    };
    let (toks, _, _) = input::toks(source, tokens);
    let expected = || toks.iter().filter(comment).map(|tok| tok.text);
    let modified = || {
        Unformatted::RejectedAt(Located {
            line_column: None,
            message: "error: cleanups modified comments".to_owned(),
        })
    };
    let lexed = lexer::scan(cleaned).map_err(|error| match expected().next() {
        Some(_) => modified(),
        None => Unformatted::Rejected {
            offset: error.offset,
            message: error.kind.to_string(),
        },
    })?;
    let input = input::build(cleaned, &lexed.tokens);
    let actual = input.toks.iter().filter(comment).map(|tok| tok.text);
    match expected().eq(actual) {
        true => Ok(in_jls_order(cleaned, &input)),
        false => Err(modified()),
    }
}

pub fn in_jls_order(source: &str, input: &input::Input) -> String {
    let tokens: Vec<&input::Token> = input.tokens.iter().chain([&input.eof]).collect();
    let order = [
        (Some(Keyword::Public), "public"),
        (Some(Keyword::Protected), "protected"),
        (Some(Keyword::Private), "private"),
        (Some(Keyword::Abstract), "abstract"),
        (Some(Keyword::Default), "default"),
        (Some(Keyword::Static), "static"),
        (None, "sealed"),
        (None, "non-sealed"),
        (Some(Keyword::Final), "final"),
        (Some(Keyword::Transient), "transient"),
        (Some(Keyword::Volatile), "volatile"),
        (Some(Keyword::Synchronized), "synchronized"),
        (Some(Keyword::Native), "native"),
        (Some(Keyword::Strictfp), "strictfp"),
    ];
    let text = |index: usize| tokens[index].tok.text;
    let named = |name: &str| order.iter().position(|(_, modifier)| *modifier == name);
    let modifier_at = |index: usize| -> (Option<(usize, usize, usize)>, usize) {
        match (
            tokens[index].tok.kind,
            text(index),
            index + 2 < tokens.len(),
        ) {
            (input::TokKind::Token(_, Some(keyword)), _, _) => {
                let rank = order
                    .iter()
                    .position(|(modifier, _)| *modifier == Some(keyword));
                (rank.map(|rank| (rank, index, index)), index + 1)
            }
            (_, "non", true) if text(index + 1) == "-" => {
                let modifier = match text(index + 2) {
                    "sealed" => named("non-sealed").map(|rank| (rank, index, index + 2)),
                    _ => None,
                };
                (modifier, index + 3)
            }
            (_, "non", _) => (None, (index + 2).min(tokens.len())),
            (_, "sealed", _) => (named("sealed").map(|rank| (rank, index, index)), index + 1),
            (_, _, _) => (None, index + 1),
        }
    };
    let modifiers: Vec<Option<(usize, usize, usize)>> =
        std::iter::successors(Some(modifier_at(0)), |&(_, next)| {
            (next < tokens.len()).then(|| modifier_at(next))
        })
        .map(|(modifier, _)| modifier)
        .collect();
    let trivia = |toks: &[input::Tok]| -> String { toks.iter().map(|tok| tok.text).collect() };
    let replacements: Vec<reflow::Replacement> = modifiers
        .split(Option::is_none)
        .map(|run| run.iter().flatten().copied().collect::<Vec<_>>())
        .filter(|run| run.windows(2).any(|pair| pair[0].0 > pair[1].0))
        .map(|run| {
            let sorted = {
                let mut sorted = run.clone();
                sorted.sort_by_key(|modifier| modifier.0);
                sorted
            };
            let replacement: String = sorted
                .iter()
                .zip(&run)
                .enumerate()
                .map(|(position, (modifier, &(_, first, last)))| {
                    let before = match position {
                        0 => String::new(),
                        _ => trivia(&tokens[first].before),
                    };
                    let after = match position + 1 == sorted.len() {
                        true => String::new(),
                        false => trivia(&tokens[last].after),
                    };
                    before + order[modifier.0].1 + &after
                })
                .collect();
            let begin = tokens[run[0].1].tok.position;
            let last = &tokens[run[run.len() - 1].2].tok;
            ((begin, last.position + last.text.len()), replacement)
        })
        .collect();
    reflow::apply(source, &replacements)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser;

    #[test]
    fn when_merge_with_a_range_then_returns_the_deletions_joined_with_those_it_touches() {
        let cases = [
            (vec![], (4, 6), vec![(4, 6)]),
            (vec![(4, 6)], (8, 9), vec![(4, 6), (8, 9)]),
            (vec![(4, 6)], (1, 3), vec![(1, 3), (4, 6)]),
            (vec![(4, 6)], (6, 9), vec![(4, 9)]),
            (vec![(4, 6)], (1, 4), vec![(1, 6)]),
            (vec![(4, 6)], (5, 9), vec![(4, 9)]),
            (vec![(4, 9)], (5, 6), vec![(4, 9)]),
            (vec![(1, 4), (6, 9)], (4, 6), vec![(1, 9)]),
            (
                vec![(1, 2), (4, 5), (7, 8), (10, 11)],
                (3, 9),
                vec![(1, 2), (3, 9), (10, 11)],
            ),
            (
                vec![(1, 2), (4, 5), (7, 8), (10, 11)],
                (5, 7),
                vec![(1, 2), (4, 8), (10, 11)],
            ),
        ];
        for (deletions, range, expected) in cases {
            let merged = merge(deletions.iter().copied().collect(), range);

            assert_eq!(
                merged.into_iter().collect::<Vec<_>>(),
                expected,
                "{deletions:?} {range:?}"
            );
        }
    }

    #[test]
    fn when_ast_cleanups_with_redundant_tokens_then_returns_the_text_gjf_cleans_it_to() {
        let cases = [
            ("class A {};\n;\nclass B {} ;\n", "class A {}\nclass B {}\n"),
            ("class A { int x;; }\n", "class A { int x;}\n"),
            ("enum E { X; ; }\n", "enum E { X;}\n"),
            ("enum F { ; }\n", "enum F {}\n"),
            ("enum G { ; void f() {} }\n", "enum G { ; void f() {} }\n"),
            (
                "enum E { X { ; void f() {}; }; }\n",
                "enum E { X { ; void f() {}}; }\n",
            ),
            (
                "enum E { X(() -> { f(); }) { ; void g() {} }; }\n",
                "enum E { X(() -> { f(); }) {void g() {} }; }\n",
            ),
            ("enum E { X(1) { ; } }\n", "enum E { X(1) { ; } }\n"),
            ("enum E { X() { ; } }\n", "enum E { X() {} }\n"),
            (
                "@B(f(() -> { g(); })) class A {}\n",
                "@B(f(() -> { g()})) class A {}\n",
            ),
            (
                "class A { Object o = new @B(f(() -> { g(); })) A() {}; }\n",
                "class A { Object o = new @B(f(() -> { g(); })) A() {}; }\n",
            ),
            (
                "enum E { @B(f(() -> { g(); })) X(1) {} }\n",
                "enum E { @B(f(() -> { g(); })) X(1) {} }\n",
            ),
            ("class A { void f() { ; } }\n", "class A { void f() {} }\n"),
            (
                "class A { void f() {\n  ;\n} }\n",
                "class A { void f() {\n} }\n",
            ),
            (
                "class A { void f() {\r\n  ;\r\n} }\n",
                "class A { void f() {\r\n} }\n",
            ),
            (
                "class A { void f() { for (;;) ; } }\n",
                "class A { void f() { for (;;) ; } }\n",
            ),
            (";\nclass A {}\n", "class A {}\n"),
            ("class A {}\u{1a};\n ; a;b", "class A {}\u{1a}\na b"),
            ("class A {}\\u001a;", "class A {}\\u001a"),
            ("class A {};\\u000a\u{1a};", "class A {}\\u000a\u{1a}"),
            ("package p;\u{1a};", "package p;\u{1a}"),
            ("; \u{1a};", "\u{1a};"),
            ("class A {}\n\u{1a};\n;", "class A {}\n\u{1a};\n;"),
            ("class A {}\n\\u000a\u{1a};", "class A {}\n\\u000a\u{1a};"),
            (" ; ;\nclass A {}\n", "class A {}\n"),
            (
                "class A {\n  ; ;;\n  int x;\n}\n",
                "class A {\n  int x;\n}\n",
            ),
            ("class A {\n  int x;; ;\n}\n", "class A {\n  int x;\n}\n"),
            (
                "class A {\n;\n;;\n\n;\nint x;\n}\n",
                "class A {\n\nint x;\n}\n",
            ),
            (
                "class A {\r  ;;\r  int x;;\r}\r",
                "class A {\r  int x;\r}\r",
            ),
            (
                "class A {\n; class B {\n;; ; } ;; ;\n; }\n",
                "class A {\nclass B {\n}\n}\n",
            ),
            ("@A() class A {}\n", "@A class A {}\n"),
            ("class A { @A()int x; }\n", "class A { @A int x; }\n"),
            ("@A(/* c */) class A {}\n", "@A(/* c */) class A {}\n"),
            ("@A(@B()) class A {}\n", "@A(@B) class A {}\n"),
            (
                "class A { List<@A() B[].x @A() @C(@D()) .y.@A() z> v; }\n",
                "class A { List<@A B[].x @A() @C(@D()) .y.@A z> v; }\n",
            ),
            (
                "class A { List<int @A() []. x @A() .y> v; }\n",
                "class A { List<int @A []. x @A() .y> v; }\n",
            ),
            (
                "class A { @A\u{1d400}() int x; }\n",
                "class A { @A\u{1d400} int x; }\n",
            ),
            (
                "class A { @A\u{1d400}()int x; }\n",
                "class A { @A\u{1d400}int x; }\n",
            ),
            (
                "class A { Object o = f((x) -> x); }\n",
                "class A { Object o = f(x -> x); }\n",
            ),
            (
                "class A { Object o = (int x) -> x; }\n",
                "class A { Object o = (int x) -> x; }\n",
            ),
            (
                "class A { Object o = (/* c */x) -> x; }\n",
                "class A { Object o = (/* c */x) -> x; }\n",
            ),
        ];
        for (source, expected) in cases {
            let unit = parser::parse(source).ok();

            let cleaned = unit.map(|unit| ast_cleanups(source, &unit, &unit.tokens()));

            assert_eq!(cleaned.as_deref(), Some(expected), "{source:?}");
        }
    }

    #[test]
    fn when_reorder_modifiers_with_modifier_runs_then_returns_them_in_jls_order() {
        let cases = [
            (
                "class A { static public final int X = 1; }\n",
                "class A { public static final int X = 1; }\n",
            ),
            (
                "class A { static /* c */ public int y; }\n",
                "class A { public /* c */ static int y; }\n",
            ),
            (
                "class A { static publi\\u0063 int x; }\n",
                "class A { public static int x; }\n",
            ),
            (
                "non-sealed abstract class C {}\n",
                "abstract non-sealed class C {}\n",
            ),
            (
                "abstract non-sealed class C {}\n",
                "abstract non-sealed class C {}\n",
            ),
            (
                "non-final abstract class C {}\n",
                "non-final abstract class C {}\n",
            ),
            (
                "class A { static @B public int x; }\n",
                "class A { static @B public int x; }\n",
            ),
            (
                "class A { void f() { switch (x) { default: } } }\n",
                "class A { void f() { switch (x) { default: } } }\n",
            ),
            (
                "class A { static public int x; int y; final /* c */ static int z; }\n",
                "class A { public static int x; int y; static /* c */ final int z; }\n",
            ),
            (
                "strictfp native synchronized volatile transient final non-sealed sealed static default abstract private protected public",
                "public protected private abstract default static sealed non-sealed final transient volatile synchronized native strictfp",
            ),
            (
                "class A { stat\u{ad}ic publi\u{1a}c int x; }\n",
                "class A { public static int x; }\n",
            ),
            (
                "static seal\u{ad}ed public class A {}\n",
                "static seal\u{ad}ed public class A {}\n",
            ),
            (
                "final no\u{ad}n-sealed class A {}\n",
                "final no\u{ad}n-sealed class A {}\n",
            ),
            (
                "final non\\u002dsealed class A {}\n",
                "final non\\u002dsealed class A {}\n",
            ),
            (
                "final non-se\\u0061led class A {}\n",
                "final non-se\\u0061led class A {}\n",
            ),
            (
                "static \\u0070ublic int x;\n",
                "static \\u0070ublic int x;\n",
            ),
            ("final non x sealed y", "final non x sealed y"),
            ("non static public x", "non static public x"),
            ("non", "non"),
        ];
        for (source, expected) in cases {
            let reordered = lexer::scan(source)
                .ok()
                .map(|lexed| reorder_modifiers(source, &lexed.tokens, source));

            assert_eq!(reordered, Some(Ok(expected.to_owned())), "{source:?}");
        }
    }

    #[test]
    fn when_reorder_modifiers_with_a_cleaned_source_then_returns_it_only_with_the_comments_it_had()
    {
        let rejected = || {
            Err(Unformatted::RejectedAt(Located {
                line_column: None,
                message: "error: cleanups modified comments".to_owned(),
            }))
        };
        let cases = [
            ("class A {\n/// a\n;\n/// b\nint x;\n}\n", rejected()),
            ("class A {\n/// a\n; /// b\nint x;\n}\n", rejected()),
            ("class A {\n//// a\n;\n/// b\nint x;\n}\n", rejected()),
            ("class A { int y; /// a\n;\n/// b\nint x;\n}\n", rejected()),
            ("class A {\nint y;\n/// a\n;\n/// b\n}\n", rejected()),
            (
                "class A {\nvoid f() {}\n/// a\n;\n/// b\nvoid g() {}\n}\n",
                rejected(),
            ),
            ("class A {\nvoid f() {\n/// a\n;\n/// b\n}\n}\n", rejected()),
            ("class A {}\n/// a\n;\n/// b\nclass B {}\n", rejected()),
            ("/// a\n;\n/// b\nclass A {}\n", rejected()),
            (
                "import a.B;\n/// a\n;\n/// b\nclass A { B b; }\n",
                rejected(),
            ),
            ("enum E { X;\n/// a\n;\n/// b\nint x; }\n", rejected()),
            (
                "class A {\n/// a\n\n;\n\n/// b\nint x;\n}\n",
                Ok("class A {\n/// a\n\n\n/// b\nint x;\n}\n"),
            ),
            (
                "class A {\n// a\n;\n// b\nint x;\n}\n",
                Ok("class A {\n// a\n// b\nint x;\n}\n"),
            ),
            (
                "class A {\n/// a\n;\n// b\nint x;\n}\n",
                Ok("class A {\n/// a\n// b\nint x;\n}\n"),
            ),
            (
                "class A {\n/// a\nint y;\n; /// b\nint x;\n}\n",
                Ok("class A {\n/// a\nint y;\n/// b\nint x;\n}\n"),
            ),
            (
                "/// a\n@A()\n/// b\nclass A {}\n",
                Ok("/// a\n@A\n/// b\nclass A {}\n"),
            ),
            (
                "class A { Object o = f(\n/// a\n(x) ->\n/// b\nx); }\n",
                Ok("class A { Object o = f(\n/// a\nx ->\n/// b\nx); }\n"),
            ),
            (
                "/* c */ @B(f(() -> { x = 1.;e(); })) class A {}\n",
                rejected(),
            ),
            (
                "@B(f(() -> { x = 1.;e(); })) class A {}\n",
                Err(Unformatted::Rejected {
                    offset: 17,
                    message: "malformed floating-point literal".to_owned(),
                }),
            ),
        ];
        for (source, expected) in cases {
            let unit = parser::parse(source).ok();

            let reordered = unit.map(|unit| {
                let tokens = unit.tokens();
                reorder_modifiers(source, &tokens, &ast_cleanups(source, &unit, &tokens))
            });

            assert_eq!(reordered, Some(expected.map(str::to_owned)), "{source:?}");
        }
    }

    #[test]
    fn when_reorder_modifiers_with_the_comments_of_another_source_then_returns_it_only_if_they_are_equal()
     {
        let source = "/* a */ // b\nclass A {}\n";
        let cases = [
            ("/* a */ // b\nclass B {}\n", true),
            ("/* a */ // c\nclass A {}\n", false),
            ("// b\n/* a */ class A {}\n", false),
            ("/* a */ class A {}\n", false),
            ("/* a */ // b\nclass A {} // b\n", false),
        ];
        for (cleaned, equal) in cases {
            let reordered = lexer::scan(source)
                .ok()
                .and_then(|lexed| reorder_modifiers(source, &lexed.tokens, cleaned).ok());

            assert_eq!(reordered, equal.then(|| cleaned.to_owned()), "{cleaned:?}");
        }
    }
}
