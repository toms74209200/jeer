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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::Profile;

    #[test]
    fn when_format_in_place_with_files_in_a_directory_then_returns_the_report_writing_only_changed_files()
     {
        let dir = std::env::temp_dir().join(format!("jeer-files-report-{}", std::process::id()));
        let past = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        std::fs::create_dir_all(dir.join("folder")).expect("create the directory");
        std::fs::write(dir.join("Formatted.java"), "class A {}\n").expect("write a file");
        std::fs::write(dir.join("Spaced.java"), "class A{int x;}\n").expect("write a file");
        std::fs::write(dir.join("Broken.java"), "class A {\n").expect("write a file");
        for name in ["Formatted.java", "Spaced.java", "Broken.java"] {
            std::fs::File::options()
                .write(true)
                .open(dir.join(name))
                .and_then(|file| file.set_modified(past))
                .expect("date a file in the past");
        }
        let files = Files {
            profile: Profile::Gjf,
            targets: Targets::Paths(
                [
                    "Formatted.java",
                    "Spaced.java",
                    "Missing.java",
                    "folder",
                    "Broken.java",
                ]
                .iter()
                .map(|name| dir.join(name))
                .collect(),
            ),
        };

        let outcome = format_in_place(files);

        let after = ["Formatted.java", "Spaced.java", "Broken.java"].map(|name| {
            let modified = std::fs::metadata(dir.join(name))
                .and_then(|metadata| metadata.modified())
                .expect("read the modification time");
            let text = std::fs::read_to_string(dir.join(name)).expect("read a file");
            (text, modified == past)
        });
        for name in ["Formatted.java", "Spaced.java", "Broken.java"] {
            std::fs::remove_file(dir.join(name)).expect("remove a file");
        }
        std::fs::remove_dir(dir.join("folder")).expect("remove the directory");
        std::fs::remove_dir(&dir).expect("remove the directory");
        assert_eq!(
            outcome,
            Outcome::Internal(format!(
                "jeer: cannot read {}: No such file or directory (os error 2)\n\
                 jeer: {}:1:10: reached end of file while parsing\n",
                dir.join("Missing.java").display(),
                dir.join("Broken.java").display(),
            ))
        );
        assert_eq!(
            after,
            [
                ("class A {}\n".to_owned(), true),
                ("class A {\n  int x;\n}\n".to_owned(), false),
                ("class A {\n".to_owned(), true),
            ]
        );
    }

    #[test]
    fn when_format_in_place_with_a_directory_then_returns_the_report_of_the_java_files_under_it() {
        let dir = std::env::temp_dir().join(format!("jeer-files-walk-{}", std::process::id()));
        let past = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        std::fs::create_dir_all(dir.join("a/b")).expect("create the directories");
        let written = [
            ("A.java", "class A{int x;}\n"),
            ("notes.txt", "class A{int x;}  \n"),
            ("a/Formatted.java", "class A {}\n"),
            ("a/b/Nested.java", "class A{int x;}\n"),
            ("a/b/Broken.java", "class A {\n"),
            ("a/b/B.javax", "class A{int x;}\n"),
        ];
        for (name, text) in written {
            std::fs::write(dir.join(name), text).expect("write a file");
            std::fs::File::options()
                .write(true)
                .open(dir.join(name))
                .and_then(|file| file.set_modified(past))
                .expect("date a file in the past");
        }
        let files = Files {
            profile: Profile::Gjf,
            targets: Targets::Paths(vec![dir.clone(), dir.join("gone")]),
        };

        let outcome = format_in_place(files);

        let after = written.map(|(name, _)| {
            let modified = std::fs::metadata(dir.join(name))
                .and_then(|metadata| metadata.modified())
                .expect("read the modification time");
            let text = std::fs::read_to_string(dir.join(name)).expect("read a file");
            (name, text, modified == past)
        });
        for (name, _) in written {
            std::fs::remove_file(dir.join(name)).expect("remove a file");
        }
        for name in ["a/b", "a", ""] {
            std::fs::remove_dir(dir.join(name)).expect("remove a directory");
        }
        assert_eq!(
            outcome,
            Outcome::Internal(format!(
                "jeer: {}:1:10: reached end of file while parsing\n\
                 jeer: cannot read {}: No such file or directory (os error 2)\n",
                dir.join("a/b/Broken.java").display(),
                dir.join("gone").display(),
            ))
        );
        assert_eq!(
            after,
            [
                ("A.java", "class A {\n  int x;\n}\n".to_owned(), false),
                ("notes.txt", "class A{int x;}  \n".to_owned(), true),
                ("a/Formatted.java", "class A {}\n".to_owned(), true),
                (
                    "a/b/Nested.java",
                    "class A {\n  int x;\n}\n".to_owned(),
                    false
                ),
                ("a/b/Broken.java", "class A {\n".to_owned(), true),
                ("a/b/B.javax", "class A{int x;}\n".to_owned(), true),
            ]
        );
    }

    #[test]
    fn when_settle_with_a_changed_text_whose_directory_is_missing_then_returns_failed_with_the_path()
     {
        let missing =
            std::env::temp_dir().join(format!("jeer-settle-missing-{}", std::process::id()));
        let path = missing.join("A.java");

        let verdict = settle(&path, Verdict::Changed("class A {}\n".to_owned()));

        let message = match verdict {
            Verdict::Failed(message) => Some(message),
            Verdict::Unchanged | Verdict::Changed(()) | Verdict::Rejected(_) => None,
        };
        assert!(
            message.as_deref().is_some_and(|message| message
                .starts_with(&format!("jeer: cannot write {}: ", path.display()))
                && message.ends_with('\n')),
            "{message:?}"
        );
        assert!(!missing.exists(), "the directory was created");
    }

    #[test]
    fn when_format_in_place_with_files_that_format_then_returns_changed_after_writing_them() {
        let dir = std::env::temp_dir().join(format!("jeer-files-changed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create the directory");
        std::fs::write(dir.join("Formatted.java"), "class A {}\n").expect("write a file");
        std::fs::write(dir.join("Spaced.java"), "class A {}  ").expect("write a file");
        let files = Files {
            profile: Profile::Whitespace,
            targets: Targets::Paths(vec![dir.join("Formatted.java"), dir.join("Spaced.java")]),
        };

        let outcome = format_in_place(files);

        let file = std::fs::read_to_string(dir.join("Spaced.java")).expect("read a file");
        for name in ["Formatted.java", "Spaced.java"] {
            std::fs::remove_file(dir.join(name)).expect("remove a file");
        }
        std::fs::remove_dir(&dir).expect("remove the directory");
        assert_eq!(outcome, Outcome::Changed(String::new()));
        assert_eq!(file, "class A {}\n");
    }
}
