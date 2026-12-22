use super::doc_comment_parser::Signature;
use std::ops::ControlFlow;

const PRIMITIVES: [&str; 9] = [
    "boolean", "byte", "short", "int", "long", "char", "float", "double", "void",
];

const IDENTIFIER: fn(char) -> bool = |c| c.is_alphanumeric() || c == '_' || c == '$';

const IDENTIFIER_LENGTH: fn(&str) -> usize =
    |text| text.find(|c: char| !IDENTIFIER(c)).unwrap_or(text.len());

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

pub(super) fn references(lines: &[String], signatures: Vec<Signature>) -> Vec<String> {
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

#[cfg(test)]
mod tests {
    use super::{reference, references};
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

            let names = references(&lines, signatures);

            assert_eq!(names, expected, "{lines:?}");
        }
    }
}
