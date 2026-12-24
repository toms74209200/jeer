use std::collections::BTreeMap;
use std::fs::{DirEntry, OpenOptions};
use std::hint::black_box;
use std::io::Write;
use std::num::NonZero;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, fchown};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread::{Builder, available_parallelism};

use super::json::{self, Input};
use super::name::Name;
use super::verdict::{self, Judged};
use super::walk::{self, Listing, Unlisted};
use super::{
    Files, Mode, Plan, Report, Selection, Targets, check, configuration, git, series, shown,
};
use crate::cli::{Outcome, Response};
use crate::pipeline::Pipeline;

pub const STACK: usize = 1 << 30;
const BLOCK_WHOSE_RELEASE_RAISES_MMAP_THRESHOLD: usize = (32 << 20) - (64 << 10);
const HEAP_GROWN_IN_ONE_STEP: usize = 24 << 20;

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
    let named = Name::from(temporary.as_path());
    let discard = |error| match std::fs::remove_file(&temporary) {
        Ok(()) => error,
        Err(left) => std::io::Error::other(format!("{error}; cannot remove {named}: {left}")),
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
                    std::io::Error::other(format!("{error}; the whole text is kept in {named}"))
                })?;
            std::fs::remove_file(&temporary)
                .map_err(|left| std::io::Error::other(format!("cannot remove {named}: {left}")))
        }
    }
}

fn judge_each<T, F>(files: Files, report: F) -> Result<Vec<T>, Outcome>
where
    T: Send,
    F: Fn(&Path, Judged) -> T + Sync,
{
    let pipeline: Box<dyn Fn() -> Pipeline + Sync> = match files.selection {
        Selection::Profile(profile) => Box::new(move || profile.clone().pipeline()),
        Selection::Configuration(path) => {
            let spotless = configuration::parse(&path, std::fs::read(&path))?;
            Box::new(move || spotless.clone().pipeline())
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
    let series = series::apart(
        paths
            .into_iter()
            .map(|found| {
                let metadata = found.as_ref().ok().map(std::fs::metadata);
                let inode = metadata.and_then(Result::ok).map(|metadata| metadata.ino());
                (inode, found)
            })
            .collect(),
    );
    let next = AtomicUsize::new(0);
    let done = Mutex::new(BTreeMap::new());
    let work = || {
        let format = pipeline();
        std::iter::from_fn(|| series.get(next.fetch_add(1, Ordering::Relaxed)))
            .flatten()
            .for_each(|(position, found)| {
                let (path, read) = match found {
                    Ok(path) => (path, std::fs::read(path).map_err(|e| e.to_string())),
                    Err(Unlisted { path, error }) => (path, Err(error.to_string())),
                };
                let reported = report(path, verdict::judge(&format, read));
                done.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(*position, reported);
            });
    };
    let helpers = match series.as_slice() {
        [] | [_] => 0,
        several => {
            available_parallelism()
                .map_or(1, NonZero::get)
                .min(several.len())
                - 1
        }
    };
    std::thread::scope(|scope| {
        (0..helpers)
            .map_while(|_| {
                Builder::new()
                    .stack_size(STACK)
                    .spawn_scoped(scope, work)
                    .ok()
            })
            .for_each(drop);
        work();
    });
    Ok(done
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner)
        .into_values()
        .collect())
}

pub fn run<R, F>(plan: Plan, read_stdin: R, run_files: F) -> Response
where
    R: FnOnce() -> Result<Vec<u8>, String>,
    F: FnOnce(Files, Mode) -> Response,
{
    [
        BLOCK_WHOSE_RELEASE_RAISES_MMAP_THRESHOLD,
        HEAP_GROWN_IN_ONE_STEP,
    ]
    .into_iter()
    .map_while(|size| {
        let mut block = Vec::<u8>::new();
        block
            .try_reserve_exact(size)
            .ok()
            .map(|()| black_box(block))
    })
    .for_each(drop);
    super::answer(plan, read_stdin, run_files)
}

pub fn run_files(files: Files, mode: Mode) -> Response {
    match mode {
        Mode::Format => judge_each(files, |path, judged| {
            judged
                .named(path)
                .and_then(|change| verdict::written(path, replace(path, &change.formatted)))
        })
        .map_or_else(Response::from, |verdicts| {
            Response::from(verdict::outcome(&verdicts))
        }),
        Mode::Check(Report::Lines) => judge_each(files, |path, judged| {
            judged.named(path).and_then(|_| check::line(path))
        })
        .map_or_else(Response::from, |verdicts| check::files(&verdicts)),
        Mode::Check(Report::Diff) => judge_each(files, |path, judged| {
            judged.named(path).and_then(|change| {
                shown::shown(
                    path,
                    std::fs::canonicalize(path),
                    std::env::current_dir(),
                    &change,
                )
            })
        })
        .map_or_else(Response::from, |verdicts| {
            check::files(&shown::each_once(verdicts))
        }),
        Mode::Check(Report::Json) => judge_each(files, |path, judged| {
            json::entry(&Input::File(path), judged)
        })
        .map_or_else(Response::from, json::document),
    }
}
