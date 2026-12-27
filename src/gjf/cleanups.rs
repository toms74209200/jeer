use std::borrow::Cow;

use super::builder::Unformatted;
use super::walk::Walk;
use super::{escapes, input};
use crate::lexer::identifier::{self, CharClass};
use crate::lexer::token::{Punct, Token, TokenKind};
use crate::lexer::unicode_escapes::Translated;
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
}

fn merge(deletions: Vec<(usize, usize)>, range: (usize, usize)) -> Vec<(usize, usize)> {
    let sorted = {
        let mut sorted = deletions;
        sorted.push(range);
        sorted.sort_unstable();
        sorted
    };
    sorted.into_iter().fold(
        Vec::new(),
        |merged: Vec<(usize, usize)>, (low, high)| match merged.split_last() {
            Some((&(last_low, last_high), rest)) if low <= last_high => rest
                .iter()
                .copied()
                .chain([(last_low, last_high.max(high))])
                .collect(),
            Some(_) | None => merged.into_iter().chain([(low, high)]).collect(),
        },
    )
}

fn semicolon_range(source: &str, deletions: &[(usize, usize)], semicolon: usize) -> (usize, usize) {
    let bytes = source.as_bytes();
    let horizontal = |byte: &&u8| matches!(byte, b' ' | b'\t');
    let start = semicolon
        - bytes[..semicolon]
            .iter()
            .rev()
            .take_while(horizontal)
            .count();
    let line_begin = start
        - bytes[..start]
            .iter()
            .rev()
            .take_while(|byte| !matches!(byte, b'\n' | b'\r'))
            .count();
    let end = semicolon + 1 + bytes[semicolon + 1..].iter().take_while(horizontal).count();
    let nothing_before = start == line_begin
        || deletions
            .iter()
            .any(|&(low, high)| low <= line_begin && start <= high);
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
    let context = Context {
        semicolons: &semicolons,
        comments: &comments,
    };
    let deletions =
        unit.unit
            .walk(&context, Vec::new())
            .into_iter()
            .fold(Vec::new(), |deletions, request| {
                let range = match request {
                    Request::Semicolon(semicolon) => semicolon_range(source, &deletions, semicolon),
                    Request::Range(start, end) => (start, end),
                };
                merge(deletions, range)
            });
    let identifier_part = |c: Option<char>| {
        c.filter(|c| c.len_utf16() == 1)
            .is_some_and(|c| identifier::class(c) != CharClass::Other)
    };
    let (cleaned, cursor) =
        deletions
            .iter()
            .fold((String::new(), 0), |(cleaned, cursor), &(start, end)| {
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
    let comment = |tok: &&input::Tok| matches!(tok.kind, input::TokKind::Comment(..));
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
        true => Ok(in_jls_order(cleaned, &input, &lexed.text)),
        false => Err(modified()),
    }
}

pub fn in_jls_order(source: &str, input: &input::Input, decoded: &Translated) -> String {
    let tokens: Vec<&input::Token> = input.tokens.iter().chain([&input.eof]).collect();
    let text = |index: usize| -> Cow<'_, str> {
        let tok = &tokens[index].tok;
        escapes::decoded(tok.text, tok.position, decoded)
    };
    let order = [
        "public",
        "protected",
        "private",
        "abstract",
        "default",
        "static",
        "sealed",
        "non-sealed",
        "final",
        "transient",
        "volatile",
        "synchronized",
        "native",
        "strictfp",
    ];
    let rank = |name: &str| order.iter().position(|modifier| *modifier == name);
    let modifier_at = |index: usize| -> (Option<(usize, usize, usize)>, usize) {
        match (&*text(index), index + 2 < tokens.len()) {
            ("non", true) if text(index + 1) == "-" => {
                let modifier = match &*text(index + 2) {
                    "sealed" => rank("non-sealed").map(|rank| (rank, index, index + 2)),
                    _ => None,
                };
                (modifier, index + 3)
            }
            ("non", _) => (None, (index + 2).min(tokens.len())),
            (name, _) => (rank(name).map(|rank| (rank, index, index)), index + 1),
        }
    };
    let modifiers: Vec<Option<(usize, usize, usize)>> =
        std::iter::successors(Some(modifier_at(0)), |&(_, next)| {
            (next < tokens.len()).then(|| modifier_at(next))
        })
        .map(|(modifier, _)| modifier)
        .collect();
    let trivia = |toks: &[input::Tok]| -> String { toks.iter().map(|tok| tok.text).collect() };
    let replacements: Vec<(usize, usize, String)> = modifiers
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
                    before + order[modifier.0] + &after
                })
                .collect();
            let begin = tokens[run[0].1].tok.position;
            let last = &tokens[run[run.len() - 1].2].tok;
            (begin, last.position + last.text.len(), replacement)
        })
        .collect();
    replacements
        .into_iter()
        .rev()
        .fold(source.to_owned(), |text, (start, end, replacement)| {
            text[..start].to_owned() + &replacement + &text[end..]
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser;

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
