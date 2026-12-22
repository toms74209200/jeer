use std::fs::DirEntry;
use std::path::{Path, PathBuf};

use super::verdict::{self, Verdict};
use super::walk::{self, Entry, Listing, Unlisted};
use super::{Files, Targets, git};
use crate::cli::Outcome;

fn list(path: &Path) -> std::io::Result<Listing> {
    match std::fs::metadata(path)?.is_dir() {
        false => Ok(Listing::File),
        true => {
            let mut entries = std::fs::read_dir(path)?.collect::<std::io::Result<Vec<_>>>()?;
            entries.sort_by_key(DirEntry::file_name);
            entries
                .iter()
                .map(|entry| {
                    entry.file_type().map(|kind| match kind.is_dir() {
                        true => Entry::Directory(entry.path()),
                        false => Entry::File(entry.path()),
                    })
                })
                .collect::<std::io::Result<_>>()
                .map(Listing::Directory)
        }
    }
}

fn settle(path: &Path, verdict: Verdict<String>) -> Verdict<()> {
    match verdict {
        Verdict::Unchanged => Verdict::Unchanged,
        Verdict::Changed(text) => std::fs::write(path, text).map_or_else(
            |error| Verdict::Failed(format!("jeer: cannot write {}: {error}\n", path.display())),
            Verdict::Changed,
        ),
        Verdict::Rejected(message) => Verdict::Rejected(message),
        Verdict::Failed(message) => Verdict::Failed(message),
    }
}

pub fn format_in_place(files: Files) -> Outcome {
    let format = files.profile.pipeline();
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
