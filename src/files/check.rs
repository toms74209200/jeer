use std::path::Path;

use super::name::Name;
use super::verdict::{self, Verdict};
use crate::cli::{Outcome, Response};

#[derive(Debug, PartialEq, Eq)]
pub struct Line(String);

pub fn line(path: &Path) -> Verdict<Line> {
    let name = Name::from(path);
    let unlistable = |reason| {
        Verdict::Failed(format!(
            "jeer: cannot list {name} as a file to format: {reason}\n"
        ))
    };
    match &name {
        Name::NotUtf8(_) => unlistable("the path is not UTF-8"),
        Name::LineBreak(_) => unlistable("the path has a line break"),
        Name::OneLine(_) => Verdict::Changed(Line(format!("{name}\n"))),
    }
}

pub fn stdin(outcome: Outcome) -> Outcome {
    match outcome {
        Outcome::Unchanged(_) => Outcome::Unchanged(String::new()),
        Outcome::Changed(_) => Outcome::Changed("<stdin>\n".to_owned()),
        Outcome::Rejected(_) | Outcome::Usage(_) | Outcome::Internal(_) => outcome,
    }
}

impl AsRef<str> for Line {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

pub fn files<T>(verdicts: &[Verdict<T>]) -> Response
where
    T: AsRef<str>,
{
    let stdout = verdicts
        .iter()
        .filter_map(|verdict| match verdict {
            Verdict::Changed(shown) => Some(shown.as_ref()),
            Verdict::Unchanged | Verdict::Rejected(_) | Verdict::Failed(_) => None,
        })
        .collect();
    Response {
        stdout,
        ..Response::from(verdict::outcome(verdicts))
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    use super::*;

    #[test]
    fn when_line_with_a_path_of_one_line_then_returns_it_changed_with_its_line() {
        let cases = [
            ("d/A.java", "d/A.java\n"),
            ("d/a b\\c\t.java", "d/a b\\c\t.java\n"),
            ("d/\u{e9}\u{3042}.java", "d/\u{e9}\u{3042}.java\n"),
        ];
        for (path, expected) in cases {
            let verdict = line(Path::new(path));

            assert_eq!(verdict, Verdict::Changed(Line(expected.to_owned())));
        }
    }

    #[test]
    fn when_line_with_a_path_that_cannot_stand_in_a_line_then_returns_failed_with_it_escaped() {
        let cases: [(&[u8], &str, &str); 5] = [
            (b"d/B\xff.java", "d/B\\xff.java", "the path is not UTF-8"),
            (b"d\xff/B.java", "d\\xff/B.java", "the path is not UTF-8"),
            (b"d/a\nb.java", "d/a\\nb.java", "the path has a line break"),
            (b"d/a\rb.java", "d/a\\rb.java", "the path has a line break"),
            (
                b"d/a\\n\n\xc3\xa9.java",
                "d/a\\\\n\\n\\xc3\\xa9.java",
                "the path has a line break",
            ),
        ];
        for (path, escaped, reason) in cases {
            let verdict = line(Path::new(OsStr::from_bytes(path)));

            assert_eq!(
                verdict,
                Verdict::Failed(format!(
                    "jeer: cannot list {escaped} as a file to format: {reason}\n"
                ))
            );
        }
    }

    #[test]
    fn when_stdin_with_each_outcome_then_returns_it_without_the_formatted_text() {
        let cases = [
            (
                Outcome::Unchanged("a\n".to_owned()),
                Outcome::Unchanged(String::new()),
            ),
            (
                Outcome::Changed("a\n".to_owned()),
                Outcome::Changed("<stdin>\n".to_owned()),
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
            let checked = stdin(outcome);

            assert_eq!(checked, expected);
        }
    }

    #[test]
    fn when_files_with_verdicts_then_returns_the_changed_names_the_errors_and_the_worst_code() {
        let changed = |name: &str| Verdict::Changed(Line(format!("{name}\n")));
        let rejected = || Verdict::Rejected("jeer: R.java:1:2: bad\n".to_owned());
        let failed = || Verdict::Failed("jeer: cannot read F.java: gone\n".to_owned());
        let cases = [
            (vec![], ("", "", 0)),
            (vec![Verdict::Unchanged], ("", "", 0)),
            (
                vec![changed("B.java"), Verdict::Unchanged, changed("A.java")],
                ("B.java\nA.java\n", "", 1),
            ),
            (
                vec![rejected(), changed("A.java")],
                ("A.java\n", "jeer: R.java:1:2: bad\n", 2),
            ),
            (
                vec![changed("A.java"), failed(), rejected(), changed("B.java")],
                (
                    "A.java\nB.java\n",
                    "jeer: cannot read F.java: gone\njeer: R.java:1:2: bad\n",
                    3,
                ),
            ),
        ];
        for (verdicts, (stdout, stderr, code)) in cases {
            let response = files(&verdicts);

            assert_eq!(
                (
                    response.stdout.as_str(),
                    response.stderr.as_str(),
                    response.code
                ),
                (stdout, stderr, code),
                "{verdicts:?}"
            );
        }
    }
}
