use super::Files;
use super::verdict::{self, Verdict};
use crate::cli::Outcome;

pub fn format_in_place(files: Files) -> Outcome {
    let format = files.profile.pipeline();
    let verdicts: Vec<Verdict<()>> = files
        .paths
        .iter()
        .map(
            |path| match verdict::judge(&format, path, std::fs::read(path)) {
                Verdict::Unchanged => Verdict::Unchanged,
                Verdict::Changed(text) => std::fs::write(path, text).map_or_else(
                    |error| {
                        Verdict::Failed(format!("jeer: cannot write {}: {error}\n", path.display()))
                    },
                    Verdict::Changed,
                ),
                Verdict::Rejected(message) => Verdict::Rejected(message),
                Verdict::Failed(message) => Verdict::Failed(message),
            },
        )
        .collect();
    verdict::outcome(&verdicts)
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
            paths: [
                "Formatted.java",
                "Spaced.java",
                "Missing.java",
                "folder",
                "Broken.java",
            ]
            .iter()
            .map(|name| dir.join(name))
            .collect(),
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
                 jeer: cannot read {}: Is a directory (os error 21)\n\
                 jeer: {}:1:10: reached end of file while parsing\n",
                dir.join("Missing.java").display(),
                dir.join("folder").display(),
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
    fn when_format_in_place_with_a_changed_file_that_cannot_be_opened_for_writing_then_returns_internal_with_the_reason()
     {
        let running = std::path::PathBuf::from(
            std::env::args_os()
                .next()
                .expect("find the running test binary"),
        );
        let before = std::fs::read(&running).expect("read the running test binary");
        let files = Files {
            profile: Profile::Whitespace,
            paths: vec![running.clone()],
        };

        let outcome = format_in_place(files);

        let after = std::fs::read(&running).expect("read the running test binary");
        assert_eq!(
            outcome,
            Outcome::Internal(format!(
                "jeer: cannot write {}: Text file busy (os error 26)\n",
                running.display()
            ))
        );
        assert!(after == before, "the running test binary changed");
    }

    #[test]
    fn when_format_in_place_with_files_that_format_then_returns_changed_after_writing_them() {
        let dir = std::env::temp_dir().join(format!("jeer-files-changed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create the directory");
        std::fs::write(dir.join("Formatted.java"), "class A {}\n").expect("write a file");
        std::fs::write(dir.join("Spaced.java"), "class A {}  ").expect("write a file");
        let files = Files {
            profile: Profile::Whitespace,
            paths: vec![dir.join("Formatted.java"), dir.join("Spaced.java")],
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
