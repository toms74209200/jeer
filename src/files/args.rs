use std::path::PathBuf;

use super::{Files, Plan, Usage};
use crate::cli;

pub const USAGE: &str = "usage: jeer --profile <profile> <path>...";

enum Form<'a> {
    Stdin,
    Files(Option<&'a str>, Vec<PathBuf>),
}

fn scan<'a>(
    args: &'a [String],
    profile: Option<&'a str>,
    paths: Vec<PathBuf>,
) -> Result<Form<'a>, String> {
    match args {
        [] => Ok(Form::Files(profile, paths)),
        [flag, ..] if flag == "--stdin" => Ok(Form::Stdin),
        [flag, name, rest @ ..] if flag == "--profile" => scan(rest, Some(name), paths),
        [flag] if flag == "--profile" => Err("--profile needs a value".to_owned()),
        [other, ..] if other.starts_with('-') => Err(format!("unknown argument: {other}")),
        [path, rest @ ..] => scan(
            rest,
            profile,
            paths.into_iter().chain([PathBuf::from(path)]).collect(),
        ),
    }
}

pub fn plan(args: &[String]) -> Result<Plan, Usage> {
    let usage = |error: String| Err(Usage::Files(format!("jeer: {error}\n{USAGE}\n")));
    match scan(args, None, Vec::new()) {
        Ok(Form::Stdin) => cli::plan(args).map(Plan::Stdin).map_err(Usage::Stdin),
        Ok(Form::Files(_, paths)) if paths.is_empty() => usage("a path is required".to_owned()),
        Ok(Form::Files(None, _)) => usage("--profile is required".to_owned()),
        Ok(Form::Files(Some(name), paths)) => name
            .parse()
            .map_or_else(usage, |profile| Ok(Plan::Files(Files { profile, paths }))),
        Err(error) => usage(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Outcome;
    use crate::pipeline::Profile;

    #[test]
    fn when_plan_with_a_profile_and_paths_in_any_order_then_returns_files_with_the_paths() {
        let orders: [&[&str]; 3] = [
            &["--profile", "whitespace", "A.java", "b/B.java"],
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
                    profile: Profile::Whitespace,
                    paths: vec![PathBuf::from("A.java"), PathBuf::from("b/B.java")],
                }),
                "{order:?}"
            );
        }
    }

    #[test]
    fn when_plan_with_stdin_then_returns_the_plan_of_cli_that_formats_stdin() {
        let orders: [&[&str]; 2] = [
            &["--stdin", "--profile", "whitespace"],
            &["--profile", "whitespace", "--stdin"],
        ];
        for order in orders {
            let args: Vec<String> = order.iter().map(|a| (*a).to_owned()).collect();

            let outcome = match plan(&args) {
                Ok(Plan::Stdin(plan)) => cli::run(plan, b"class A {}  "),
                Ok(Plan::Files(files)) => Outcome::Internal(format!("{files:?}")),
                Err(usage) => Outcome::from(usage),
            };

            assert_eq!(
                outcome,
                Outcome::Changed("class A {}\n".to_owned()),
                "{order:?}"
            );
        }
    }

    #[test]
    fn when_plan_with_invalid_arguments_then_returns_usage_with_the_error_and_the_usage_of_the_form()
     {
        let cases: [(&[&str], String); 8] = [
            (&[], format!("jeer: a path is required\n{USAGE}\n")),
            (
                &["--profile", "whitespace"],
                format!("jeer: a path is required\n{USAGE}\n"),
            ),
            (
                &["A.java"],
                format!("jeer: --profile is required\n{USAGE}\n"),
            ),
            (
                &["A.java", "--profile"],
                format!("jeer: --profile needs a value\n{USAGE}\n"),
            ),
            (
                &["--profile", "nope", "A.java"],
                format!("jeer: unknown profile: nope\n{USAGE}\n"),
            ),
            (
                &["--check", "A.java"],
                format!("jeer: unknown argument: --check\n{USAGE}\n"),
            ),
            (
                &["--stdin", "--profile", "nope"],
                "jeer: unknown profile: nope\nusage: jeer --stdin --profile <profile>\n".to_owned(),
            ),
            (
                &["A.java", "--stdin", "--profile", "whitespace"],
                "jeer: unknown argument: A.java\nusage: jeer --stdin --profile <profile>\n"
                    .to_owned(),
            ),
        ];
        for (args, expected) in cases {
            let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();

            let usage = plan(&args).err().map(Outcome::from);

            assert_eq!(usage, Some(Outcome::Usage(expected)), "{args:?}");
        }
    }
}
