use std::path::PathBuf;

use super::{Files, Mode, Plan, Revision, Selection, Source, Targets, Usage};
use crate::cli::{self, Outcome, Response};

pub const STDIN_FORM: &str = "usage: jeer --stdin --profile <profile>\n";
pub const FILE_FORM: &str = "   or: jeer (--profile <profile> | --config <file>) <path>...\n";
pub const CHANGED_FORM: &str =
    "   or: jeer (--profile <profile> | --config <file>) --changed[=<revision>]\n";
pub const CHECK_OPTION: &str =
    "with --check in any form: list what needs formatting, write nothing\n";

const EXCLUSIVE: &str = "--config and --profile exclude each other";

fn scan(
    args: &[String],
    selection: Option<Selection>,
    targets: Targets,
    mode: Mode,
) -> Result<(Option<Selection>, Targets, Mode), String> {
    match args {
        [] => Ok((selection, targets, mode)),
        [flag, rest @ ..] if flag == "--check" => scan(rest, selection, targets, Mode::Check),
        [flag, name, rest @ ..] if flag == "--profile" => match selection {
            Some(Selection::Configuration(_)) => Err(EXCLUSIVE.to_owned()),
            None | Some(Selection::Profile(_)) => {
                scan(rest, Some(Selection::Profile(name.parse()?)), targets, mode)
            }
        },
        [flag, path, rest @ ..] if flag == "--config" => match selection {
            Some(Selection::Profile(_)) => Err(EXCLUSIVE.to_owned()),
            None | Some(Selection::Configuration(_)) => scan(
                rest,
                Some(Selection::Configuration(PathBuf::from(path))),
                targets,
                mode,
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
                    mode,
                ),
            }
        }
        [other, ..] if other.starts_with('-') => Err(format!("unknown argument: {other}")),
        [path, rest @ ..] => match targets {
            Targets::Paths(paths) => scan(
                rest,
                selection,
                Targets::Paths(paths.into_iter().chain([PathBuf::from(path)]).collect()),
                mode,
            ),
            Targets::Changed(_) => Err("--changed takes no path".to_owned()),
        },
    }
}

