use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub enum Listing {
    File,
    Directory {
        real: PathBuf,
        entries: Vec<PathBuf>,
    },
}

pub struct Unlisted {
    pub path: PathBuf,
    pub error: std::io::Error,
}

fn java_files_under<L>(
    list: &L,
    real: &Path,
    entries: Vec<PathBuf>,
    inside: &[&Path],
) -> Vec<Result<PathBuf, Unlisted>>
where
    L: Fn(&Path) -> std::io::Result<Listing>,
{
    if inside.contains(&real) {
        return Vec::new();
    }
    let inside = [inside, &[real]].concat();
    entries
        .into_iter()
        .flat_map(|path| {
            let is_java = path.as_os_str().as_encoded_bytes().ends_with(b".java");
            match list(&path) {
                Ok(Listing::Directory { real, entries }) => {
                    java_files_under(list, &real, entries, &inside)
                }
                Ok(Listing::File) if is_java => vec![Ok(path)],
                Ok(Listing::File) => Vec::new(),
                Err(error) if error.kind() == ErrorKind::NotFound && !is_java => Vec::new(),
                Err(error) => vec![Err(Unlisted { path, error })],
            }
        })
        .collect()
}

pub fn java_files<L>(list: &L, path: PathBuf) -> Vec<Result<PathBuf, Unlisted>>
where
    L: Fn(&Path) -> std::io::Result<Listing>,
{
    match list(&path) {
        Ok(Listing::File) => vec![Ok(path)],
        Ok(Listing::Directory { real, entries }) => java_files_under(list, &real, entries, &[]),
        Err(error) => vec![Err(Unlisted { path, error })],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_java_files_with_a_path_listed_as_a_file_then_returns_it_whatever_its_name() {
        let names = (0..64u32).map(|seed| {
            std::iter::successors(Some(seed.wrapping_mul(2_654_435_761)), |n| {
                Some(n.wrapping_mul(1_103_515_245).wrapping_add(12_345))
            })
            .take(1 + (seed as usize % 9))
            .map(|n| char::from(b'a' + (n >> 16) as u8 % 26))
            .collect::<String>()
        });
        for name in names {
            let path = PathBuf::from(&name);

            let found = java_files(&|_: &Path| Ok(Listing::File), path.clone());

            let paths = found
                .into_iter()
                .map(|found| found.map_err(|unlisted| unlisted.path))
                .collect::<Vec<_>>();
            assert_eq!(paths, vec![Ok(path)], "{name:?}");
        }
    }

    #[test]
    fn when_java_files_with_nested_directories_then_returns_their_java_files_in_listing_order() {
        let list = |path: &Path| match path.to_str() {
            Some("d") => Ok(Listing::Directory {
                real: PathBuf::from("/r/d"),
                entries: [
                    "d/A.java",
                    "d/e",
                    "d/notes.txt",
                    "d/B.javax",
                    "d/f.java",
                    "d/.java",
                ]
                .iter()
                .map(PathBuf::from)
                .collect(),
            }),
            Some("d/e") => Ok(Listing::Directory {
                real: PathBuf::from("/r/d/e"),
                entries: vec![PathBuf::from("d/e/C.java")],
            }),
            Some("d/f.java") => Ok(Listing::Directory {
                real: PathBuf::from("/r/d/f.java"),
                entries: Vec::new(),
            }),
            _ => Ok(Listing::File),
        };

        let found = java_files(&list, PathBuf::from("d"));

        let paths = found
            .into_iter()
            .map(|found| found.map_err(|unlisted| unlisted.path))
            .collect::<Vec<_>>();
        assert_eq!(
            paths,
            ["d/A.java", "d/e/C.java", "d/.java"]
                .iter()
                .map(|path| Ok(PathBuf::from(path)))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn when_java_files_with_links_to_one_directory_then_returns_its_files_along_each_path() {
        let list = |path: &Path| match path.to_str() {
            Some("d") => Ok(Listing::Directory {
                real: PathBuf::from("/r/d"),
                entries: vec![PathBuf::from("d/one"), PathBuf::from("d/two")],
            }),
            Some("d/one" | "d/two") => Ok(Listing::Directory {
                real: PathBuf::from("/r/elsewhere"),
                entries: vec![path.join("A.java")],
            }),
            _ => Ok(Listing::File),
        };

        let found = java_files(&list, PathBuf::from("d"));

        let paths = found
            .into_iter()
            .map(|found| found.map_err(|unlisted| unlisted.path))
            .collect::<Vec<_>>();
        assert_eq!(
            paths,
            vec![
                Ok(PathBuf::from("d/one/A.java")),
                Ok(PathBuf::from("d/two/A.java")),
            ]
        );
    }

    #[test]
    fn when_java_files_with_links_back_to_directories_it_is_inside_then_returns_each_file_once() {
        let list = |path: &Path| match path.to_str() {
            Some("d") => Ok(Listing::Directory {
                real: PathBuf::from("/r/d"),
                entries: vec![PathBuf::from("d/A.java"), PathBuf::from("d/e")],
            }),
            Some("d/e") => Ok(Listing::Directory {
                real: PathBuf::from("/r/d/e"),
                entries: vec![
                    PathBuf::from("d/e/B.java"),
                    PathBuf::from("d/e/self"),
                    PathBuf::from("d/e/up"),
                ],
            }),
            Some("d/e/self") => Ok(Listing::Directory {
                real: PathBuf::from("/r/d/e"),
                entries: vec![PathBuf::from("d/e/self/B.java")],
            }),
            Some("d/e/up") => Ok(Listing::Directory {
                real: PathBuf::from("/r/d"),
                entries: vec![PathBuf::from("d/e/up/A.java")],
            }),
            _ => Ok(Listing::File),
        };

        let found = java_files(&list, PathBuf::from("d"));

        let paths = found
            .into_iter()
            .map(|found| found.map_err(|unlisted| unlisted.path))
            .collect::<Vec<_>>();
        assert_eq!(
            paths,
            vec![
                Ok(PathBuf::from("d/A.java")),
                Ok(PathBuf::from("d/e/B.java")),
            ]
        );
    }

    #[test]
    fn when_java_files_with_entries_not_listed_then_returns_each_error_but_a_missing_non_java() {
        let list = |path: &Path| match path.to_str() {
            Some("d") => Ok(Listing::Directory {
                real: PathBuf::from("/r/d"),
                entries: ["d/closed", "d/gone", "d/Gone.java", "d/A.java"]
                    .iter()
                    .map(PathBuf::from)
                    .collect(),
            }),
            Some("d/closed") => Err(std::io::Error::other("no access")),
            Some("d/gone" | "d/Gone.java") => {
                Err(std::io::Error::new(ErrorKind::NotFound, "missing"))
            }
            _ => Ok(Listing::File),
        };

        let found = java_files(&list, PathBuf::from("d"));

        let failures = found
            .into_iter()
            .map(|found| found.map_err(|unlisted| (unlisted.path, unlisted.error.to_string())))
            .collect::<Vec<_>>();
        assert_eq!(
            failures,
            vec![
                Err((PathBuf::from("d/closed"), "no access".to_owned())),
                Err((PathBuf::from("d/Gone.java"), "missing".to_owned())),
                Ok(PathBuf::from("d/A.java")),
            ]
        );
    }

    #[test]
    fn when_java_files_with_a_given_path_not_listed_then_returns_its_error() {
        let found = java_files(
            &|_: &Path| Err(std::io::Error::new(ErrorKind::NotFound, "missing")),
            PathBuf::from("gone"),
        );

        let failures = found
            .into_iter()
            .map(|found| found.map_err(|unlisted| (unlisted.path, unlisted.error.to_string())))
            .collect::<Vec<_>>();
        assert_eq!(
            failures,
            vec![Err((PathBuf::from("gone"), "missing".to_owned()))]
        );
    }
}
