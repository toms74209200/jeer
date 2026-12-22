use std::iter::once;
use std::ops::Range;
use std::path::{Component, Path};

use super::lines::{self, Edit};
use super::name::Name;
use super::verdict::Change;
use crate::cli::Outcome;

const CONTEXT: usize = 3;

struct Hunk {
    first: Edit,
    rest: Vec<Edit>,
}

fn git_name(side: &str, path: &Path) -> String {
    let parts: Vec<&[u8]> = once(side.as_bytes())
        .chain(path.components().filter_map(|part| match part {
            Component::RootDir | Component::CurDir | Component::Prefix(_) => None,
            Component::ParentDir | Component::Normal(_) => {
                Some(part.as_os_str().as_encoded_bytes())
            }
        }))
        .collect();
    let name = parts.join(&b'/');
    let escaped: String = name
        .iter()
        .map(|byte| match byte {
            7 => "\\a".to_owned(),
            8 => "\\b".to_owned(),
            b'\t' => "\\t".to_owned(),
            b'\n' => "\\n".to_owned(),
            11 => "\\v".to_owned(),
            12 => "\\f".to_owned(),
            b'\r' => "\\r".to_owned(),
            b'"' | b'\\' => format!("\\{}", char::from(*byte)),
            b' '..=b'~' => char::from(*byte).to_string(),
            _ => format!("\\{byte:03o}"),
        })
        .collect();
    let end = match name.contains(&b' ') {
        true => "\t",
        false => "",
    };
    match escaped.as_bytes() == name {
        true => format!("{escaped}{end}"),
        false => format!("\"{escaped}\"{end}"),
    }
}

pub fn unified(given: &Name, path: &Path, change: &Change) -> Result<String, String> {
    let source = std::str::from_utf8(&change.source).map_err(|error| {
        format!("jeer: cannot show the changes of {given} as a diff: {error}\n")
    })?;
    let old: Vec<&str> = source.split_inclusive('\n').collect();
    let new: Vec<&str> = change.formatted.split_inclusive('\n').collect();
    let side = |lines: Range<usize>| match lines.is_empty() {
        true => format!("{},0", lines.start),
        false => format!("{},{}", lines.start + 1, lines.len()),
    };
    let edits = lines::edits(&change.source, change.formatted.as_bytes());
    let hunks = edits
        .into_iter()
        .fold(Vec::<Hunk>::new(), |mut hunks, edit| {
            match hunks.last_mut() {
                Some(Hunk { first, rest })
                    if edit.old.start - rest.last().unwrap_or(first).old.end <= 2 * CONTEXT =>
                {
                    rest.push(edit);
                }
                Some(_) | None => hunks.push(Hunk {
                    first: edit,
                    rest: Vec::new(),
                }),
            }
            hunks
        });
    let shown = hunks.iter().flat_map(|Hunk { first, rest }| {
        let last = rest.last().unwrap_or(first);
        let before = first.old.start.min(CONTEXT);
        let after = (old.len() - last.old.end).min(CONTEXT);
        let start = first.old.start - before;
        let end = last.old.end + after;
        let header = format!(
            "@@ -{} +{} @@\n",
            side(start..end),
            side(first.new.start - before..last.new.end + after)
        );
        let edits = || once(first).chain(rest);
        let body = edits()
            .zip(once(start).chain(edits().map(|edit| edit.old.end)))
            .flat_map(|(edit, kept)| {
                [
                    (' ', &old, kept..edit.old.start),
                    ('-', &old, edit.old.clone()),
                    ('+', &new, edit.new.clone()),
                ]
            })
            .chain(once((' ', &old, last.old.end..end)))
            .flat_map(|(mark, lines, range)| {
                lines
                    .iter()
                    .take(range.end)
                    .skip(range.start)
                    .map(move |line| match line.ends_with('\n') {
                        true => format!("{mark}{line}"),
                        false => format!("{mark}{line}\n\\ No newline at end of file\n"),
                    })
            });
        once(header).chain(body).collect::<Vec<String>>()
    });
    let names = format!("--- {}\n+++ {}\n", git_name("a", path), git_name("b", path));
    Ok(once(names).chain(shown).collect())
}

