use std::fs::{DirEntry, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, fchown};
use std::path::{Path, PathBuf};

use super::verdict::{self, Verdict};
use super::walk::{self, Listing, Unlisted};
use super::{Files, Selection, Targets, configuration, git};
use crate::cli::Outcome;

fn list(path: &Path) -> std::io::Result<Listing> {
    match std::fs::metadata(path)?.is_dir() {
        false => Ok(Listing::File),
        true => {
            let mut entries = std::fs::read_dir(path)?.collect::<std::io::Result<Vec<_>>>()?;
            entries.sort_by_key(DirEntry::file_name);
            Ok(Listing::Directory {
                real: std::fs::canonicalize(path)?,
                entries: entries.iter().map(DirEntry::path).collect(),
            })
        }
    }
}

fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    let target = std::fs::canonicalize(path)?;
    let mut existing = OpenOptions::new().write(true).open(&target)?;
    let metadata = existing.metadata()?;
    let temporary = target.with_file_name(format!(
        ".jeer-{}-{}.tmp",
        std::process::id(),
        metadata.ino()
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporary)?;
    let discard = |error| match std::fs::remove_file(&temporary) {
        Ok(()) => error,
        Err(left) => std::io::Error::other(format!(
            "{error}; cannot remove {}: {left}",
            temporary.display()
        )),
    };
    file.write_all(text.as_bytes()).map_err(discard)?;
    match metadata.nlink() {
        1 if fchown(&file, Some(metadata.uid()), Some(metadata.gid())).is_ok() => file
            .set_permissions(metadata.permissions())
            .and_then(|()| std::fs::rename(&temporary, &target))
            .map_err(discard),
        _ => {
            existing
                .set_len(0)
                .and_then(|()| existing.write_all(text.as_bytes()))
                .map_err(|error| {
                    std::io::Error::other(format!(
                        "{error}; the whole text is kept in {}",
                        temporary.display()
                    ))
                })?;
            std::fs::remove_file(&temporary).map_err(|left| {
                std::io::Error::other(format!("cannot remove {}: {left}", temporary.display()))
            })
        }
    }
}

fn settle(path: &Path, verdict: Verdict<String>) -> Verdict<()> {
    match verdict {
        Verdict::Unchanged => Verdict::Unchanged,
        Verdict::Changed(text) => replace(path, &text).map_or_else(
            |error| Verdict::Failed(format!("jeer: cannot write {}: {error}\n", path.display())),
            Verdict::Changed,
        ),
        Verdict::Rejected(message) => Verdict::Rejected(message),
        Verdict::Failed(message) => Verdict::Failed(message),
    }
}

pub fn format_in_place(files: Files) -> Outcome {
    let format = match files.selection {
        Selection::Profile(profile) => profile.pipeline(),
        Selection::Configuration(path) => match configuration::parse(&path, std::fs::read(&path)) {
            Ok(spotless) => spotless.pipeline(),
            Err(outcome) => return outcome,
        },
    };
    let paths: Result<Vec<Result<PathBuf, Unlisted>>, String> = match files.targets {
        Targets::Paths(paths) => Ok(paths
            .into_iter()
            .flat_map(|path| walk::java_files(&list, path))
            .collect()),
        Targets::Changed(revision) => {
            git::changed_paths(&revision).map(|paths| paths.into_iter().map(Ok).collect())
        }
    };
    paths.map_or_else(Outcome::Internal, |paths| {
        let verdicts: Vec<Verdict<()>> = paths
            .into_iter()
            .map(|found| {
                let (path, read) = match found {
                    Ok(path) => {
                        let read = std::fs::read(&path);
                        (path, read)
                    }
                    Err(Unlisted { path, error }) => (path, Err(error)),
                };
                settle(&path, verdict::judge(&format, &path, read))
            })
            .collect();
        verdict::outcome(&verdicts)
    })
}
