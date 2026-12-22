use super::doc_comment_parser::{Members, Signature, split};
use super::reference_parser::Invalid;

const LABEL_LIMIT: usize = 999;

fn label(text: &str) -> Option<&str> {
    let bracket = text
        .char_indices()
        .scan(false, |escaping, (at, c)| {
            let escaped = *escaping;
            *escaping = c == '\\' && !escaped;
            Some((at, c, escaped))
        })
        .find(|&(_, c, escaped)| !escaped && matches!(c, '[' | ']'));
    match bracket {
        Some((at, ']', _)) => Some(&text[..at]),
        Some(_) | None => None,
    }
}

pub(super) fn references(lines: &[String], signatures: Vec<Signature>) -> Vec<String> {
    let comment = lines
        .iter()
        .map(|line| line.trim_start_matches(|c: char| c.is_whitespace() || c == '>'))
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
            let text = label(&comment[at + 1..])?;
            let rest = &comment[at + 1 + text.len() + 1..];
            let reference = rest
                .strip_prefix('[')
                .and_then(label)
                .filter(|reference| reference.encode_utf16().count() <= LABEL_LIMIT);
            match reference {
                _ if rest.starts_with('(') => None,
                None | Some("") => Some(text),
                Some(reference) => Some(reference),
            }
        })
        .flat_map(|reference| {
            let signature: Vec<u16> = reference.replace(r"\[\]", "[]").encode_utf16().collect();
            match split(&signature, Members::Optional) {
                Ok(signature) => signature.into_iter().collect(),
                Err(Invalid) => Vec::new(),
            }
        });
    signatures.into_iter().flatten().chain(linked).collect()
}

#[cfg(test)]
mod tests {
    use super::{label, references};
    use crate::gjf::unused_imports::doc_comment_parser::parse;

    #[test]
    fn when_label_with_each_bracket_or_escape_then_returns_the_text_before_its_close() {
        let cases = [
            ("B] c", Some("B")),
            ("]", Some("")),
            (r"\[\]]", Some(r"\[\]")),
            (r"\\]]", Some(r"\\")),
            ("a [B]]", None),
            ("B", None),
            (r"B\]", None),
        ];
        for (text, expected) in cases {
            let label = label(text);

            assert_eq!(label, expected, "{text:?}");
        }
    }

    #[test]
    fn when_references_with_a_markdown_comment_then_returns_the_names_of_its_signatures_and_links()
    {
        let cases: [(&[&str], &[&str], &[&str]); 21] = [
            (
                &[" See [Doc] and [text][Other] but not `[Code]` or \\[1]."],
                &[],
                &["Doc", "Other", "Other"],
            ),
            (&[" [B](https://example.com)"], &[], &[]),
            (&[" [B"], &[], &[]),
            (&[" {@link B} and [C]"], &["{@link B}"], &["B", "C"]),
            (&[" {@link #a(@B int)}"], &[], &[]),
            (&[" [B()]"], &[], &[]),
            (&[" [#a(@B int)] [C]"], &[], &["C"]),
            (&[" [x][#a(@B int)]"], &[], &[]),
            (&[" [B c]"], &[], &[]),
            (&[" [B#f(C d, E<F>)]"], &[], &["B", "C", "E", "F"]),
            (&[r" [B#f(C\[\])]"], &[], &["B", "C"]),
            (&[" [B#f(C[])]"], &[], &[]),
            (&[" [m/B]"], &[], &["B"]),
            (&[" [B][]"], &[], &["B"]),
            (&[" [B][C[]]"], &[], &["B"]),
            (&[" [1][B]"], &[], &["B", "B"]),
            (&[" [B][C d]"], &[], &[]),
            (&[" [B#f(C,", "   D)]"], &[], &["B", "C", "D"]),
            (&[" > [B#f(C,", " > D)]"], &[], &["B", "C", "D"]),
            (&[" [m/#f]"], &[], &[]),
            (&[" a", "   [B]"], &["{@link C#f(D)}"], &["C", "D", "B"]),
        ];
        for (lines, signatures, expected) in cases {
            let lines: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
            let signatures = parse(signatures).expect("javac reads the comment");

            let names = references(&lines, signatures);

            assert_eq!(names, expected, "{lines:?}");
        }
    }

    #[test]
    fn when_references_with_a_second_label_at_the_length_limit_then_returns_the_names_of_the_label_commonmark_reads()
     {
        let cases: [(char, usize, &[&str]); 3] = [
            ('a', 991, &["B", "C", "B", "C"]),
            ('a', 992, &["x", "B", "C"]),
            ('\u{10400}', 991, &["x", "B", "C"]),
        ];
        for (first, more, expected) in cases {
            let label = format!("B#f(C {first}{})", "a".repeat(more));
            let lines = [format!(" [x][{label}]")];

            let names = references(&lines, Vec::new());

            assert_eq!(names, expected, "{first:?} {more}");
        }
    }
}
