use super::super::javadoc::markdown::texts;
use super::doc_comment_parser::{Members, split};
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

pub(super) fn references(markdown: &str) -> Vec<String> {
    let comment = markdown.replace('\0', "\u{fffd}");
    let backticks: Vec<usize> = comment.match_indices('`').map(|(at, _)| at).collect();
    texts(&comment)
        .into_iter()
        .flat_map(|lines| {
            let content = lines
                .iter()
                .map(|&(from, to)| &comment[from..to])
                .collect::<Vec<&str>>()
                .join("\n");
            let starts = lines
                .iter()
                .scan(0, |next, &(from, to)| {
                    let start = *next;
                    *next += to - from + 1;
                    Some((start, from, &comment[from..to]))
                })
                .flat_map(|(start, from, line)| {
                    line.match_indices('[')
                        .filter(|&(at, _)| {
                            let before =
                                backticks.partition_point(|&backtick| backtick < from + at);
                            before.is_multiple_of(2) && !line[..at].ends_with('\\')
                        })
                        .map(|(at, _)| start + at)
                        .collect::<Vec<usize>>()
                });
            starts
                .filter_map(|at| {
                    let text = label(&content[at + 1..])?;
                    let rest = &content[at + 1 + text.len() + 1..];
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
                    let signature: Vec<u16> =
                        reference.replace(r"\[\]", "[]").encode_utf16().collect();
                    match split(&signature, Members::Optional) {
                        Ok(signature) => signature.into_iter().collect(),
                        Err(Invalid) => Vec::new(),
                    }
                })
                .collect::<Vec<String>>()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{label, references};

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
    fn when_references_with_a_markdown_text_then_returns_the_names_of_its_links() {
        let cases: [(&str, &[&str]); 36] = [
            (
                " See [Doc] and [text][Other] but not `[Code]` or \\[1].",
                &["Doc", "Other", "Other"],
            ),
            (" [B](https://example.com)", &[]),
            (" [B", &[]),
            (" \u{fffc} and [C]", &["C"]),
            (" [B()]", &[]),
            (" [#a(@B int)] [C]", &["C"]),
            (" [x][#a(@B int)]", &[]),
            (" [B c]", &[]),
            (" [B#f(C d, E<F>)]", &["B", "C", "E", "F"]),
            (r" [B#f(C\[\])]", &["B", "C"]),
            (" [B#f(C[])]", &[]),
            (" [m/B]", &["B"]),
            (" [B][]", &["B"]),
            (" [B][C[]]", &["B"]),
            (" [1][B]", &["B", "B"]),
            (" [B][C d]", &[]),
            (" [B#f(C,\n   D)]", &["B", "C", "D"]),
            (" > [B#f(C,\n > D)]", &["B", "C", "D"]),
            (" [m/#f]", &[]),
            (" a\n   [B]", &["B"]),
            (" [B\0] [C] [D\0][] [x][E\0]", &["C"]),
            (" [B#f(C,\n > D)]", &[]),
            (" [B#f(C,\n\n D)]", &[]),
            (" # [B#f(C,\n D)]", &[]),
            (" [B#f(C,\n - D)]", &[]),
            (" - [B#f(C,\n D)]", &["B", "C", "D"]),
            (" [B#f(C,\n     > D)]", &[]),
            (" a\n\n >  [B] [C]\n - b [D]", &["B", "C", "D"]),
            (" a\n\n     [B]\n\n [C]", &["C"]),
            (" `a\n\n b` [B]", &["B"]),
            (" a\n\n     `\n\n b` [B]", &["B"]),
            (" \u{e9}`\u{e9}`\n\n \u{e9} [B]\n \u{e9} [C]", &["B", "C"]),
            (" a\\\n [B]", &["B"]),
            (r" \[B] [C]", &["C"]),
            (" a | b\n ---|---\n [B] | [C]", &["B", "C"]),
            (" a | b\n ---|---\n c | [B#f(C,\n D)] | d", &[]),
        ];
        for (markdown, expected) in cases {
            let names = references(markdown);

            assert_eq!(names, expected, "{markdown:?}");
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
            let markdown = format!(" [x][{label}]");

            let names = references(&markdown);

            assert_eq!(names, expected, "{first:?} {more}");
        }
    }
}
