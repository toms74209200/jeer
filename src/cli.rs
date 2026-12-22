mod args;

use args::Invocation;

use crate::pipeline::{Located, Profile};

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Unchanged(String),
    Changed(String),
    Rejected(String),
    Usage(String),
    Internal(String),
}

pub struct Response {
    pub stdout: String,
    pub stderr: String,
    pub code: i32,
}

impl From<Outcome> for Response {
    fn from(outcome: Outcome) -> Self {
        let (stdout, stderr, code) = match outcome {
            Outcome::Unchanged(text) => (text, String::new(), 0),
            Outcome::Changed(text) => (text, String::new(), 1),
            Outcome::Rejected(message) => (String::new(), message, 2),
            Outcome::Usage(message) => (String::new(), message, 4),
            Outcome::Internal(message) => (String::new(), message, 3),
        };
        Response {
            stdout,
            stderr,
            code,
        }
    }
}

pub struct Usage(String);

impl From<Usage> for Outcome {
    fn from(usage: Usage) -> Self {
        Outcome::Usage(usage.0)
    }
}

pub struct Plan {
    profile: Profile,
}

pub fn plan(args: &[String]) -> Result<Plan, Usage> {
    match args::parse(args) {
        Ok(Invocation::FormatStdin(profile)) => Ok(Plan { profile }),
        Err(error) => Err(Usage(format!("jeer: {error}\n{}\n", args::USAGE))),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Judgement {
    Unchanged(String),
    Changed(String),
    Rejected(Located),
}

pub fn judge(plan: Plan, stdin: &[u8]) -> Judgement {
    let source = String::from_utf8_lossy(stdin);
    match plan.profile.pipeline()(&source) {
        Ok(formatted) if formatted.as_bytes() == stdin => Judgement::Unchanged(formatted),
        Ok(formatted) => Judgement::Changed(formatted),
        Err(rejection) => Judgement::Rejected(rejection),
    }
}

pub fn run(plan: Plan, stdin: &[u8]) -> Outcome {
    match judge(plan, stdin) {
        Judgement::Unchanged(text) => Outcome::Unchanged(text),
        Judgement::Changed(text) => Outcome::Changed(text),
        Judgement::Rejected(rejection) => Outcome::Rejected(format!("jeer: {rejection}\n")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::LineColumn;

    #[test]
    fn when_from_with_each_outcome_then_returns_its_streams_and_exit_code() {
        let cases = [
            (Outcome::Unchanged("a\n".to_owned()), ("a\n", "", 0)),
            (Outcome::Changed("b\n".to_owned()), ("b\n", "", 1)),
            (Outcome::Rejected("bad\n".to_owned()), ("", "bad\n", 2)),
            (Outcome::Usage("usage\n".to_owned()), ("", "usage\n", 4)),
            (Outcome::Internal("broke\n".to_owned()), ("", "broke\n", 3)),
        ];
        for (outcome, (stdout, stderr, code)) in cases {
            let response = Response::from(outcome);

            assert_eq!(
                (
                    response.stdout.as_str(),
                    response.stderr.as_str(),
                    response.code
                ),
                (stdout, stderr, code)
            );
        }
    }

    #[test]
    fn when_judge_with_input_the_profile_formats_then_returns_unchanged_or_changed_with_the_text() {
        let cases = [
            (
                "class A {}\n",
                Judgement::Unchanged("class A {}\n".to_owned()),
            ),
            (
                "class A{int x;}\n",
                Judgement::Changed("class A {\n  int x;\n}\n".to_owned()),
            ),
        ];
        for (input, expected) in cases {
            let plan = Plan {
                profile: Profile::Gjf,
            };

            let judgement = judge(plan, input.as_bytes());

            assert_eq!(judgement, expected, "{input:?}");
        }
    }

    #[test]
    fn when_judge_with_input_the_profile_rejects_then_returns_its_location_apart_from_the_message()
    {
        let cases = [
            (
                "class A {\n  int a\u{2022}b = 1;\n}\n",
                Some(LineColumn { line: 2, column: 8 }),
                "illegal character: '\\u2022'",
            ),
            (
                "class A {}\n\u{c}\n",
                None,
                "Cannot invoke \"com.google.common.collect.Range.upperEndpoint()\" because the return value of \"java.util.Map.get(Object)\" is null (...)",
            ),
        ];
        for (input, line_column, message) in cases {
            let plan = Plan {
                profile: Profile::Gjf,
            };

            let judgement = judge(plan, input.as_bytes());

            assert_eq!(
                judgement,
                Judgement::Rejected(Located {
                    line_column,
                    message: message.to_owned(),
                }),
                "{input:?}"
            );
        }
    }

    #[test]
    fn when_run_with_a_profile_then_returns_unchanged_or_changed_with_the_output() {
        let cases = [
            (
                "class A {}\n",
                Outcome::Unchanged("class A {}\n".to_owned()),
            ),
            ("class A {}  ", Outcome::Changed("class A {}\n".to_owned())),
            ("a\r\n", Outcome::Changed("a\n".to_owned())),
            ("a\u{ff}\n", Outcome::Unchanged("a\u{ff}\n".to_owned())),
        ];
        for (input, expected) in cases {
            let args: Vec<String> = ["--stdin", "--profile", "whitespace"]
                .iter()
                .map(|a| (*a).to_owned())
                .collect();

            let outcome =
                plan(&args).map_or_else(Outcome::from, |plan| run(plan, input.as_bytes()));

            assert_eq!(outcome, expected, "{input:?}");
        }
    }

    #[test]
    fn when_run_with_input_the_profile_rejects_then_returns_rejected_with_line_and_column() {
        let cases = [
            ("class A {\n  /* open", "jeer: 2:3: unclosed comment\n"),
            ("é # x", "jeer: 1:3: illegal character: '#'\n"),
        ];
        for (input, message) in cases {
            let args: Vec<String> = ["--stdin", "--profile", "lexer-roundtrip"]
                .iter()
                .map(|a| (*a).to_owned())
                .collect();

            let outcome =
                plan(&args).map_or_else(Outcome::from, |plan| run(plan, input.as_bytes()));

            assert_eq!(outcome, Outcome::Rejected(message.to_owned()), "{input:?}");
        }
    }

    #[test]
    fn when_run_with_invalid_utf8_then_returns_it_changed_as_java_decodes_it() {
        let args: Vec<String> = ["--stdin", "--profile", "whitespace"]
            .iter()
            .map(|a| (*a).to_owned())
            .collect();

        let outcome = plan(&args).map_or_else(Outcome::from, |plan| run(plan, b"a\xff\n"));

        assert_eq!(outcome, Outcome::Changed("a\u{fffd}\n".to_owned()));
    }

    #[test]
    fn when_run_with_invalid_arguments_then_returns_usage_with_the_error_and_the_usage() {
        let cases: [(&[&str], &str); 2] = [
            (
                &["--stdin", "--profile", "nope"],
                "jeer: unknown profile: nope\n",
            ),
            (&["--check"], "jeer: unknown argument: --check\n"),
        ];
        for (args, error) in cases {
            let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();

            let outcome = plan(&args).map_or_else(Outcome::from, |plan| run(plan, b""));

            assert_eq!(
                outcome,
                Outcome::Usage(format!("{error}{}\n", args::USAGE)),
                "{args:?}"
            );
        }
    }
}
