use std::path::PathBuf;

use super::{Files, Plan, Revision, Selection, Targets, Usage};
use crate::cli::{self, Outcome, Response};

pub const STDIN_FORM: &str = "usage: jeer --stdin --profile <profile>\n";
pub const FILE_FORM: &str = "   or: jeer (--profile <profile> | --config <file>) <path>...\n";
pub const CHANGED_FORM: &str =
    "   or: jeer (--profile <profile> | --config <file>) --changed[=<revision>]\n";

const EXCLUSIVE: &str = "--config and --profile exclude each other";

fn scan(
    args: &[String],
    selection: Option<Selection>,
    targets: Targets,
) -> Result<(Option<Selection>, Targets), String> {
    match args {
        [] => Ok((selection, targets)),
        [flag, name, rest @ ..] if flag == "--profile" => match selection {
            Some(Selection::Configuration(_)) => Err(EXCLUSIVE.to_owned()),
            None | Some(Selection::Profile(_)) => {
                scan(rest, Some(Selection::Profile(name.parse()?)), targets)
            }
        },
        [flag, path, rest @ ..] if flag == "--config" => match selection {
            Some(Selection::Profile(_)) => Err(EXCLUSIVE.to_owned()),
            None | Some(Selection::Configuration(_)) => scan(
                rest,
                Some(Selection::Configuration(PathBuf::from(path))),
                targets,
            ),
        },
        [flag] if flag == "--profile" || flag == "--config" => Err(format!("{flag} needs a value")),
        [flag, rest @ ..] if flag == "--changed" || flag.starts_with("--changed=") => {
            let revision = match flag.strip_prefix("--changed=") {
                None => Ok("HEAD"),
                Some(name) if name.is_empty() || name.starts_with('-') => {
                    Err(format!("invalid revision: {flag}"))
                }
                Some(name) => Ok(name),
            }?;
            match targets {
                Targets::Paths(paths) if !paths.is_empty() => {
                    Err("--changed takes no path".to_owned())
                }
                Targets::Paths(_) | Targets::Changed(_) => scan(
                    rest,
                    selection,
                    Targets::Changed(Revision(revision.to_owned())),
                ),
            }
        }
        [other, ..] if other.starts_with('-') => Err(format!("unknown argument: {other}")),
        [path, rest @ ..] => match targets {
            Targets::Paths(paths) => scan(
                rest,
                selection,
                Targets::Paths(paths.into_iter().chain([PathBuf::from(path)]).collect()),
            ),
            Targets::Changed(_) => Err("--changed takes no path".to_owned()),
        },
    }
}

