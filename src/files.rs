mod args;
mod changed;
mod check;
mod configuration;
mod diff;
mod disk;
mod git;
mod json;
mod lines;
mod name;
mod series;
mod shown;
mod source;
mod verdict;
mod walk;

use std::path::PathBuf;

use crate::cli::{self, Judgement, Outcome, Response};
use crate::pipeline::Profile;
use json::Input;
use verdict::{Change, Judged};

pub use args::plan;
pub use disk::{STACK, run, run_files};

pub enum Plan {
    Stdin(cli::Plan, Mode),
    Files(Files, Mode),
}

pub enum Mode {
    Format,
    Check(Report),
}

pub enum Report {
    Lines,
    Diff,
    Json,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Files {
    selection: Selection,
    targets: Targets,
}

#[derive(Debug, PartialEq, Eq)]
enum Selection {
    Profile(Profile),
    Configuration(PathBuf),
}

#[derive(Debug, PartialEq, Eq)]
enum Targets {
    Paths(Vec<PathBuf>),
    Changed(Revision),
}

#[derive(Debug, PartialEq, Eq)]
struct Revision(String);

pub struct Usage(String);

impl From<Usage> for Outcome {
    fn from(usage: Usage) -> Self {
        Outcome::Usage(usage.0)
    }
}

fn answer<R, F>(plan: Plan, read_stdin: R, run_files: F) -> Response
where
    R: FnOnce() -> Result<Vec<u8>, String>,
    F: FnOnce(Files, Mode) -> Response,
{
    let respond = |plan, read: Result<Vec<u8>, String>, report: fn(String, Outcome) -> Outcome| {
        Response::from(match read.map(source::decoded) {
            Err(error) => Outcome::Internal(format!("jeer: {error}\n")),
            Ok(Err(rejection)) => Outcome::Rejected(format!("jeer: {rejection}\n")),
            Ok(Ok(source)) => {
                let outcome = cli::run(plan, source.as_ref());
                report(source, outcome)
            }
        })
    };
    match plan {
        Plan::Stdin(plan, Mode::Format) => respond(plan, read_stdin(), |_, outcome| outcome),
        Plan::Stdin(plan, Mode::Check(Report::Lines)) => {
            respond(plan, read_stdin(), |_, outcome| check::stdin(outcome))
        }
        Plan::Stdin(plan, Mode::Check(Report::Diff)) => respond(plan, read_stdin(), diff::stdin),
        Plan::Stdin(plan, Mode::Check(Report::Json)) => {
            let judged = match read_stdin().map(source::decoded) {
                Err(error) => Judged::Unread(error),
                Ok(Err(rejection)) => Judged::Rejected(rejection),
                Ok(Ok(source)) => match cli::judge(plan, source.as_ref()) {
                    Judgement::Unchanged(_) => Judged::Unchanged,
                    Judgement::Changed(formatted) => Judged::Changed(Change { source, formatted }),
                    Judgement::Rejected(rejection) => Judged::Rejected(rejection),
                },
            };
            json::document(vec![json::entry(&Input::Stdin, judged)])
        }
        Plan::Files(files, mode) => run_files(files, mode),
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::*;

    #[test]
    fn when_answer_with_a_stdin_plan_then_returns_the_response_to_what_it_reads() {
        let cases = [
            (
                vec![],
                Ok(b"class A {}  ".to_vec()),
                ("class A {}\n", "", 1),
            ),
            (
                vec![],
                Ok(b"class A {}\n".to_vec()),
                ("class A {}\n", "", 0),
            ),
            (
                vec![],
                Err("cannot read stdin: closed".to_owned()),
                ("", "jeer: cannot read stdin: closed\n", 3),
            ),
            (
                vec!["--check"],
                Ok(b"class A {}  ".to_vec()),
                ("<stdin>\n", "", 1),
            ),
            (vec!["--check"], Ok(b"class A {}\n".to_vec()), ("", "", 0)),
            (
                vec!["--check"],
                Err("cannot read stdin: closed".to_owned()),
                ("", "jeer: cannot read stdin: closed\n", 3),
            ),
            (
                vec!["--diff"],
                Ok(b"class A {}  ".to_vec()),
                (
                    "--- a/<stdin>\n+++ b/<stdin>\n@@ -1,1 +1,1 @@\n-class A {}  \n\\ No newline at end of file\n+class A {}\n",
                    "",
                    1,
                ),
            ),
            (vec!["--diff"], Ok(b"class A {}\n".to_vec()), ("", "", 0)),
            (
                vec!["--diff", "--profile", "lexer-roundtrip"],
                Ok(b"class A {\n  /* open".to_vec()),
                ("", "jeer: 2:3: unclosed comment\n", 2),
            ),
            (
                vec!["--diff"],
                Err("cannot read stdin: closed".to_owned()),
                ("", "jeer: cannot read stdin: closed\n", 3),
            ),
            (
                vec!["--check", "--format=json"],
                Ok(b"class A {}\n".to_vec()),
                (
                    "{\"inputs\":[\n{\"stdin\":true,\"status\":\"unchanged\"}\n]}\n",
                    "",
                    0,
                ),
            ),
            (
                vec!["--check", "--format=json"],
                Ok(b"class A {}  ".to_vec()),
                (
                    "{\"inputs\":[\n{\"stdin\":true,\"status\":\"changed\",\"changes\":[{\"start_line\":1,\"line_count\":1,\"formatted_start_line\":1,\"formatted_line_count\":1}]}\n]}\n",
                    "",
                    1,
                ),
            ),
            (
                vec!["--check", "--format=json", "--profile", "lexer-roundtrip"],
                Ok(b"class A {\n  /* open".to_vec()),
                (
                    "{\"inputs\":[\n{\"stdin\":true,\"status\":\"rejected\",\"line\":2,\"column\":3,\"message\":\"unclosed comment\"}\n]}\n",
                    "",
                    2,
                ),
            ),
            (
                vec!["--check", "--format=json"],
                Err("cannot read stdin: closed".to_owned()),
                (
                    "{\"inputs\":[\n{\"stdin\":true,\"status\":\"failed\",\"message\":\"cannot read stdin: closed\"}\n]}\n",
                    "",
                    3,
                ),
            ),
        ];
        for (check, read, (stdout, stderr, code)) in cases {
            let args: Vec<OsString> = ["--stdin", "--profile", "whitespace"]
                .iter()
                .chain(&check)
                .map(OsString::from)
                .collect();

            let response = plan(&args).map_or_else(
                |usage| Response::from(Outcome::from(usage)),
                |plan| {
                    answer(
                        plan,
                        || read,
                        |_, _| Response::from(Outcome::Internal("files were run".to_owned())),
                    )
                },
            );

            assert_eq!(
                (
                    response.stdout.as_str(),
                    response.stderr.as_str(),
                    response.code
                ),
                (stdout, stderr, code),
                "{check:?}"
            );
        }
    }

    #[test]
    fn when_answer_with_stdin_that_is_not_utf8_then_returns_it_rejected_in_every_mode() {
        let line = "jeer: 2:6: Encoding error! Spotless uses UTF-8 by default.\n";
        let object = "{\"inputs\":[\n{\"stdin\":true,\"status\":\"rejected\",\"line\":2,\"column\":6,\"message\":\"Encoding error! Spotless uses UTF-8 by default.\"}\n]}\n";
        let cases: [(&[&str], _); 4] = [
            (&[], ("", line, 2)),
            (&["--check"], ("", line, 2)),
            (&["--diff"], ("", line, 2)),
            (&["--check", "--format=json"], (object, "", 2)),
        ];
        for (check, (stdout, stderr, code)) in cases {
            let args: Vec<OsString> = ["--stdin", "--profile", "gjf"]
                .iter()
                .chain(check)
                .map(OsString::from)
                .collect();

            let response = plan(&args).map_or_else(
                |usage| Response::from(Outcome::from(usage)),
                |plan| {
                    answer(
                        plan,
                        || Ok(b"class A {\n  // \xff\n}\n".to_vec()),
                        |_, _| Response::from(Outcome::Internal("files were run".to_owned())),
                    )
                },
            );

            assert_eq!(
                (
                    response.stdout.as_str(),
                    response.stderr.as_str(),
                    response.code
                ),
                (stdout, stderr, code),
                "{check:?}"
            );
        }
    }

    #[test]
    fn when_answer_with_a_files_plan_then_returns_the_response_to_its_files_in_its_mode() {
        let cases: [(&[&str], &str); 4] = [
            (&[], "formatted"),
            (&["--check"], "checked"),
            (&["--diff"], "compared"),
            (&["--check", "--format=json"], "checked as JSON"),
        ];
        for (check, expected) in cases {
            let args: Vec<OsString> = ["--profile", "whitespace", "A.java"]
                .iter()
                .chain(check)
                .map(OsString::from)
                .collect();

            let response = plan(&args).map_or_else(
                |usage| Response::from(Outcome::from(usage)),
                |plan| {
                    answer(
                        plan,
                        || Err("stdin was read".to_owned()),
                        |files, mode| {
                            let done = match mode {
                                Mode::Format => "formatted",
                                Mode::Check(Report::Lines) => "checked",
                                Mode::Check(Report::Diff) => "compared",
                                Mode::Check(Report::Json) => "checked as JSON",
                            };
                            Response::from(Outcome::Changed(format!("{done} {:?}", files.targets)))
                        },
                    )
                },
            );

            assert_eq!(
                (
                    response.stdout.as_str(),
                    response.stderr.as_str(),
                    response.code
                ),
                (format!("{expected} Paths([\"A.java\"])").as_str(), "", 1)
            );
        }
    }
}
