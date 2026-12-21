use std::path::PathBuf;

use super::{Plan, Request, Usage};
use crate::pipeline::Profile;

pub const USAGE: &str =
    "usage: jeer --profile <profile> <path>...\n   or: jeer --stdin --profile <profile>";

fn scan(
    args: &[String],
    profile: Option<Profile>,
    paths: Vec<PathBuf>,
) -> Result<(Option<Profile>, Vec<PathBuf>), String> {
    match args {
        [] => Ok((profile, paths)),
        [flag, name, rest @ ..] if flag == "--profile" => scan(rest, Some(name.parse()?), paths),
        [flag] if flag == "--profile" => Err("--profile needs a value".to_owned()),
        [other, ..] if other.starts_with('-') => Err(format!("unknown argument: {other}")),
        [path, rest @ ..] => scan(
            rest,
            profile,
            paths.into_iter().chain([PathBuf::from(path)]).collect(),
        ),
    }
}

pub fn plan(args: &[String]) -> Result<Request, Usage> {
    if args.iter().any(|arg| arg == "--stdin") {
        return Ok(Request::Stdin);
    }
    scan(args, None, Vec::new())
        .and_then(|found| match found {
            (_, paths) if paths.is_empty() => Err("a path is required".to_owned()),
            (None, _) => Err("--profile is required".to_owned()),
            (Some(profile), paths) => Ok(Request::Files(Plan { profile, paths })),
        })
        .map_err(|error| Usage(format!("jeer: {error}\n{USAGE}\n")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Outcome;

    #[test]
    fn when_plan_with_a_profile_and_paths_in_any_order_then_returns_files_with_the_paths() {
        let orders: [&[&str]; 3] = [
            &["--profile", "whitespace", "A.java", "b/B.java"],
            &["A.java", "--profile", "whitespace", "b/B.java"],
            &["A.java", "b/B.java", "--profile", "whitespace"],
        ];
        for order in orders {
            let args: Vec<String> = order.iter().map(|a| (*a).to_owned()).collect();

            let request = plan(&args).ok();

            assert_eq!(
                request,
                Some(Request::Files(Plan {
                    profile: Profile::Whitespace,
                    paths: vec![PathBuf::from("A.java"), PathBuf::from("b/B.java")],
                })),
                "{order:?}"
            );
        }
    }

    #[test]
    fn when_plan_with_stdin_anywhere_then_returns_stdin() {
        let cases: [&[&str]; 3] = [
            &["--stdin", "--profile", "whitespace"],
            &["--profile", "whitespace", "--stdin"],
            &["A.java", "--stdin", "--check"],
        ];
        for case in cases {
            let args: Vec<String> = case.iter().map(|a| (*a).to_owned()).collect();

            let request = plan(&args).ok();

            assert_eq!(request, Some(Request::Stdin), "{case:?}");
        }
    }

    #[test]
    fn when_plan_with_invalid_arguments_then_returns_usage_with_the_error_and_the_usage() {
        let cases: [(&[&str], &str); 6] = [
            (&[], "a path is required"),
            (&["--profile", "whitespace"], "a path is required"),
            (&["A.java"], "--profile is required"),
            (&["A.java", "--profile"], "--profile needs a value"),
            (&["--profile", "nope", "A.java"], "unknown profile: nope"),
            (&["--check", "A.java"], "unknown argument: --check"),
        ];
        for (args, error) in cases {
            let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();

            let outcome =
                plan(&args).map_or_else(Outcome::from, |_| Outcome::Unchanged(String::new()));

            assert_eq!(
                outcome,
                Outcome::Usage(format!("jeer: {error}\n{USAGE}\n")),
                "{args:?}"
            );
        }
    }
}
