mod args;
mod changed;
mod check;
mod configuration;
mod disk;
mod git;
mod name;
mod verdict;
mod walk;

use std::path::PathBuf;

use crate::cli::{self, Outcome, Response};
use crate::pipeline::Profile;

pub use args::plan;
pub use disk::run_files;

pub struct Plan {
    mode: Mode,
    source: Source,
}

pub enum Mode {
    Format,
    Check,
}

enum Source {
    Stdin(cli::Plan),
    Files(Files),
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

pub fn run<R, F>(plan: Plan, read_stdin: R, run_files: F) -> Response
where
    R: FnOnce() -> Result<Vec<u8>, String>,
    F: FnOnce(Files, Mode) -> Response,
{
    match plan.source {
        Source::Stdin(stdin_plan) => {
            let outcome = read_stdin().map_or_else(
                |error| Outcome::Internal(format!("jeer: {error}\n")),
                |stdin| cli::run(stdin_plan, &stdin),
            );
            Response::from(match plan.mode {
                Mode::Format => outcome,
                Mode::Check => check::stdin(outcome),
            })
        }
        Source::Files(files) => run_files(files, plan.mode),
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::*;

    #[test]
    fn when_run_with_a_stdin_plan_then_returns_the_response_to_what_it_reads() {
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
                    run(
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
    fn when_run_with_a_files_plan_then_returns_the_response_to_its_files_in_its_mode() {
        let cases: [(&[&str], &str); 2] = [(&[], "formatted"), (&["--check"], "checked")];
        for (check, expected) in cases {
            let args: Vec<OsString> = ["--profile", "whitespace", "A.java"]
                .iter()
                .chain(check)
                .map(OsString::from)
                .collect();

            let response = plan(&args).map_or_else(
                |usage| Response::from(Outcome::from(usage)),
                |plan| {
                    run(
                        plan,
                        || Err("stdin was read".to_owned()),
                        |files, mode| {
                            let done = match mode {
                                Mode::Format => "formatted",
                                Mode::Check => "checked",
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