pub fn plan(args: &[String]) -> Result<Plan, Usage> {
    if args.iter().any(|arg| arg == "--stdin") {
        return cli::plan(args).map(Plan::Stdin).map_err(|usage| {
            Usage(Response::from(Outcome::from(usage)).stderr + FILE_FORM + CHANGED_FORM)
        });
    }
    let usage = |error: String| {
        Err(Usage(format!(
            "jeer: {error}\n{STDIN_FORM}{FILE_FORM}{CHANGED_FORM}"
        )))
    };
    match scan(args, None, Targets::Paths(Vec::new())) {
        Ok((_, Targets::Paths(paths))) if paths.is_empty() => {
            usage("a path is required".to_owned())
        }
        Ok((None, _)) => usage("--profile or --config is required".to_owned()),
        Ok((Some(selection), targets)) => Ok(Plan::Files(Files { selection, targets })),
        Err(error) => usage(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::Profile;

    #[test]
    fn when_plan_with_a_profile_and_paths_in_any_order_then_returns_files_with_the_paths() {
        let orders: [&[&str]; 4] = [
            &["--profile", "whitespace", "A.java", "b/B.java"],
            &[
                "--profile",
                "toggle",
                "A.java",
                "--profile",
                "whitespace",
                "b/B.java",
            ],
            &["A.java", "--profile", "whitespace", "b/B.java"],
            &["A.java", "b/B.java", "--profile", "whitespace"],
        ];
        for order in orders {
            let args: Vec<String> = order.iter().map(|a| (*a).to_owned()).collect();

            let files = match plan(&args) {
                Ok(Plan::Files(files)) => Some(files),
                Ok(Plan::Stdin(_)) | Err(_) => None,
            };

            assert_eq!(
                files,
                Some(Files {
                    selection: Selection::Profile(Profile::Whitespace),
                    targets: Targets::Paths(vec![
                        PathBuf::from("A.java"),
                        PathBuf::from("b/B.java")
                    ]),
                }),
                "{order:?}"
            );
        }
    }

    #[test]
    fn when_plan_with_changed_and_a_profile_then_returns_files_changed_since_the_revision() {
        let cases: [(&[&str], &str); 5] = [
            (&["--profile", "whitespace", "--changed"], "HEAD"),
            (&["--changed", "--profile", "whitespace"], "HEAD"),
            (&["--profile", "whitespace", "--changed=main"], "main"),
            (&["--changed=a~1", "--profile", "whitespace"], "a~1"),
            (
                &["--changed=main", "--profile", "whitespace", "--changed"],
                "HEAD",
            ),
        ];
        for (args, revision) in cases {
            let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();

            let files = match plan(&args) {
                Ok(Plan::Files(files)) => Some(files),
                Ok(Plan::Stdin(_)) | Err(_) => None,
            };

            assert_eq!(
                files,
                Some(Files {
                    selection: Selection::Profile(Profile::Whitespace),
                    targets: Targets::Changed(Revision(revision.to_owned())),
                }),
                "{args:?}"
            );
        }
    }

    #[test]
    fn when_plan_with_a_configuration_then_returns_files_with_its_path_beside_the_targets() {
        let cases: [(&[&str], Targets); 4] = [
            (
                &["--config", "a/steps", "A.java"],
                Targets::Paths(vec![PathBuf::from("A.java")]),
            ),
            (
                &["A.java", "--config", "a/steps"],
                Targets::Paths(vec![PathBuf::from("A.java")]),
            ),
            (
                &["--config", "a/steps", "--changed=main"],
                Targets::Changed(Revision("main".to_owned())),
            ),
            (
                &["--config", "b/steps", "--config", "a/steps", "A.java"],
                Targets::Paths(vec![PathBuf::from("A.java")]),
            ),
        ];
        for (args, targets) in cases {
            let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();

            let files = match plan(&args) {
                Ok(Plan::Files(files)) => Some(files),
                Ok(Plan::Stdin(_)) | Err(_) => None,
            };

            assert_eq!(
                files,
                Some(Files {
                    selection: Selection::Configuration(PathBuf::from("a/steps")),
                    targets,
                }),
                "{args:?}"
            );
        }
    }

    #[test]
    fn when_plan_with_stdin_anywhere_then_returns_the_plan_of_cli_that_formats_stdin() {
        let orders: [&[&str]; 2] = [
            &["--stdin", "--profile", "whitespace"],
            &["--profile", "whitespace", "--stdin"],
        ];
        for order in orders {
            let args: Vec<String> = order.iter().map(|a| (*a).to_owned()).collect();

            let outcome = match plan(&args) {
                Ok(Plan::Stdin(plan)) => Some(cli::run(plan, b"class A {}  ")),
                Ok(Plan::Files(_)) | Err(_) => None,
            };

            assert_eq!(
                outcome,
                Some(Outcome::Changed("class A {}\n".to_owned())),
                "{order:?}"
            );
        }
    }

    #[test]
    fn when_plan_with_invalid_arguments_of_any_form_then_returns_usage_with_the_error_and_every_form()
     {
        let cases: [(&[&str], &str); 23] = [
            (&[], "a path is required"),
            (&["--profile", "whitespace"], "a path is required"),
            (&["A.java"], "--profile or --config is required"),
            (&["A.java", "--profile"], "--profile needs a value"),
            (&["--profile", "nope", "A.java"], "unknown profile: nope"),
            (&["--profile", "nope"], "unknown profile: nope"),
            (&["--config", "steps"], "a path is required"),
            (&["A.java", "--config"], "--config needs a value"),
            (
                &["--config", "steps", "--profile", "whitespace", "A.java"],
                "--config and --profile exclude each other",
            ),
            (
                &["--profile", "whitespace", "A.java", "--config", "steps"],
                "--config and --profile exclude each other",
            ),
            (
                &["--config", "steps", "--stdin"],
                "unknown argument: --config",
            ),
            (
                &["--config", "steps", "--changed", "A.java"],
                "--changed takes no path",
            ),
            (&["--check", "A.java"], "unknown argument: --check"),
            (&["--stdin", "--profile", "nope"], "unknown profile: nope"),
            (
                &["A.java", "--stdin", "--profile", "whitespace"],
                "unknown argument: A.java",
            ),
            (&["--profile", "--stdin"], "unknown profile: --stdin"),
            (&["--bogus", "--stdin"], "unknown argument: --bogus"),
            (&["--changed"], "--profile or --config is required"),
            (&["--changed", "--profile", "nope"], "unknown profile: nope"),
            (
                &["--profile", "whitespace", "--changed", "A.java"],
                "--changed takes no path",
            ),
            (
                &["A.java", "--changed=main", "--profile", "whitespace"],
                "--changed takes no path",
            ),
            (
                &["--profile", "whitespace", "--changed="],
                "invalid revision: --changed=",
            ),
            (
                &["--changed=--output=x", "--profile", "whitespace"],
                "invalid revision: --changed=--output=x",
            ),
        ];
        for (args, error) in cases {
            let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();

            let usage = plan(&args).err().map(Outcome::from);

            assert_eq!(
                usage,
                Some(Outcome::Usage(format!(
                    "jeer: {error}\nusage: jeer --stdin --profile <profile>\n   or: jeer (--profile <profile> | --config <file>) <path>...\n   or: jeer (--profile <profile> | --config <file>) --changed[=<revision>]\n"
                ))),
                "{args:?}"
            );
        }
    }
}
