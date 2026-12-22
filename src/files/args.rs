use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use super::{Files, Mode, Plan, Report, Revision, Selection, Stdin, Targets, Usage};
use crate::cli::{self, Outcome, Response};

pub const STDIN_FORM: &str = "usage: jeer --stdin --profile <profile>\n";
pub const FILE_FORM: &str = "   or: jeer (--profile <profile> | --config <file>) <path>...\n";
pub const CHANGED_FORM: &str =
    "   or: jeer (--profile <profile> | --config <file>) --changed[=<revision>]\n";
pub const CHECK_OPTION: &str =
    "with --check in any form: list what needs formatting, write nothing\n";
pub const DIFF_OPTION: &str =
    "with --diff in any form: print the changes as a unified diff, write nothing\n";
pub const JSON_OPTION: &str =
    "with --check --format=json: report every input in one JSON document instead\n";

const EXCLUSIVE: &str = "--config and --profile exclude each other";

#[derive(PartialEq, Eq)]
enum Flag {
    Check,
    Diff,
    Json,
}

enum Argument<'a> {
    Flag(Flag),
    Option(&'a str),
    Path(&'a OsStr),
}

enum Part {
    Flag(Flag),
    Other(String),
}

fn text(arg: &OsStr) -> Result<&str, String> {
    match arg.to_str() {
        Some(text) => Ok(text),
        None => Err(format!(
            "the argument is not UTF-8: {}",
            arg.as_encoded_bytes().escape_ascii()
        )),
    }
}

fn flag(arg: &OsStr) -> Option<Result<Flag, String>> {
    match arg.as_encoded_bytes() {
        b"--check" => Some(Ok(Flag::Check)),
        b"--diff" => Some(Ok(Flag::Diff)),
        b"--format=json" => Some(Ok(Flag::Json)),
        other if other.starts_with(b"--format=") => {
            Some(text(arg).and_then(|unknown| Err(format!("unknown format: {unknown}"))))
        }
        _ => None,
    }
}

fn argument(arg: &OsStr) -> Result<Argument<'_>, String> {
    match (flag(arg), arg.as_encoded_bytes()) {
        (Some(flag), _) => flag.map(Argument::Flag),
        (None, [b'-', ..]) => text(arg).map(Argument::Option),
        (None, _) => Ok(Argument::Path(arg)),
    }
}

fn mode(flags: &[Flag]) -> Result<Mode, String> {
    let has = |flag| flags.contains(&flag);
    match (has(Flag::Check), has(Flag::Diff), has(Flag::Json)) {
        (false, false, false) => Ok(Mode::Format),
        (true, false, false) => Ok(Mode::Check(Report::Lines)),
        (true, false, true) => Ok(Mode::Check(Report::Json)),
        (false, false, true) => Err("--format needs --check".to_owned()),
        (_, true, false) => Ok(Mode::Check(Report::Diff)),
        (_, true, true) => Err("--diff and --format exclude each other".to_owned()),
    }
}

fn scan(
    args: &[OsString],
    selection: Option<Selection>,
    targets: Targets,
    flags: Vec<Flag>,
) -> Result<(Option<Selection>, Targets, Vec<Flag>), String> {
    let [first, rest @ ..] = args else {
        return Ok((selection, targets, flags));
    };
    match (argument(first)?, rest) {
        (Argument::Flag(flag), _) => scan(
            rest,
            selection,
            targets,
            flags.into_iter().chain([flag]).collect(),
        ),
        (Argument::Option("--profile"), [name, rest @ ..]) => match selection {
            Some(Selection::Configuration(_)) => Err(EXCLUSIVE.to_owned()),
            None | Some(Selection::Profile(_)) => scan(
                rest,
                Some(Selection::Profile(text(name)?.parse()?)),
                targets,
                flags,
            ),
        },
        (Argument::Option("--config"), [path, rest @ ..]) => match selection {
            Some(Selection::Profile(_)) => Err(EXCLUSIVE.to_owned()),
            None | Some(Selection::Configuration(_)) => scan(
                rest,
                Some(Selection::Configuration(PathBuf::from(path))),
                targets,
                flags,
            ),
        },
        (Argument::Option(flag @ ("--profile" | "--config")), []) => {
            Err(format!("{flag} needs a value"))
        }
        (Argument::Option(flag), _) if flag == "--changed" || flag.starts_with("--changed=") => {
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
                    flags,
                ),
            }
        }
        (Argument::Option(other), _) => Err(format!("unknown argument: {other}")),
        (Argument::Path(path), _) => match targets {
            Targets::Paths(paths) => scan(
                rest,
                selection,
                Targets::Paths(paths.into_iter().chain([PathBuf::from(path)]).collect()),
                flags,
            ),
            Targets::Changed(_) => Err("--changed takes no path".to_owned()),
        },
    }
}

