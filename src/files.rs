mod args;
mod disk;
mod verdict;

use std::path::PathBuf;

use crate::cli::{self, Outcome};
use crate::pipeline::Profile;

pub use args::plan;

pub enum Plan {
    Stdin(cli::Plan),
    Files(Files),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Files {
    profile: Profile,
    paths: Vec<PathBuf>,
}

pub enum Usage {
    Stdin(cli::Usage),
    Files(String),
}

impl From<Usage> for Outcome {
    fn from(usage: Usage) -> Self {
        match usage {
            Usage::Stdin(usage) => Outcome::from(usage),
            Usage::Files(message) => Outcome::Usage(message),
        }
    }
}

pub fn run<R>(plan: Plan, read_stdin: R) -> Outcome
where
    R: FnOnce() -> Result<Vec<u8>, String>,
{
    match plan {
        Plan::Stdin(plan) => read_stdin().map_or_else(
            |error| Outcome::Internal(format!("jeer: {error}\n")),
            |stdin| cli::run(plan, &stdin),
        ),
        Plan::Files(files) => disk::format_in_place(files),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_run_with_a_stdin_plan_then_returns_cli_outcome_of_what_it_reads() {
        let cases = [
            (
                Ok(b"class A {}  ".to_vec()),
                Outcome::Changed("class A {}\n".to_owned()),
            ),
            (
                Err("cannot read stdin: closed".to_owned()),
                Outcome::Internal("jeer: cannot read stdin: closed\n".to_owned()),
            ),
        ];
        for (read, expected) in cases {
            let args: Vec<String> = ["--stdin", "--profile", "whitespace"]
                .iter()
                .map(|a| (*a).to_owned())
                .collect();

            let outcome = plan(&args).map_or_else(Outcome::from, |plan| run(plan, || read));

            assert_eq!(outcome, expected);
        }
    }

    #[test]
    fn when_run_with_a_files_plan_then_returns_their_report_without_reading_stdin() {
        let missing =
            std::env::temp_dir().join(format!("jeer-run-missing-{}.java", std::process::id()));
        let plan = Plan::Files(Files {
            profile: Profile::Whitespace,
            paths: vec![missing.clone()],
        });

        let outcome = run(plan, || Err("stdin was read".to_owned()));

        assert_eq!(
            outcome,
            Outcome::Internal(format!(
                "jeer: cannot read {}: No such file or directory (os error 2)\n",
                missing.display()
            ))
        );
    }
}
