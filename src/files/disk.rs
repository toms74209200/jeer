use std::fs::{DirEntry, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, fchown};
use std::path::{Path, PathBuf};

use super::verdict::{self, Verdict};
use super::walk::{self, Listing, Unlisted};
use super::{Files, Mode, Selection, Targets, check, configuration, git};
use crate::cli::{Outcome, Response};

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

fn judge_each<T, F>(files: Files, change: F) -> Result<Vec<Verdict<T>>, Outcome>
where
    F: Fn(&Path, String) -> Verdict<T>,
{
    let format = match files.selection {
        Selection::Profile(profile) => profile.pipeline(),
        Selection::Configuration(path) => {
            configuration::parse(&path, std::fs::read(&path))?.pipeline()
        }
    };
    let paths: Vec<Result<PathBuf, Unlisted>> = match files.targets {
        Targets::Paths(paths) => paths
            .into_iter()
            .flat_map(|path| walk::java_files(&list, path))
            .collect(),
        Targets::Changed(revision) => git::changed_paths(&revision)
            .map_err(Outcome::Internal)?
            .into_iter()
            .map(Ok)
            .collect(),
    };
    Ok(paths
        .into_iter()
        .map(|found| {
            let (path, read) = match found {
                Ok(path) => {
                    let read = std::fs::read(&path);
                    (path, read)
                }
                Err(Unlisted { path, error }) => (path, Err(error)),
            };
            verdict::judge(&format, &path, read).and_then(|text| change(&path, text))
        })
        .collect())
}

pub fn run_files(files: Files, mode: Mode) -> Response {
    match mode {
        Mode::Format => judge_each(files, |path, text| {
            replace(path, &text).map_or_else(
                |error| {
                    Verdict::Failed(format!("jeer: cannot write {}: {error}\n", path.display()))
                },
                Verdict::Changed,
            )
        })
        .map_or_else(Response::from, |verdicts| {
            Response::from(verdict::outcome(&verdicts))
        }),
        Mode::Check => judge_each(files, |path, _| {
            Verdict::Changed(path.display().to_string())
        })
        .map_or_else(Response::from, |verdicts| check::files(&verdicts)),
    }
}
