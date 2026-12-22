use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};

pub fn java_paths(working: &Path, toplevel: &[u8], names: &[u8]) -> Vec<PathBuf> {
    let root = Path::new(OsStr::from_bytes(
        toplevel.strip_suffix(b"\n").unwrap_or(toplevel),
    ));
    names
        .split(|&byte| byte == 0)
        .filter(|name| name.ends_with(b".java"))
        .map(|name| {
            let path = root.join(OsStr::from_bytes(name));
            let shared = working
                .components()
                .zip(path.components())
                .take_while(|(above, part)| above == part)
                .count();
            working
                .components()
                .skip(shared)
                .map(|_| Component::ParentDir)
                .chain(path.components().skip(shared))
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_java_paths_with_the_names_git_reports_then_returns_the_java_ones_from_the_toplevel() {
        type Case<'a> = (&'a [u8], &'a [u8], &'a [u8], &'a [&'a [u8]]);
        let cases: [Case; 11] = [
            (b"/r", b"/r\n", b"", &[]),
            (b"/r", b"/r\n", b"A.java\0", &[b"A.java"]),
            (
                b"/r",
                b"/r\n",
                b"a/B.java\0README.md\0b/c/C.java\0",
                &[b"a/B.java", b"b/c/C.java"],
            ),
            (b"/r", b"/r\n", b"build.gradle\0a.javax\0", &[]),
            (b"/r", b"/r", b"A.java\0", &[b"A.java"]),
            (b"/r", b"/r\n", b"a\nb.java\0", &[b"a\nb.java"]),
            (b"/r", b"/r\n", b"a\xff.txt\0A.java\0", &[b"A.java"]),
            (
                b"/r",
                b"/r\n",
                b"A.java\0a\xff.java\0b\xfe/C.java\0",
                &[b"A.java", b"a\xff.java", b"b\xfe/C.java"],
            ),
            (b"/r", b"/r\n", b"a\n\xff.java\0", &[b"a\n\xff.java"]),
            (b"/r\xff", b"/r\xff\n", b"A.java\0", &[b"A.java"]),
            (b"/r\xff", b"/r\xff", b"a\xfe.java\0", &[b"a\xfe.java"]),
        ];
        for (working, toplevel, names, expected) in cases {
            let paths = java_paths(Path::new(OsStr::from_bytes(working)), toplevel, names);

            assert_eq!(
                paths,
                expected
                    .iter()
                    .map(|path| PathBuf::from(OsStr::from_bytes(path)))
                    .collect::<Vec<_>>(),
                "{names:?}"
            );
        }
    }

    #[test]
    fn when_java_paths_with_each_working_directory_then_returns_paths_that_lead_from_there() {
        let cases = [
            ("/r", "/r\n", "A.java", "A.java"),
            ("/r", "/r\n", "a/b/C.java", "a/b/C.java"),
            ("/r/a", "/r\n", "a/B.java", "B.java"),
            ("/r/a", "/r\n", "a/b/C.java", "b/C.java"),
            ("/r/a", "/r\n", "A.java", "../A.java"),
            ("/r/a", "/r\n", "b/C.java", "../b/C.java"),
            ("/r/a", "/r\n", "ab/C.java", "../ab/C.java"),
            ("/r/a/b", "/r\n", "A.java", "../../A.java"),
            ("/r/a/b", "/r\n", "c/b/D.java", "../../c/b/D.java"),
            ("/r/a.java", "/r\n", "b/a.java", "../b/a.java"),
            ("/w/x", "/r\n", "A.java", "../../r/A.java"),
            ("/", "/r\n", "A.java", "r/A.java"),
            ("/", "/\n", "a/B.java", "a/B.java"),
            ("/b", "/\n", "a/B.java", "../a/B.java"),
        ];
        for (working, toplevel, name, expected) in cases {
            let paths = java_paths(Path::new(working), toplevel.as_bytes(), name.as_bytes());

            assert_eq!(
                paths,
                [PathBuf::from(expected)],
                "{name} of {toplevel:?} from {working}"
            );
        }
    }
}
