use super::doc_comment_parser::{JAVA_WHITESPACE, Signature};
use std::ops::ControlFlow;

const PRIMITIVES: [&str; 9] = [
    "boolean", "byte", "short", "int", "long", "char", "float", "double", "void",
];

const IDENTIFIER: fn(char) -> bool = |c| c.is_alphanumeric() || c == '_' || c == '$';

const IDENTIFIER_LENGTH: fn(&str) -> usize =
    |text| text.find(|c: char| !IDENTIFIER(c)).unwrap_or(text.len());

const BLANKS: [char; 3] = [' ', '\t', '\u{c}'];

fn reference(content: &str) -> Vec<String> {
    let end = match content.char_indices().try_fold(0usize, |depth, (at, c)| {
        let depth = match c {
            '(' => depth + 1,
            ')' => depth.saturating_sub(1),
            _ => depth,
        };
        match depth == 0 && c.is_whitespace() {
            true => ControlFlow::Break(at),
            false => ControlFlow::Continue(depth),
        }
    }) {
        ControlFlow::Break(at) => at,
        ControlFlow::Continue(_) => content.len(),
    };
    let target = &content[..end];
    let (qualifier, member) = target.split_once('#').unwrap_or((target, ""));
    let head = &qualifier[..IDENTIFIER_LENGTH(qualifier)];
    let named = head
        .chars()
        .next()
        .filter(|c| c.is_alphabetic() || *c == '_' || *c == '$')
        .map(|_| head.to_owned());
    let parameters = member
        .split_once('(')
        .map_or("", |(_, parameters)| parameters.trim_end_matches(')'));
    let types = parameters
        .char_indices()
        .zip(std::iter::once(' ').chain(parameters.chars()))
        .filter(|&((_, c), previous)| IDENTIFIER(c) && !IDENTIFIER(previous) && previous != '.')
        .map(|((at, _), _)| &parameters[at..at + IDENTIFIER_LENGTH(&parameters[at..])])
        .filter(|word| {
            !PRIMITIVES.contains(word) && !word.starts_with(|c: char| c.is_ascii_digit())
        })
        .map(str::to_owned);
    named.into_iter().chain(types).collect()
}

fn doc_text(text: &str) -> Vec<String> {
    let step = |rest: &str, c: char, line_start: bool| match (c, line_start) {
        ('{', _) if rest[1..].starts_with('@') => {
            let close = match rest.char_indices().try_fold(0usize, |depth, (at, c)| {
                let depth = match c {
                    '{' => depth + 1,
                    '}' => depth - 1,
                    _ => depth,
                };
                match depth {
                    0 => ControlFlow::Break(at),
                    _ => ControlFlow::Continue(depth),
                }
            }) {
                ControlFlow::Break(at) => at,
                ControlFlow::Continue(_) => rest.len(),
            };
            let inner = &rest[2..close];
            let name = &inner[..IDENTIFIER_LENGTH(inner)];
            let content = inner[name.len()..].trim_start();
            let names = match name {
                "code" | "literal" => Vec::new(),
                "link" | "linkplain" => reference(content),
                "value" => reference(match content.strip_prefix('"') {
                    Some(quoted) => quoted
                        .split_once('"')
                        .map_or("", |(_, after)| after.trim_start()),
                    None => content,
                }),
                _ => doc_text(content),
            };
            ((close + 1).min(rest.len()), false, names)
        }
        ('<', _) if rest.starts_with("<!--") => (
            rest.find("-->").map_or(rest.len(), |at| at + 3),
            false,
            Vec::new(),
        ),
        ('@', true) => {
            let name = &rest[1..1 + IDENTIFIER_LENGTH(&rest[1..])];
            let names = match name {
                "see" | "throws" | "exception" => reference(rest[1 + name.len()..].trim_start()),
                _ => Vec::new(),
            };
            (1 + name.len(), false, names)
        }
        ('\n', _) => (1, true, Vec::new()),
        (c, _) => (
            c.len_utf8(),
            line_start && matches!(c, ' ' | '\t'),
            Vec::new(),
        ),
    };
    std::iter::successors(Some((0, true, Vec::new())), |&(index, line_start, _)| {
        text.get(index..)
            .and_then(|rest| rest.chars().next().map(|c| step(rest, c, line_start)))
            .map(|(length, line_start, names)| (index + length, line_start, names))
    })
    .flat_map(|(_, _, names)| names)
    .collect()
}

pub(super) enum Documented<'a> {
    Javadoc(&'a str),
    Markdown {
        lines: &'a [String],
        signatures: Vec<Signature>,
    },
}

