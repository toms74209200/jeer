use std::path::PathBuf;

pub fn java_paths(toplevel: &[u8], names: &[u8]) -> Vec<PathBuf> {
    let root = PathBuf::from(String::from_utf8_lossy(toplevel).trim_end_matches('\n'));
    names
        .split(|&byte| byte == 0)
        .map(String::from_utf8_lossy)
        .filter(|name| name.ends_with(".java"))
        .map(|name| root.join(&*name))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_java_paths_with_the_names_git_reports_then_returns_the_java_ones_under_the_toplevel() {
        let cases: [(&[u8], &[u8], &[&str]); 5] = [
            (b"/r\n", b"", &[]),
            (b"/r\n", b"A.java\0", &["/r/A.java"]),
            (
                b"/r\n",
                b"a/B.java\0README.md\0b/c/C.java\0",
                &["/r/a/B.java", "/r/b/c/C.java"],
            ),
            (b"/r\n", b"build.gradle\0a.javax\0", &[]),
            (b"/r", b"A.java\0", &["/r/A.java"]),
        ];
        for (toplevel, names, expected) in cases {
            let paths = java_paths(toplevel, names);

            assert_eq!(
                paths,
                expected.iter().map(PathBuf::from).collect::<Vec<_>>(),
                "{names:?}"
            );
        }
    }
}
