use std::path::{Path, PathBuf};

pub enum Listing {
    File,
    Directory(Vec<Entry>),
}

pub enum Entry {
    Directory(PathBuf),
    File(PathBuf),
}

pub struct Unlisted {
    pub path: PathBuf,
    pub error: std::io::Error,
}

pub fn java_files<L>(list: &L, path: PathBuf) -> Vec<Result<PathBuf, Unlisted>>
where
    L: Fn(&Path) -> std::io::Result<Listing>,
{
    match list(&path) {
        Ok(Listing::File) => vec![Ok(path)],
        Ok(Listing::Directory(entries)) => entries
            .into_iter()
            .flat_map(|entry| match entry {
                Entry::Directory(directory) => java_files(list, directory),
                Entry::File(file) if file.as_os_str().as_encoded_bytes().ends_with(b".java") => {
                    vec![Ok(file)]
                }
                Entry::File(_) => Vec::new(),
            })
            .collect(),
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
            Some("d") => Ok(Listing::Directory(vec![
                Entry::File(PathBuf::from("d/A.java")),
                Entry::Directory(PathBuf::from("d/e")),
                Entry::File(PathBuf::from("d/notes.txt")),
                Entry::File(PathBuf::from("d/B.javax")),
                Entry::Directory(PathBuf::from("d/f.java")),
                Entry::File(PathBuf::from("d/.java")),
            ])),
            Some("d/e") => Ok(Listing::Directory(vec![Entry::File(PathBuf::from(
                "d/e/C.java",
            ))])),
            Some("d/f.java") => Ok(Listing::Directory(Vec::new())),
            _ => Err(std::io::Error::other("not listed")),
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
    fn when_java_files_with_an_unreadable_nested_directory_then_returns_its_error_among_the_files()
    {
        let list = |path: &Path| match path.to_str() {
            Some("d") => Ok(Listing::Directory(vec![
                Entry::Directory(PathBuf::from("d/closed")),
                Entry::File(PathBuf::from("d/A.java")),
            ])),
            _ => Err(std::io::Error::other("no access")),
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
                Ok(PathBuf::from("d/A.java")),
            ]
        );
    }
}