pub(super) fn references(documented: Documented) -> Vec<String> {
    match documented {
        Documented::Javadoc(comment) => {
            let lines: Vec<&str> = comment
                .trim_start_matches("/**")
                .trim_end_matches("*/")
                .trim_start_matches('*')
                .trim_start_matches(BLANKS)
                .split(['\n', '\r'])
                .map(|line| {
                    let starred = line.trim_start_matches(BLANKS);
                    match starred.starts_with('*') {
                        true => starred.trim_start_matches('*'),
                        false => line,
                    }
                })
                .collect();
            let indent = lines
                .iter()
                .filter_map(|line| {
                    line.chars()
                        .position(|c| !u16::try_from(u32::from(c)).is_ok_and(JAVA_WHITESPACE))
                })
                .min()
                .unwrap_or(0);
            doc_text(
                &lines
                    .iter()
                    .map(|line| line.chars().skip(indent).collect::<String>())
                    .collect::<Vec<String>>()
                    .join("\n"),
            )
        }
        Documented::Markdown { lines, signatures } => {
            let comment = lines
                .iter()
                .map(|line| line.trim_start())
                .collect::<Vec<&str>>()
                .join("\n");
            let (_, starts) = comment
                .char_indices()
                .zip(std::iter::once(' ').chain(comment.chars()))
                .fold(
                    (false, Vec::new()),
                    |(code, starts), ((at, c), previous)| match (c, code) {
                        ('`', _) => (!code, starts),
                        ('[', false) if previous != '\\' => {
                            (code, starts.into_iter().chain([at]).collect())
                        }
                        _ => (code, starts),
                    },
                );
            let linked = starts
                .into_iter()
                .filter_map(|at| {
                    let end = at + 1 + comment[at + 1..].find(']')?;
                    match comment[end + 1..].chars().next() {
                        Some('[') => comment[end + 2..]
                            .find(']')
                            .map(|length| &comment[end + 2..end + 2 + length]),
                        Some('(') => None,
                        _ => Some(&comment[at + 1..end]),
                    }
                })
                .flat_map(reference);
            signatures.into_iter().flatten().chain(linked).collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Documented, doc_text, reference, references};
    use crate::gjf::unused_imports::doc_comment_parser::parse;

    #[test]
    fn when_reference_with_each_target_shape_then_returns_the_names_it_reads() {
        let cases: [(&str, &[&str]); 10] = [
            ("B", &["B"]),
            ("B label", &["B"]),
            ("java.util.List", &["java"]),
            ("#f(Map, java.util.Set)", &["Map", "java"]),
            ("B#f(int, C[], 2x)", &["B", "C"]),
            ("B#f(C D)", &["B", "C", "D"]),
            ("B#f(C) D", &["B", "C"]),
            ("B) C", &["B"]),
            ("1B", &[]),
            ("\"B\"", &[]),
        ];
        for (content, expected) in cases {
            let names = reference(content);

            assert_eq!(names, expected, "{content:?}");
        }
    }

    #[test]
    fn when_doc_text_with_each_tag_then_returns_the_names_it_references() {
        let cases: [(&str, &[&str]); 23] = [
            ("{@link B}", &["B"]),
            ("{@linkplain B label}", &["B"]),
            ("{@code {@link B}}", &[]),
            ("{@literal B}", &[]),
            ("{@value \"%d\" V#X}", &["V"]),
            ("{@value V}", &["V"]),
            ("{@value \"%d}", &[]),
            ("{@summary uses {@link B}}", &["B"]),
            ("<!-- {@link B} -->", &[]),
            ("<!-- {@link B}", &[]),
            ("@see B", &["B"]),
            ("@throws E sometimes", &["E"]),
            ("@exception E", &["E"]),
            ("@param B", &[]),
            ("text @see B", &[]),
            ("text\n  @see B", &["B"]),
            ("text\n\t@see B", &["B"]),
            ("text\n\u{c}@see B", &[]),
            ("text\n\u{a0}@see B", &[]),
            ("{ @link B}", &[]),
            ("{@link B", &["B"]),
            ("a < b {@link B}", &["B"]),
            ("\u{e9} {@link B}", &["B"]),
        ];
        for (text, expected) in cases {
            let names = doc_text(text);

            assert_eq!(names, expected, "{text:?}");
        }
    }

    #[test]
    fn when_references_with_a_javadoc_comment_then_returns_the_names_its_tags_reference() {
        let cases: [(&str, &[&str]); 17] = [
            ("/** {@link B} */", &["B"]),
            ("/**\n * @see B\n */", &["B"]),
            ("/** [B] */", &[]),
            ("/** x\r@see B */", &["B"]),
            ("/** x\n\t* @see B */", &["B"]),
            ("/** x\n\u{c}* @see B */", &["B"]),
            ("/** x\n\u{a0}* @see B */", &[]),
            ("/** x\n\u{c}@see B */", &[]),
            ("/** x\n *\u{c}@see B */", &[]),
            ("/** \u{c}@see B\n *x */", &["B"]),
            ("/**\t\u{c}@see B\n *x */", &["B"]),
            ("/***\u{c}@see B\n *x */", &["B"]),
            ("/**\n * \u{c}@see B\n */", &["B"]),
            ("/**\n * \u{c}@see B\n * x\n */", &[]),
            ("/**\n *  x\n * \u{c}@see B\n */", &["B"]),
            ("/** \u{2003}@see B */", &["B"]),
            ("/** \u{a0}@see B */", &[]),
        ];
        for (raw, expected) in cases {
            let names = references(Documented::Javadoc(raw));

            assert_eq!(names, expected, "{raw:?}");
        }
    }

    #[test]
    fn when_references_with_a_markdown_comment_then_returns_the_names_of_its_signatures_and_links()
    {
        let cases: [(&[&str], &[&str], &[&str]); 6] = [
            (
                &[" See [Doc] and [text][Other] but not `[Code]` or \\[1]."],
                &[],
                &["Doc", "Other", "Other"],
            ),
            (&[" [B](https://example.com)"], &[], &[]),
            (&[" [B"], &[], &[]),
            (&[" {@link B} and [C]"], &["{@link B}"], &["B", "C"]),
            (&[" {@link #a(@B int)}"], &[], &[]),
            (&[" a", "   [B]"], &["{@link C#f(D)}"], &["C", "D", "B"]),
        ];
        for (lines, signatures, expected) in cases {
            let lines: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
            let signatures = parse(signatures).expect("javac reads the comment");

            let names = references(Documented::Markdown {
                lines: &lines,
                signatures,
            });

            assert_eq!(names, expected, "{lines:?}");
        }
    }
}
