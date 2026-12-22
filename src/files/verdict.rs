use std::path::Path;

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

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Worst {
    Unchanged,
    Changed,
    Rejected,
    Failed,
}

pub fn judge<F>(format: &F, path: &Path, read: std::io::Result<Vec<u8>>) -> Verdict<String>
where
    F: Fn(&str) -> Result<String, Located>,
{
    match read.map(|bytes| (format(&String::from_utf8_lossy(&bytes)), bytes)) {
        Err(error) => Verdict::Failed(format!("jeer: cannot read {}: {error}\n", path.display())),
        Ok((Ok(formatted), bytes)) if formatted.as_bytes() == bytes => Verdict::Unchanged,
        Ok((Ok(formatted), _)) => Verdict::Changed(formatted),
        Ok((Err(rejection), _)) => {
            Verdict::Rejected(format!("jeer: {}:{rejection}\n", path.display()))
        }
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
    match worst {
        Worst::Unchanged => Outcome::Unchanged(report),
        Worst::Changed => Outcome::Changed(report),
        Worst::Rejected => Outcome::Rejected(report),
        Worst::Failed => Outcome::Internal(report),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::Profile;

    #[test]
    fn when_judge_with_each_file_then_returns_its_verdict() {
        let cases = [
            ("class A {}\n", Verdict::Unchanged),
            ("class A {}  ", Verdict::Changed("class A {}\n".to_owned())),
            ("a\u{ff}\n", Verdict::Unchanged),
        ];
        for (input, expected) in cases {
            let format = Profile::Whitespace.pipeline();

            let verdict = judge(
                &format,
                Path::new("d/A.java"),
                Ok(input.as_bytes().to_vec()),
            );

            assert_eq!(verdict, expected, "{input:?}");
        }
    }

    #[test]
    fn when_judge_with_invalid_utf8_then_returns_it_changed_as_java_decodes_it() {
        let format = Profile::Whitespace.pipeline();

        let verdict = judge(&format, Path::new("A.java"), Ok(b"a\xff\n".to_vec()));

        assert_eq!(verdict, Verdict::Changed("a\u{fffd}\n".to_owned()));
    }

    #[test]
    fn when_judge_with_a_file_the_profile_rejects_then_returns_rejected_with_path_line_and_column()
    {
        let format = Profile::LexerRoundtrip.pipeline();

        let verdict = judge(
            &format,
            Path::new("d/A.java"),
            Ok(b"class A {\n  /* open".to_vec()),
        );

        assert_eq!(
            verdict,
            Verdict::Rejected("jeer: d/A.java:2:3: unclosed comment\n".to_owned())
        );
    }

    #[test]
    fn when_judge_with_an_unreadable_file_then_returns_failed_with_path_and_reason() {
        let format = Profile::Whitespace.pipeline();

        let verdict = judge(
            &format,
            Path::new("d/A.java"),
            Err(std::io::Error::other("no access")),
        );

        assert_eq!(
            verdict,
            Verdict::Failed("jeer: cannot read d/A.java: no access\n".to_owned())
        );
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
