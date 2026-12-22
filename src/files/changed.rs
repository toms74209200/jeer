use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

pub fn java_paths(toplevel: &[u8], names: &[u8]) -> Vec<PathBuf> {
    let root = Path::new(OsStr::from_bytes(
        toplevel.strip_suffix(b"\n").unwrap_or(toplevel),
    ));
    names
        .split(|&byte| byte == 0)
        .filter(|name| name.ends_with(b".java"))
        .map(|name| root.join(OsStr::from_bytes(name)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_java_paths_with_the_names_git_reports_then_returns_the_java_ones_under_the_toplevel() {
        type Case<'a> = (&'a [u8], &'a [u8], &'a [&'a [u8]]);
        let cases: [Case; 11] = [
            (b"/r\n", b"", &[]),
            (b"/r\n", b"A.java\0", &[b"/r/A.java"]),
            (
                b"/r\n",
                b"a/B.java\0README.md\0b/c/C.java\0",
                &[b"/r/a/B.java", b"/r/b/c/C.java"],
            ),
            (b"/r\n", b"build.gradle\0a.javax\0", &[]),
            (b"/r", b"A.java\0", &[b"/r/A.java"]),
            (b"/r\n", b"a\nb.java\0", &[b"/r/a\nb.java"]),
            (b"/r\n", b"a\xff.txt\0A.java\0", &[b"/r/A.java"]),
            (
                b"/r\n",
                b"A.java\0a\xff.java\0b\xfe/C.java\0",
                &[b"/r/A.java", b"/r/a\xff.java", b"/r/b\xfe/C.java"],
            ),
            (b"/r\n", b"a\n\xff.java\0", &[b"/r/a\n\xff.java"]),
            (b"/r\xff\n", b"A.java\0", &[b"/r\xff/A.java"]),
            (b"/r\xff", b"a\xfe.java\0", &[b"/r\xff/a\xfe.java"]),
        ];
        for (toplevel, names, expected) in cases {
            let paths = java_paths(toplevel, names);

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
}
