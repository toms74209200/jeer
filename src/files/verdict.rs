use std::path::Path;

use super::name::Name;
use super::source;
use crate::cli::Outcome;
use crate::pipeline::Located;

#[derive(Debug, PartialEq, Eq)]
pub enum Verdict<T> {
    Unchanged,
    Changed(T),
    Rejected(String),
    Failed(String),
}

impl<T> Verdict<T> {
    pub fn and_then<U, F>(self, change: F) -> Verdict<U>
    where
        F: FnOnce(T) -> Verdict<U>,
    {
        match self {
            Verdict::Unchanged => Verdict::Unchanged,
            Verdict::Changed(changed) => change(changed),
            Verdict::Rejected(message) => Verdict::Rejected(message),
            Verdict::Failed(message) => Verdict::Failed(message),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Change {
    pub source: Vec<u8>,
    pub formatted: String,
}

pub enum Judged {
    Unchanged,
    Changed(Change),
    Rejected(Located),
    Unread(String),
}

impl Judged {
    pub fn named(self, path: &Path) -> Verdict<Change> {
        match self {
            Judged::Unchanged => Verdict::Unchanged,
            Judged::Changed(change) => Verdict::Changed(change),
            Judged::Rejected(rejection) => {
                Verdict::Rejected(format!("jeer: {}:{rejection}\n", Name::from(path)))
            }
            Judged::Unread(error) => {
                Verdict::Failed(format!("jeer: cannot read {}: {error}\n", Name::from(path)))
            }
        }
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub enum Worst {
    Unchanged,
    Changed,
    Rejected,
    Failed,
}

impl Worst {
    pub fn with(self, report: String) -> Outcome {
        match self {
            Worst::Unchanged => Outcome::Unchanged(report),
            Worst::Changed => Outcome::Changed(report),
            Worst::Rejected => Outcome::Rejected(report),
            Worst::Failed => Outcome::Internal(report),
        }
    }
}

pub fn judge<F>(format: &F, read: Result<Vec<u8>, String>) -> Judged
where
    F: Fn(&str) -> Result<String, Located>,
{
    let formatted = read.map(|bytes| {
        source::decoded(bytes)
            .and_then(|source| format(&source).map(|formatted| (source, formatted)))
    });
    match formatted {
        Err(error) => Judged::Unread(error),
        Ok(Ok((source, formatted))) if formatted == source => Judged::Unchanged,
        Ok(Ok((source, formatted))) => Judged::Changed(Change {
            source: source.into_bytes(),
            formatted,
        }),
        Ok(Err(rejection)) => Judged::Rejected(rejection),
    }
}

pub fn written(path: &Path, write: std::io::Result<()>) -> Verdict<()> {
    match write {
        Ok(()) => Verdict::Changed(()),
        Err(error) => Verdict::Failed(format!(
            "jeer: cannot write {}: {error}\n",
            Name::from(path)
        )),
    }
}

pub fn outcome<T>(verdicts: &[Verdict<T>]) -> Outcome {
    let (worst, report) = verdicts.iter().fold(
        (Worst::Unchanged, String::new()),
        |(worst, report), verdict| match verdict {
            Verdict::Unchanged => (worst, report),
            Verdict::Changed(_) => (worst.max(Worst::Changed), report),
            Verdict::Rejected(message) => (worst.max(Worst::Rejected), report + message),
            Verdict::Failed(message) => (worst.max(Worst::Failed), report + message),
        },
    );
    worst.with(report)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    use super::*;
    use crate::pipeline::Profile;

    #[test]
    fn when_judge_with_each_file_then_returns_its_verdict() {
        let cases = [
            ("class A {}\n", Verdict::Unchanged),
            (
                "class A {}  ",
                Verdict::Changed(Change {
                    source: b"class A {}  ".to_vec(),
                    formatted: "class A {}\n".to_owned(),
                }),
            ),
            ("a\u{ff}\n", Verdict::Unchanged),
        ];
        for (input, expected) in cases {
            let format = Profile::Whitespace.pipeline();

            let verdict =
                judge(&format, Ok(input.as_bytes().to_vec())).named(Path::new("d/A.java"));

            assert_eq!(verdict, expected, "{input:?}");
        }
    }

    #[test]
    fn when_judge_with_invalid_utf8_then_returns_rejected_with_path_line_and_column() {
        let format = Profile::Whitespace.pipeline();

        let verdict = judge(&format, Ok(b"a\n\xff\n".to_vec())).named(Path::new("d/A.java"));

        assert_eq!(
            verdict,
            Verdict::Rejected(
                "jeer: d/A.java:2:1: Encoding error! Spotless uses UTF-8 by default.\n".to_owned()
            )
        );
    }

    #[test]
    fn when_judge_with_a_file_the_profile_rejects_then_returns_rejected_with_path_line_and_column()
    {
        let format = Profile::LexerRoundtrip.pipeline();

        let verdict =
            judge(&format, Ok(b"class A {\n  /* open".to_vec())).named(Path::new("d/A.java"));

        assert_eq!(
            verdict,
            Verdict::Rejected("jeer: d/A.java:2:3: unclosed comment\n".to_owned())
        );
    }

    #[test]
    fn when_judge_with_an_unreadable_file_then_returns_failed_with_path_and_reason() {
        let format = Profile::Whitespace.pipeline();

        let verdict = judge(&format, Err("no access".to_owned())).named(Path::new("d/A.java"));

        assert_eq!(
            verdict,
            Verdict::Failed("jeer: cannot read d/A.java: no access\n".to_owned())
        );
    }

    #[test]
    fn when_judge_with_a_path_that_is_not_one_line_of_utf8_then_returns_its_message_with_it_escaped()
     {
        let cases: [(&[u8], &str); 2] = [
            (b"d/B\xff.java", "d/B\\xff.java"),
            (b"d/a\nb.java", "d/a\\nb.java"),
        ];
        for (path, escaped) in cases {
            let format = Profile::LexerRoundtrip.pipeline();
            let path = Path::new(OsStr::from_bytes(path));

            let rejected = judge(&format, Ok(b"class A {\n  /* open".to_vec())).named(path);
            let unread = judge(&format, Err("no access".to_owned())).named(path);

            assert_eq!(
                (rejected, unread),
                (
                    Verdict::Rejected(format!("jeer: {escaped}:2:3: unclosed comment\n")),
                    Verdict::Failed(format!("jeer: cannot read {escaped}: no access\n")),
                )
            );
        }
    }

    #[test]
    fn when_written_with_each_result_then_returns_changed_or_failed_naming_the_path() {
        let cases: [(&[u8], std::io::Result<()>, Verdict<()>); 4] = [
            (b"d/A.java", Ok(()), Verdict::Changed(())),
            (
                "d/\u{65e5}\u{672c}.java".as_bytes(),
                Err(std::io::Error::other("full")),
                Verdict::Failed("jeer: cannot write d/\u{65e5}\u{672c}.java: full\n".to_owned()),
            ),
            (
                b"d/B\xff.java",
                Err(std::io::Error::other("full")),
                Verdict::Failed("jeer: cannot write d/B\\xff.java: full\n".to_owned()),
            ),
            (
                b"d/a\nb.java",
                Err(std::io::Error::other("full")),
                Verdict::Failed("jeer: cannot write d/a\\nb.java: full\n".to_owned()),
            ),
        ];
        for (path, write, expected) in cases {
            let verdict = written(Path::new(OsStr::from_bytes(path)), write);

            assert_eq!(verdict, expected);
        }
    }

    #[test]
    fn when_and_then_with_each_verdict_then_returns_the_next_verdict_of_a_changed_one_only() {
        let cases = [
            (Verdict::Unchanged, Verdict::Unchanged),
            (
                Verdict::Changed("a"),
                Verdict::Failed("cannot write a".to_owned()),
            ),
            (
                Verdict::Rejected("r".to_owned()),
                Verdict::Rejected("r".to_owned()),
            ),
            (
                Verdict::Failed("f".to_owned()),
                Verdict::Failed("f".to_owned()),
            ),
        ];
        for (verdict, expected) in cases {
            let next: Verdict<()> =
                verdict.and_then(|text| Verdict::Failed(format!("cannot write {text}")));

            assert_eq!(next, expected);
        }
    }

    #[test]
    fn when_outcome_with_verdicts_then_returns_the_worst_with_every_report_in_order() {
        let cases = [
            (Vec::new(), Outcome::Unchanged(String::new())),
            (vec![Verdict::Unchanged], Outcome::Unchanged(String::new())),
            (
                vec![Verdict::Unchanged, Verdict::Changed(())],
                Outcome::Changed(String::new()),
            ),
            (
                vec![Verdict::Rejected("r\n".to_owned()), Verdict::Changed(())],
                Outcome::Rejected("r\n".to_owned()),
            ),
            (
                vec![
                    Verdict::Failed("f\n".to_owned()),
                    Verdict::Rejected("r\n".to_owned()),
                    Verdict::Unchanged,
                ],
                Outcome::Internal("f\nr\n".to_owned()),
            ),
        ];
        for (verdicts, expected) in cases {
            let outcome = outcome(&verdicts);

            assert_eq!(outcome, expected, "{verdicts:?}");
        }
    }
}