pub fn stdin(source: Vec<u8>, outcome: Outcome) -> Outcome {
    match outcome {
        Outcome::Unchanged(_) => Outcome::Unchanged(String::new()),
        Outcome::Changed(formatted) => {
            let path = Path::new("<stdin>");
            unified(&Name::from(path), path, &Change { source, formatted })
                .map_or_else(Outcome::Internal, Outcome::Changed)
        }
        Outcome::Rejected(_) | Outcome::Usage(_) | Outcome::Internal(_) => outcome,
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    use super::*;

    #[test]
    fn when_unified_with_a_change_then_returns_its_hunks_with_three_lines_around_them() {
        let cases = [
            (
                "x\nb\nc\nd\ne\n",
                "y\nb\nc\nd\ne\n",
                "@@ -1,4 +1,4 @@\n-x\n+y\n b\n c\n d\n",
            ),
            (
                "a\nb\nc\nd\nx\n",
                "a\nb\nc\nd\ny\n",
                "@@ -2,4 +2,4 @@\n b\n c\n d\n-x\n+y\n",
            ),
            (
                "a\nb\nc\nd\ne\nf\ng\nh\n",
                "a\nb\nc\nd\nx\ny\ne\nf\ng\nh\n",
                "@@ -2,6 +2,8 @@\n b\n c\n d\n+x\n+y\n e\n f\n g\n",
            ),
            (
                "x\n1\n2\n3\n4\n5\n6\nx\n",
                "1\n2\n3\n4\n5\n6\ny\nz\n",
                "@@ -1,8 +1,8 @@\n-x\n 1\n 2\n 3\n 4\n 5\n 6\n-x\n+y\n+z\n",
            ),
            (
                "x\n1\n2\n3\n4\n5\n6\n7\nx\n",
                "1\n2\n3\n4\n5\n6\n7\ny\nz\n",
                "@@ -1,4 +1,3 @@\n-x\n 1\n 2\n 3\n@@ -6,4 +5,5 @@\n 5\n 6\n 7\n-x\n+y\n+z\n",
            ),
            (
                "x\n1\n2\n3\n4\n5\n6\nx\n7\n8\n9\nA\nB\nC\nx\n",
                "y\n1\n2\n3\n4\n5\n6\ny\n7\n8\n9\nA\nB\nC\ny\n",
                "@@ -1,15 +1,15 @@\n-x\n+y\n 1\n 2\n 3\n 4\n 5\n 6\n-x\n+y\n 7\n 8\n 9\n A\n B\n C\n-x\n+y\n",
            ),
            (
                "a\nb",
                "a\nb\n",
                "@@ -1,2 +1,2 @@\n a\n-b\n\\ No newline at end of file\n+b\n",
            ),
            (
                "a\nb\n",
                "a\nb",
                "@@ -1,2 +1,2 @@\n a\n-b\n+b\n\\ No newline at end of file\n",
            ),
            (
                "x\nb",
                "y\nb",
                "@@ -1,2 +1,2 @@\n-x\n+y\n b\n\\ No newline at end of file\n",
            ),
            (
                "a\r\n\u{e9}\r\n",
                "a\n\u{e9}\r\n",
                "@@ -1,2 +1,2 @@\n-a\r\n+a\n \u{e9}\r\n",
            ),
            ("", "a\n", "@@ -0,0 +1,1 @@\n+a\n"),
            ("a\n", "", "@@ -1,1 +0,0 @@\n-a\n"),
        ];
        for (source, formatted, hunks) in cases {
            let change = Change {
                source: source.as_bytes().to_vec(),
                formatted: formatted.to_owned(),
            };

            let diff = unified(
                &Name::from(Path::new("./d/A.java")),
                Path::new("d/A.java"),
                &change,
            );

            assert_eq!(
                diff,
                Ok(format!("--- a/d/A.java\n+++ b/d/A.java\n{hunks}")),
                "{source:?} {formatted:?}"
            );
        }
    }

    #[test]
    fn when_unified_with_a_source_that_is_not_utf8_then_returns_an_error_with_the_given_path_escaped()
     {
        let cases: [(&[u8], &[u8], &str); 2] = [
            (
                b"d/A.java",
                b"a\xffb\n",
                "d/A.java as a diff: invalid utf-8 sequence of 1 bytes from index 1",
            ),
            (
                b"d/B\xff.java",
                b"\xe3\x81",
                "d/B\\xff.java as a diff: incomplete utf-8 byte sequence from index 0",
            ),
        ];
        for (path, source, error) in cases {
            let change = Change {
                source: source.to_vec(),
                formatted: "a\n".to_owned(),
            };
            let given = Name::from(Path::new(OsStr::from_bytes(path)));

            let diff = unified(&given, Path::new("own/A.java"), &change);

            assert_eq!(
                diff,
                Err(format!("jeer: cannot show the changes of {error}\n"))
            );
        }
    }

    #[test]
    fn when_git_name_with_each_path_then_returns_it_relative_as_git_writes_it() {
        let cases: [(&[u8], &str); 21] = [
            (b"d/A.java", "a/d/A.java"),
            (b"/d/A.java", "a/d/A.java"),
            (b"./d/./A.java", "a/d/A.java"),
            (b"d//A.java", "a/d/A.java"),
            (b"../d/A.java", "a/../d/A.java"),
            (b"!~.java", "a/!~.java"),
            (b"a b.java", "a/a b.java\t"),
            (b"a b\".java", "\"a/a b\\\".java\"\t"),
            (b"a\"b.java", "\"a/a\\\"b.java\""),
            (b"a\\b.java", "\"a/a\\\\b.java\""),
            (b"a\x07b.java", "\"a/a\\ab.java\""),
            (b"a\x08b.java", "\"a/a\\bb.java\""),
            (b"a\tb.java", "\"a/a\\tb.java\""),
            (b"a\nb.java", "\"a/a\\nb.java\""),
            (b"a\x0bb.java", "\"a/a\\vb.java\""),
            (b"a\x0cb.java", "\"a/a\\fb.java\""),
            (b"a\rb.java", "\"a/a\\rb.java\""),
            (b"a\x01b.java", "\"a/a\\001b.java\""),
            (b"a\x7fb.java", "\"a/a\\177b.java\""),
            (b"B\xff.java", "\"a/B\\377.java\""),
            ("\u{e9}.java".as_bytes(), "\"a/\\303\\251.java\""),
        ];
        for (path, expected) in cases {
            let name = git_name("a", Path::new(OsStr::from_bytes(path)));

            assert_eq!(name, expected);
        }
    }

    #[test]
    fn when_stdin_with_each_outcome_then_returns_a_changed_one_with_the_diff_of_its_text() {
        let cases = [
            (
                Outcome::Unchanged("a\n".to_owned()),
                Outcome::Unchanged(String::new()),
            ),
            (
                Outcome::Changed("b\n".to_owned()),
                Outcome::Changed(
                    "--- a/<stdin>\n+++ b/<stdin>\n@@ -1,1 +1,1 @@\n-a\n+b\n".to_owned(),
                ),
            ),
            (
                Outcome::Rejected("jeer: 1:2: bad\n".to_owned()),
                Outcome::Rejected("jeer: 1:2: bad\n".to_owned()),
            ),
            (
                Outcome::Usage("usage\n".to_owned()),
                Outcome::Usage("usage\n".to_owned()),
            ),
            (
                Outcome::Internal("broke\n".to_owned()),
                Outcome::Internal("broke\n".to_owned()),
            ),
        ];
        for (outcome, expected) in cases {
            let shown = stdin(b"a\n".to_vec(), outcome);

            assert_eq!(shown, expected);
        }
    }

    #[test]
    fn when_stdin_with_a_changed_source_that_is_not_utf8_then_returns_an_internal_error() {
        let shown = stdin(b"\xff".to_vec(), Outcome::Changed("\u{fffd}\n".to_owned()));

        assert_eq!(
            shown,
            Outcome::Internal(
                "jeer: cannot show the changes of <stdin> as a diff: invalid utf-8 sequence of 1 bytes from index 0\n"
                    .to_owned()
            )
        );
    }
}
