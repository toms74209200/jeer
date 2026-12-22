use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use super::name::Name;

pub fn java_paths(toplevel: &[u8], names: &[u8]) -> Result<Vec<PathBuf>, String> {
    let decode = |bytes: &[u8]| {
        let path = Path::new(OsStr::from_bytes(bytes));
        match Name::from(path) {
            name @ Name::NotUtf8(_) => Err(format!(
                "jeer: git reported a path that is not UTF-8: {name}\n"
            )),
            Name::OneLine(_) | Name::LineBreak(_) => Ok(path.to_owned()),
        }
    };
    let root = decode(toplevel.strip_suffix(b"\n").unwrap_or(toplevel))?;
    names
        .split(|&byte| byte == 0)
        .filter(|name| name.ends_with(b".java"))
        .map(|name| decode(name).map(|name| root.join(name)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_java_paths_with_the_names_git_reports_then_returns_the_java_ones_under_the_toplevel() {
        let cases: [(&[u8], &[u8], &[&str]); 7] = [
            (b"/r\n", b"", &[]),
            (b"/r\n", b"A.java\0", &["/r/A.java"]),
            (
                b"/r\n",
                b"a/B.java\0README.md\0b/c/C.java\0",
                &["/r/a/B.java", "/r/b/c/C.java"],
            ),
            (b"/r\n", b"build.gradle\0a.javax\0", &[]),
            (b"/r", b"A.java\0", &["/r/A.java"]),
            (b"/r\n", b"a\nb.java\0", &["/r/a\nb.java"]),
            (b"/r\n", b"a\xff.txt\0A.java\0", &["/r/A.java"]),
        ];
        for (toplevel, names, expected) in cases {
            let paths = java_paths(toplevel, names);

            assert_eq!(
                paths,
                Ok(expected.iter().map(PathBuf::from).collect::<Vec<_>>()),
                "{names:?}"
            );
        }
    }

    #[test]
    fn when_java_paths_with_a_name_or_toplevel_not_utf8_then_returns_the_error_naming_it() {
        let cases: [(&[u8], &[u8], &str); 3] = [
            (b"/r\n", b"A.java\0a\xff.java\0", "a\\xff.java"),
            (b"/r\n", b"a\n\xff.java\0", "a\\n\\xff.java"),
            (b"/r\xff\n", b"A.java\0", "/r\\xff"),
        ];
        for (toplevel, names, shown) in cases {
            let paths = java_paths(toplevel, names);

            assert_eq!(
                paths,
                Err(format!(
                    "jeer: git reported a path that is not UTF-8: {shown}\n"
                )),
                "{names:?}"
            );
        }
    }
}
