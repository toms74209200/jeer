use std::path::PathBuf;
use std::process::Command;

use super::Revision;
use super::changed;

pub fn changed_paths(revision: &Revision) -> Result<Vec<PathBuf>, String> {
    let working = std::env::current_dir()
        .map_err(|error| format!("jeer: cannot find the working directory: {error}\n"))?;
    let git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .output()
            .map_err(|error| format!("jeer: cannot run git: {error}\n"))
            .and_then(|output| match output.status.success() {
                true => Ok(output.stdout),
                false => Err(format!(
                    "jeer: git {} failed: {}\n",
                    args.join(" "),
                    String::from_utf8_lossy(&output.stderr).trim_end()
                )),
            })
    };
    let toplevel = git(&["rev-parse", "--show-toplevel"])?;
    let names = git(&[
        "diff",
        "--name-only",
        "--no-relative",
        "-z",
        "--diff-filter=d",
        &revision.0,
        "--",
    ])?;
    Ok(changed::java_paths(&working, &toplevel, &names))
}
