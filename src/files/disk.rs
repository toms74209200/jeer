use super::Plan;
use super::verdict::{self, Verdict};
use crate::cli::Outcome;

pub fn run(plan: Plan) -> Outcome {
    let format = plan.profile.pipeline();
    let verdicts: Vec<Verdict> = plan
        .paths
        .iter()
        .map(
            |path| match verdict::judge(&format, path, std::fs::read(path)) {
                Verdict::Changed(text) => std::fs::write(path, &text).map_or_else(
                    |error| {
                        Verdict::Failed(format!("jeer: cannot write {}: {error}\n", path.display()))
                    },
                    |()| Verdict::Changed(text),
                ),
                unwritten => unwritten,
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
    fn when_run_with_files_in_a_directory_then_returns_the_report_writing_only_changed_files() {
        let dir = std::env::temp_dir().join(format!("jeer-files-report-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("folder")).expect("create the directory");
        std::fs::write(dir.join("Formatted.java"), "class A {}\n").expect("write a file");
        std::fs::write(dir.join("Spaced.java"), "class A{int x;}\n").expect("write a file");
        std::fs::write(dir.join("Broken.java"), "class A {\n").expect("write a file");
        let readonly = {
            let mut permissions = std::fs::metadata(dir.join("Formatted.java"))
                .expect("read the metadata")
                .permissions();
            permissions.set_readonly(true);
            permissions
        };
        std::fs::set_permissions(dir.join("Formatted.java"), readonly.clone())
            .expect("make the file read-only");
        std::fs::set_permissions(dir.join("Broken.java"), readonly)
            .expect("make the file read-only");
        let plan = Plan {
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

        let outcome = run(plan);

        let files = ["Formatted.java", "Spaced.java", "Broken.java"]
            .map(|name| std::fs::read_to_string(dir.join(name)).expect("read a file"));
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
            files,
            [
                "class A {}\n".to_owned(),
                "class A {\n  int x;\n}\n".to_owned(),
                "class A {\n".to_owned(),
            ]
        );
    }

    #[test]
    fn when_run_with_a_changed_file_that_cannot_be_written_then_returns_internal_with_the_reason() {
        let dir =
            std::env::temp_dir().join(format!("jeer-files-unwritable-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create the directory");
        std::fs::write(dir.join("Spaced.java"), "class A {}  ").expect("write a file");
        let readonly = {
            let mut permissions = std::fs::metadata(dir.join("Spaced.java"))
                .expect("read the metadata")
                .permissions();
            permissions.set_readonly(true);
            permissions
        };
        std::fs::set_permissions(dir.join("Spaced.java"), readonly)
            .expect("make the file read-only");
        let plan = Plan {
            profile: Profile::Whitespace,
            paths: vec![dir.join("Spaced.java")],
        };

        let outcome = run(plan);

        let file = std::fs::read_to_string(dir.join("Spaced.java")).expect("read a file");
        std::fs::remove_file(dir.join("Spaced.java")).expect("remove a file");
        std::fs::remove_dir(&dir).expect("remove the directory");
        assert_eq!(
            outcome,
            Outcome::Internal(format!(
                "jeer: cannot write {}: Permission denied (os error 13)\n",
                dir.join("Spaced.java").display()
            ))
        );
        assert_eq!(file, "class A {}  ");
    }

    #[test]
    fn when_run_with_files_that_format_then_returns_changed_after_writing_them() {
        let dir = std::env::temp_dir().join(format!("jeer-files-changed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create the directory");
        std::fs::write(dir.join("Formatted.java"), "class A {}\n").expect("write a file");
        std::fs::write(dir.join("Spaced.java"), "class A {}  ").expect("write a file");
        let plan = Plan {
            profile: Profile::Whitespace,
            paths: vec![dir.join("Formatted.java"), dir.join("Spaced.java")],
        };

        let outcome = run(plan);

        let file = std::fs::read_to_string(dir.join("Spaced.java")).expect("read a file");
        for name in ["Formatted.java", "Spaced.java"] {
            std::fs::remove_file(dir.join(name)).expect("remove a file");
        }
        std::fs::remove_dir(&dir).expect("remove the directory");
        assert_eq!(outcome, Outcome::Changed(String::new()));
        assert_eq!(file, "class A {}\n");
    }
}