pub fn plan(args: &[String]) -> Result<Plan, Usage> {
    if args.iter().any(|arg| arg == "--stdin") {
        let before = std::iter::once("").chain(args.iter().map(String::as_str));
        let (checks, rest): (Vec<_>, Vec<_>) = args
            .iter()
            .cloned()
            .zip(before)
            .partition(|(arg, before)| arg == "--check" && *before != "--profile");
        let args: Vec<String> = rest.into_iter().map(|(arg, _)| arg).collect();
        let mode = match checks.as_slice() {
            [] => Mode::Format,
            [_, ..] => Mode::Check,
        };
        return cli::plan(&args)
            .map(|plan| Plan {
                mode,
                source: Source::Stdin(plan),
            })
            .map_err(|usage| {
                let shown = Response::from(Outcome::from(usage)).stderr;
                Usage(shown + FILE_FORM + CHANGED_FORM + CHECK_OPTION)
            });
    }
    let usage = |error: String| {
        Err(Usage(format!(
            "jeer: {error}\n{STDIN_FORM}{FILE_FORM}{CHANGED_FORM}{CHECK_OPTION}"
        )))
    };
    match scan(args, None, Targets::Paths(Vec::new()), Mode::Format) {
        Ok((_, Targets::Paths(paths), _)) if paths.is_empty() => {
            usage("a path is required".to_owned())
        }
        Ok((None, _, _)) => usage("--profile or --config is required".to_owned()),
        Ok((Some(selection), targets, mode)) => Ok(Plan {
            mode,
            source: Source::Files(Files { selection, targets }),
        }),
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
                Ok(Plan {
                    mode: Mode::Format,
                    source: Source::Files(files),
                }) => Some(files),
                Ok(_) | Err(_) => None,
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
                Ok(Plan {
                    mode: Mode::Format,
                    source: Source::Files(files),
                }) => Some(files),
                Ok(_) | Err(_) => None,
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
                Ok(Plan {
                    mode: Mode::Format,
                    source: Source::Files(files),
                }) => Some(files),
                Ok(_) | Err(_) => None,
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
                Ok(Plan {
                    mode: Mode::Format,
                    source: Source::Stdin(plan),
                }) => Some(cli::run(plan, b"class A {}  ")),
                Ok(_) | Err(_) => None,
            };

            assert_eq!(
                outcome,
                Some(Outcome::Changed("class A {}\n".to_owned())),
                "{order:?}"
            );
        }
    }

    #[test]
    fn when_plan_with_check_anywhere_beside_paths_then_returns_files_to_check() {
        let cases: [(&[&str], Selection, Targets); 5] = [
            (
                &["--check", "--profile", "whitespace", "A.java"],
                Selection::Profile(Profile::Whitespace),
                Targets::Paths(vec![PathBuf::from("A.java")]),
            ),
            (
                &["--profile", "whitespace", "--check", "A.java"],
                Selection::Profile(Profile::Whitespace),
                Targets::Paths(vec![PathBuf::from("A.java")]),
            ),
            (
                &["--config", "steps", "A.java", "--check"],
                Selection::Configuration(PathBuf::from("steps")),
                Targets::Paths(vec![PathBuf::from("A.java")]),
            ),
            (
                &["--check", "--config", "steps", "--changed=main"],
                Selection::Configuration(PathBuf::from("steps")),
                Targets::Changed(Revision("main".to_owned())),
            ),
            (
                &["--check", "A.java", "--profile", "whitespace", "--check"],
                Selection::Profile(Profile::Whitespace),
                Targets::Paths(vec![PathBuf::from("A.java")]),
            ),
        ];
        for (args, selection, targets) in cases {
            let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();

            let files = match plan(&args) {
                Ok(Plan {
                    mode: Mode::Check,
                    source: Source::Files(files),
                }) => Some(files),
                Ok(_) | Err(_) => None,
            };

            assert_eq!(files, Some(Files { selection, targets }), "{args:?}");
        }
    }

    #[test]
    fn when_plan_with_check_and_the_path_of_a_configuration_named_so_then_returns_files_to_format()
    {
        let args = ["--config", "--check", "A.java"].map(str::to_owned);

        let files = match plan(&args) {
            Ok(Plan {
                mode: Mode::Format,
                source: Source::Files(files),
            }) => Some(files),
            Ok(_) | Err(_) => None,
        };

        assert_eq!(
            files,
            Some(Files {
                selection: Selection::Configuration(PathBuf::from("--check")),
                targets: Targets::Paths(vec![PathBuf::from("A.java")]),
            })
        );
    }

    #[test]
    fn when_plan_with_check_anywhere_beside_stdin_then_returns_the_plan_of_cli_to_check() {
        let orders: [&[&str]; 4] = [
            &["--check", "--stdin", "--profile", "whitespace"],
            &["--stdin", "--check", "--profile", "whitespace"],
            &["--profile", "whitespace", "--stdin", "--check"],
            &["--check", "--profile", "whitespace", "--check", "--stdin"],
        ];
        for order in orders {
            let args: Vec<String> = order.iter().map(|a| (*a).to_owned()).collect();

            let outcome = match plan(&args) {
                Ok(Plan {
                    mode: Mode::Check,
                    source: Source::Stdin(plan),
                }) => Some(cli::run(plan, b"class A {}  ")),
                Ok(_) | Err(_) => None,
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
        let cases: [(&[&str], &str); 29] = [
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
            (&["--check"], "a path is required"),
            (&["--check", "A.java"], "--profile or --config is required"),
            (
                &["--check=x", "--profile", "whitespace", "A.java"],
                "unknown argument: --check=x",
            ),
            (&["--check", "--stdin"], "--profile is required"),
            (
                &["--stdin", "--profile", "--check"],
                "unknown profile: --check",
            ),
            (
                &["--profile", "--check", "A.java"],
                "unknown profile: --check",
            ),
            (
                &["--stdin", "--check=x", "--profile", "whitespace"],
                "unknown argument: --check=x",
            ),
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
                    "jeer: {error}\nusage: jeer --stdin --profile <profile>\n   or: jeer (--profile <profile> | --config <file>) <path>...\n   or: jeer (--profile <profile> | --config <file>) --changed[=<revision>]\nwith --check in any form: list what needs formatting, write nothing\n"
                ))),
                "{args:?}"
            );
        }
    }
}