pub fn plan(args: &[OsString]) -> Result<Plan, Usage> {
    let usage = |error: String| {
        Err(Usage(format!(
            "jeer: {error}\n{STDIN_FORM}{FILE_FORM}{CHANGED_FORM}{CHECK_OPTION}{DIFF_OPTION}{JSON_OPTION}"
        )))
    };
    if args.iter().any(|arg| arg == "--stdin") {
        let before = std::iter::once(OsStr::new("")).chain(args.iter().map(OsString::as_os_str));
        let parts = args
            .iter()
            .zip(before)
            .map(|(arg, before)| match flag(arg) {
                Some(flag) if before != "--profile" => flag.map(Part::Flag),
                Some(_) | None => text(arg).map(|text| Part::Other(text.to_owned())),
            })
            .collect::<Result<Vec<Part>, String>>();
        let parts = match parts {
            Err(error) => return usage(error),
            Ok(parts) => parts,
        };
        let (flags, texts) =
            parts
                .into_iter()
                .fold((Vec::new(), Vec::new()), |(mut flags, mut texts), part| {
                    match part {
                        Part::Flag(flag) => flags.push(flag),
                        Part::Other(text) => texts.push(text),
                    }
                    (flags, texts)
                });
        let shown = |error: cli::Usage| {
            let shown = Response::from(Outcome::from(error)).stderr;
            Usage(shown + FILE_FORM + CHANGED_FORM + CHECK_OPTION + DIFF_OPTION + JSON_OPTION)
        };
        return match mode(&flags) {
            Err(error) => usage(error),
            Ok(Mode::Format) => cli::plan(&texts)
                .map(|plan| Plan::Stdin(Stdin::Format(plan)))
                .map_err(shown),
            Ok(Mode::Check(Report::Lines)) => cli::plan(&texts)
                .map(|plan| Plan::Stdin(Stdin::Check(plan)))
                .map_err(shown),
            Ok(Mode::Check(Report::Diff)) => cli::plan(&texts)
                .map(|plan| Plan::Stdin(Stdin::Diff(plan)))
                .map_err(shown),
            Ok(Mode::Check(Report::Json)) => {
                let rest: Vec<OsString> = texts
                    .iter()
                    .filter(|text| *text != "--stdin")
                    .map(OsString::from)
                    .collect();
                match scan(&rest, None, Targets::Paths(Vec::new()), Vec::new()) {
                    Err(error) => usage(error),
                    Ok((selection, Targets::Paths(paths), _)) if paths.is_empty() => {
                        match selection {
                            Some(Selection::Profile(profile)) => {
                                Ok(Plan::Stdin(Stdin::Json(profile)))
                            }
                            Some(Selection::Configuration(_)) => {
                                usage("--stdin takes no --config".to_owned())
                            }
                            None => usage("--profile is required".to_owned()),
                        }
                    }
                    Ok((_, Targets::Paths(_) | Targets::Changed(_), _)) => {
                        usage("--stdin takes no other input".to_owned())
                    }
                }
            }
        };
    }
    let scanned = scan(args, None, Targets::Paths(Vec::new()), Vec::new())
        .and_then(|(selection, targets, flags)| Ok((selection, targets, mode(&flags)?)));
    match scanned {
        Ok((_, Targets::Paths(paths), _)) if paths.is_empty() => {
            usage("a path is required".to_owned())
        }
        Ok((None, _, _)) => usage("--profile or --config is required".to_owned()),
        Ok((Some(selection), targets, mode)) => Ok(Plan::Files(Files { selection, targets }, mode)),
        Err(error) => usage(error),
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::ffi::OsStrExt;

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
            let args: Vec<OsString> = order.iter().map(OsString::from).collect();

            let files = match plan(&args) {
                Ok(Plan::Files(files, Mode::Format)) => Some(files),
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
            let args: Vec<OsString> = args.iter().map(OsString::from).collect();

            let files = match plan(&args) {
                Ok(Plan::Files(files, Mode::Format)) => Some(files),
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
            let args: Vec<OsString> = args.iter().map(OsString::from).collect();

            let files = match plan(&args) {
                Ok(Plan::Files(files, Mode::Format)) => Some(files),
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
            let args: Vec<OsString> = order.iter().map(OsString::from).collect();

            let outcome = match plan(&args) {
                Ok(Plan::Stdin(Stdin::Format(plan))) => Some(cli::run(plan, b"class A {}  ")),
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
            let args: Vec<OsString> = args.iter().map(OsString::from).collect();

            let files = match plan(&args) {
                Ok(Plan::Files(files, Mode::Check(Report::Lines))) => Some(files),
                Ok(_) | Err(_) => None,
            };

            assert_eq!(files, Some(Files { selection, targets }), "{args:?}");
        }
    }

    #[test]
    fn when_plan_with_check_and_the_path_of_a_configuration_named_so_then_returns_files_to_format()
    {
        let args = ["--config", "--check", "A.java"].map(OsString::from);

        let files = match plan(&args) {
            Ok(Plan::Files(files, Mode::Format)) => Some(files),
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
            let args: Vec<OsString> = order.iter().map(OsString::from).collect();

            let outcome = match plan(&args) {
                Ok(Plan::Stdin(Stdin::Check(plan))) => Some(cli::run(plan, b"class A {}  ")),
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
    fn when_plan_with_diff_with_or_without_check_beside_paths_then_returns_files_to_compare() {
        let cases: [&[&str]; 3] = [
            &["--diff", "--profile", "whitespace", "A.java"],
            &["--profile", "whitespace", "A.java", "--diff", "--check"],
            &[
                "--check",
                "--diff",
                "--profile",
                "whitespace",
                "A.java",
                "--diff",
            ],
        ];
        for args in cases {
            let args: Vec<OsString> = args.iter().map(OsString::from).collect();

            let files = match plan(&args) {
                Ok(Plan::Files(files, Mode::Check(Report::Diff))) => Some(files),
                Ok(_) | Err(_) => None,
            };

            assert_eq!(
                files,
                Some(Files {
                    selection: Selection::Profile(Profile::Whitespace),
                    targets: Targets::Paths(vec![PathBuf::from("A.java")]),
                }),
                "{args:?}"
            );
        }
    }

    #[test]
    fn when_plan_with_diff_anywhere_beside_stdin_then_returns_the_plan_of_cli_to_compare() {
        let orders: [&[&str]; 3] = [
            &["--diff", "--stdin", "--profile", "whitespace"],
            &["--stdin", "--check", "--profile", "whitespace", "--diff"],
            &["--profile", "whitespace", "--diff", "--stdin", "--diff"],
        ];
        for order in orders {
            let args: Vec<OsString> = order.iter().map(OsString::from).collect();

            let outcome = match plan(&args) {
                Ok(Plan::Stdin(Stdin::Diff(plan))) => Some(cli::run(plan, b"class A {}  ")),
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
    fn when_plan_with_check_as_json_beside_paths_then_returns_files_to_report_as_json() {
        let orders: [&[&str]; 3] = [
            &[
                "--check",
                "--format=json",
                "--profile",
                "whitespace",
                "A.java",
            ],
            &[
                "--format=json",
                "--profile",
                "whitespace",
                "A.java",
                "--check",
            ],
            &[
                "--format=json",
                "--check",
                "--profile",
                "whitespace",
                "--format=json",
                "A.java",
            ],
        ];
        for order in orders {
            let args: Vec<OsString> = order.iter().map(OsString::from).collect();

            let files = match plan(&args) {
                Ok(Plan::Files(files, Mode::Check(Report::Json))) => Some(files),
                Ok(_) | Err(_) => None,
            };

            assert_eq!(
                files,
                Some(Files {
                    selection: Selection::Profile(Profile::Whitespace),
                    targets: Targets::Paths(vec![PathBuf::from("A.java")]),
                }),
                "{order:?}"
            );
        }
    }

    #[test]
    fn when_plan_with_check_as_json_beside_stdin_then_returns_the_profile_to_report_as_json() {
        let orders: [&[&str]; 3] = [
            &[
                "--stdin",
                "--check",
                "--format=json",
                "--profile",
                "whitespace",
            ],
            &[
                "--format=json",
                "--profile",
                "whitespace",
                "--check",
                "--stdin",
            ],
            &[
                "--check",
                "--format=json",
                "--profile",
                "toggle",
                "--stdin",
                "--profile",
                "whitespace",
            ],
        ];
        for order in orders {
            let args: Vec<OsString> = order.iter().map(OsString::from).collect();

            let profile = match plan(&args) {
                Ok(Plan::Stdin(Stdin::Json(profile))) => Some(profile),
                Ok(_) | Err(_) => None,
            };

            assert_eq!(profile, Some(Profile::Whitespace), "{order:?}");
        }
    }

    #[test]
    fn when_plan_with_invalid_arguments_of_any_form_then_returns_usage_with_the_error_and_every_form()
     {
        let cases: [(&[&str], &str); 52] = [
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
            (
                &["--format=json", "--profile", "whitespace", "A.java"],
                "--format needs --check",
            ),
            (
                &["--format=json", "--stdin", "--profile", "whitespace"],
                "--format needs --check",
            ),
            (
                &[
                    "--check",
                    "--format=xml",
                    "--profile",
                    "whitespace",
                    "A.java",
                ],
                "unknown format: --format=xml",
            ),
            (
                &["--check", "--format=", "--profile", "whitespace", "A.java"],
                "unknown format: --format=",
            ),
            (
                &[
                    "--check",
                    "--format=xml",
                    "--profile",
                    "whitespace",
                    "--stdin",
                ],
                "unknown format: --format=xml",
            ),
            (
                &["--format=xml", "--profile", "whitespace", "A.java"],
                "unknown format: --format=xml",
            ),
            (
                &["--check", "--format", "--profile", "whitespace", "A.java"],
                "unknown argument: --format",
            ),
            (
                &["--stdin", "--profile", "--format=json"],
                "unknown profile: --format=json",
            ),
            (
                &["--check", "--format=json", "--stdin"],
                "--profile is required",
            ),
            (
                &["--check", "--format=json", "--stdin", "--profile"],
                "--profile needs a value",
            ),
            (
                &["--check", "--format=json", "--stdin", "--config", "steps"],
                "--stdin takes no --config",
            ),
            (
                &[
                    "--check",
                    "--format=json",
                    "--stdin",
                    "--profile",
                    "whitespace",
                    "A.java",
                ],
                "--stdin takes no other input",
            ),
            (
                &[
                    "--check",
                    "--format=json",
                    "--stdin",
                    "--profile",
                    "whitespace",
                    "--changed",
                ],
                "--stdin takes no other input",
            ),
            (
                &["--check", "--format=json", "--stdin", "--profile", "nope"],
                "unknown profile: nope",
            ),
            (
                &[
                    "--check",
                    "--format=json",
                    "--stdin",
                    "--profile",
                    "whitespace",
                    "--bogus",
                ],
                "unknown argument: --bogus",
            ),
            (&["--check", "--format=json"], "a path is required"),
            (&["--diff"], "a path is required"),
            (
                &["--diff=x", "--profile", "whitespace", "A.java"],
                "unknown argument: --diff=x",
            ),
            (&["--diff", "--stdin"], "--profile is required"),
            (
                &[
                    "--diff",
                    "--format=json",
                    "--profile",
                    "whitespace",
                    "A.java",
                ],
                "--diff and --format exclude each other",
            ),
            (
                &[
                    "--check",
                    "--format=json",
                    "--diff",
                    "--profile",
                    "whitespace",
                    "A.java",
                ],
                "--diff and --format exclude each other",
            ),
            (
                &[
                    "--stdin",
                    "--diff",
                    "--format=json",
                    "--profile",
                    "whitespace",
                ],
                "--diff and --format exclude each other",
            ),
            (
                &["--stdin", "--profile", "--diff"],
                "unknown profile: --diff",
            ),
        ];
        for (args, error) in cases {
            let args: Vec<OsString> = args.iter().map(OsString::from).collect();

            let usage = plan(&args).err().map(Outcome::from);

            assert_eq!(
                usage,
                Some(Outcome::Usage(format!(
                    "jeer: {error}\nusage: jeer --stdin --profile <profile>\n   or: jeer (--profile <profile> | --config <file>) <path>...\n   or: jeer (--profile <profile> | --config <file>) --changed[=<revision>]\nwith --check in any form: list what needs formatting, write nothing\nwith --diff in any form: print the changes as a unified diff, write nothing\nwith --check --format=json: report every input in one JSON document instead\n"
                ))),
                "{args:?}"
            );
        }
    }

    #[test]
    fn when_plan_with_paths_that_are_not_utf8_then_returns_files_with_their_bytes() {
        let path = |bytes: &[u8]| PathBuf::from(OsStr::from_bytes(bytes));
        let cases: [(&[&[u8]], Files); 3] = [
            (
                &[b"--profile", b"whitespace", b"B\xff.java", b"A.java"],
                Files {
                    selection: Selection::Profile(Profile::Whitespace),
                    targets: Targets::Paths(vec![path(b"B\xff.java"), path(b"A.java")]),
                },
            ),
            (
                &[b"\xff-", b"--profile", b"whitespace"],
                Files {
                    selection: Selection::Profile(Profile::Whitespace),
                    targets: Targets::Paths(vec![path(b"\xff-")]),
                },
            ),
            (
                &[b"--config", b"-\xff", b"A.java"],
                Files {
                    selection: Selection::Configuration(path(b"-\xff")),
                    targets: Targets::Paths(vec![path(b"A.java")]),
                },
            ),
        ];
        for (args, expected) in cases {
            let args: Vec<OsString> = args
                .iter()
                .map(|a| OsStr::from_bytes(a).to_owned())
                .collect();

            let files = match plan(&args) {
                Ok(Plan::Files(files, Mode::Format)) => Some(files),
                Ok(_) | Err(_) => None,
            };

            assert_eq!(files, Some(expected), "{args:?}");
        }
    }

    #[test]
    fn when_plan_with_another_argument_that_is_not_utf8_then_returns_usage_with_it_escaped() {
        let cases: [(&[&[u8]], &str); 9] = [
            (&[b"--check", b"--format=\xff", b"A.java"], "--format=\\xff"),
            (
                &[b"--check", b"--format=\xff", b"--stdin"],
                "--format=\\xff",
            ),
            (
                &[b"-\xff", b"--profile", b"whitespace", b"A.java"],
                "-\\xff",
            ),
            (&[b"--profile", b"gj\xff", b"A.java"], "gj\\xff"),
            (
                &[b"--profile", b"whitespace", b"--changed=\xc3\xa9\xff"],
                "--changed=\\xc3\\xa9\\xff",
            ),
            (
                &[b"--stdin", b"--profile", b"whitespace", b"--\xff"],
                "--\\xff",
            ),
            (&[b"--stdin", b"--profile", b"gj\xff"], "gj\\xff"),
            (
                &[b"B\xff.java", b"--stdin", b"--profile", b"whitespace"],
                "B\\xff.java",
            ),
            (
                &[b"--check", b"--stdin", b"--profile", b"a\n\xff"],
                "a\\n\\xff",
            ),
        ];
        for (args, escaped) in cases {
            let args: Vec<OsString> = args
                .iter()
                .map(|a| OsStr::from_bytes(a).to_owned())
                .collect();

            let usage = plan(&args).err().map(Outcome::from);

            assert_eq!(
                usage,
                Some(Outcome::Usage(format!(
                    "jeer: the argument is not UTF-8: {escaped}\nusage: jeer --stdin --profile <profile>\n   or: jeer (--profile <profile> | --config <file>) <path>...\n   or: jeer (--profile <profile> | --config <file>) --changed[=<revision>]\nwith --check in any form: list what needs formatting, write nothing\nwith --diff in any form: print the changes as a unified diff, write nothing\nwith --check --format=json: report every input in one JSON document instead\n"
                ))),
                "{args:?}"
            );
        }
    }
}
