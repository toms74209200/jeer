use super::verdict::{self, Verdict};
use crate::cli::{Outcome, Response};

pub fn stdin(outcome: Outcome) -> Outcome {
    match outcome {
        Outcome::Unchanged(_) => Outcome::Unchanged(String::new()),
        Outcome::Changed(_) => Outcome::Changed("<stdin>\n".to_owned()),
        Outcome::Rejected(_) | Outcome::Usage(_) | Outcome::Internal(_) => outcome,
    }
}

pub fn files(verdicts: &[Verdict<String>]) -> Response {
    let stdout = verdicts
        .iter()
        .filter_map(|verdict| match verdict {
            Verdict::Changed(name) => Some(format!("{name}\n")),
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
    use super::*;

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
        let changed = |name: &str| Verdict::Changed(name.to_owned());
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
