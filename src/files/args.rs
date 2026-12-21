use std::path::PathBuf;

use super::{Files, Plan, Usage};
use crate::cli::{self, Outcome, Response};

pub const STDIN_FORM: &str = "usage: jeer --stdin --profile <profile>\n";
pub const FILE_FORM: &str = "   or: jeer --profile <profile> <path>...\n";

fn scan<'a>(
    args: &'a [String],
    profile: Option<&'a str>,
    paths: Vec<PathBuf>,
) -> Result<(Option<&'a str>, Vec<PathBuf>), String> {
    match args {
        [] => Ok((profile, paths)),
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
    if args.iter().any(|arg| arg == "--stdin") {
        return cli::plan(args)
            .map(Plan::Stdin)
            .map_err(|usage| Usage(Response::from(Outcome::from(usage)).stderr + FILE_FORM));
    }
    let usage = |error: String| Err(Usage(format!("jeer: {error}\n{STDIN_FORM}{FILE_FORM}")));
    match scan(args, None, Vec::new()) {
        Ok((_, paths)) if paths.is_empty() => usage("a path is required".to_owned()),
        Ok((None, _)) => usage("--profile is required".to_owned()),
        Ok((Some(name), paths)) => name
            .parse()
            .map_or_else(usage, |profile| Ok(Plan::Files(Files { profile, paths }))),
        Err(error) => usage(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn when_plan_with_invalid_arguments_of_either_form_then_returns_usage_with_the_error_and_both_forms()
     {
        let cases: [(&[&str], &str); 10] = [
            (&[], "a path is required"),
            (&["--profile", "whitespace"], "a path is required"),
            (&["A.java"], "--profile is required"),
            (&["A.java", "--profile"], "--profile needs a value"),
            (&["--profile", "nope", "A.java"], "unknown profile: nope"),
            (&["--check", "A.java"], "unknown argument: --check"),
            (&["--stdin", "--profile", "nope"], "unknown profile: nope"),
            (
                &["A.java", "--stdin", "--profile", "whitespace"],
                "unknown argument: A.java",
            ),
            (&["--profile", "--stdin"], "unknown profile: --stdin"),
            (&["--bogus", "--stdin"], "unknown argument: --bogus"),
        ];
        for (args, error) in cases {
            let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();

            let usage = plan(&args).err().map(Outcome::from);

            assert_eq!(
                usage,
                Some(Outcome::Usage(format!(
                    "jeer: {error}\nusage: jeer --stdin --profile <profile>\n   or: jeer --profile <profile> <path>...\n"
                ))),
                "{args:?}"
            );
        }
    }
}
