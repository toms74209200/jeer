use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::diff;
use super::name::Name;
use super::verdict::{Change, Verdict};

#[derive(Debug, PartialEq, Eq)]
pub struct Shown {
    file: PathBuf,
    diff: String,
}

pub fn shown(
    path: &Path,
    real: std::io::Result<PathBuf>,
    working: std::io::Result<PathBuf>,
    change: &Change,
) -> Verdict<Shown> {
    let given = Name::from(path);
    match (real, working) {
        (Ok(real), Ok(working)) => {
            let own = real.strip_prefix(&working).unwrap_or(path).to_path_buf();
            Ok((real, own))
        }
        (Ok(real), Err(error)) if error.kind() == ErrorKind::NotFound => {
            Ok((real, path.to_path_buf()))
        }
        (Err(error), _) if error.kind() == ErrorKind::NotFound => {
            Ok((path.to_path_buf(), path.to_path_buf()))
        }
        (Ok(_), Err(error)) => Err(format!(
            "jeer: cannot find the working directory: {error}\n"
        )),
        (Err(error), _) => Err(format!("jeer: cannot resolve {given}: {error}\n")),
    }
    .and_then(|(file, own)| diff::unified(&given, &own, change).map(|diff| Shown { file, diff }))
    .map_or_else(Verdict::Failed, Verdict::Changed)
}

pub fn each_once(verdicts: Vec<Verdict<Shown>>) -> Vec<Verdict<String>> {
    let (_, kept) = verdicts.into_iter().fold(
        (BTreeSet::new(), Vec::new()),
        |(mut files, mut kept), verdict| {
            kept.extend(match verdict {
                Verdict::Changed(Shown { file, diff }) => {
                    files.insert(file).then_some(Verdict::Changed(diff))
                }
                Verdict::Unchanged => Some(Verdict::Unchanged),
                Verdict::Rejected(message) => Some(Verdict::Rejected(message)),
                Verdict::Failed(message) => Some(Verdict::Failed(message)),
            });
            (files, kept)
        },
    );
    kept
}

#[cfg(test)]
mod tests {
    use std::io::Error;

    use super::*;

    #[test]
    fn when_shown_with_a_path_and_its_resolved_form_then_returns_the_file_named_by_its_own_path() {
        let gone = || Err(Error::new(ErrorKind::NotFound, "gone"));
        let at = |path: &str| Ok(PathBuf::from(path));
        let cases = [
            ("A.java", at("/w/A.java"), at("/w"), "/w/A.java", "A.java"),
            ("./A.java", at("/w/A.java"), at("/w"), "/w/A.java", "A.java"),
            (
                "/w/A.java",
                at("/w/A.java"),
                at("/w"),
                "/w/A.java",
                "A.java",
            ),
            (
                "l/L.java",
                at("/w/d/A.java"),
                at("/w"),
                "/w/d/A.java",
                "d/A.java",
            ),
            ("../A.java", at("/A.java"), at("/w"), "/A.java", "../A.java"),
            (
                "/wx/A.java",
                at("/wx/A.java"),
                at("/w"),
                "/wx/A.java",
                "wx/A.java",
            ),
            (
                "l/L.java",
                at("/o/A.java"),
                at("/w"),
                "/o/A.java",
                "l/L.java",
            ),
            (
                "/l/L.java",
                at("/o/A.java"),
                gone(),
                "/o/A.java",
                "l/L.java",
            ),
            ("/dev/fd/9", gone(), at("/w"), "/dev/fd/9", "dev/fd/9"),
            ("/dev/fd/9", gone(), gone(), "/dev/fd/9", "dev/fd/9"),
        ];
        for (path, real, working, file, name) in cases {
            let change = Change {
                source: b"a\n".to_vec(),
                formatted: "b\n".to_owned(),
            };

            let verdict = shown(Path::new(path), real, working, &change);

            assert_eq!(
                verdict,
                Verdict::Changed(Shown {
                    file: PathBuf::from(file),
                    diff: format!("--- a/{name}\n+++ b/{name}\n@@ -1,1 +1,1 @@\n-a\n+b\n"),
                }),
                "{path}"
            );
        }
    }

    #[test]
    fn when_shown_with_what_cannot_be_shown_then_returns_failed_with_the_reason() {
        let real = || Ok(PathBuf::from("/w/A.java"));
        let working = || Ok(PathBuf::from("/w"));
        let denied = || Err(Error::other("denied"));
        let cases: [(_, _, &[u8], _); 4] = [
            (
                denied(),
                working(),
                b"a\n",
                "cannot resolve ./A.java: denied",
            ),
            (
                denied(),
                denied(),
                b"a\n",
                "cannot resolve ./A.java: denied",
            ),
            (
                real(),
                denied(),
                b"a\n",
                "cannot find the working directory: denied",
            ),
            (
                real(),
                working(),
                b"\xff",
                "cannot show the changes of ./A.java as a diff: invalid utf-8 sequence of 1 bytes from index 0",
            ),
        ];
        for (real, working, source, reason) in cases {
            let change = Change {
                source: source.to_vec(),
                formatted: "b\n".to_owned(),
            };

            let verdict = shown(Path::new("./A.java"), real, working, &change);

            assert_eq!(verdict, Verdict::Failed(format!("jeer: {reason}\n")));
        }
    }

    #[test]
    fn when_each_once_with_verdicts_then_returns_the_first_diff_of_each_file_and_every_other() {
        let changed = |file: &str, diff: &str| {
            Verdict::Changed(Shown {
                file: PathBuf::from(file),
                diff: diff.to_owned(),
            })
        };
        let verdicts = vec![
            changed("/w/B.java", "first B"),
            Verdict::Unchanged,
            Verdict::Rejected("r".to_owned()),
            changed("/w/A.java", "first A"),
            Verdict::Failed("f".to_owned()),
            changed("/w/B.java", "second B"),
            Verdict::Unchanged,
            Verdict::Rejected("r".to_owned()),
            Verdict::Failed("f".to_owned()),
            changed("/w/A.java", "second A"),
        ];

        let kept = each_once(verdicts);

        assert_eq!(
            kept,
            [
                Verdict::Changed("first B".to_owned()),
                Verdict::Unchanged,
                Verdict::Rejected("r".to_owned()),
                Verdict::Changed("first A".to_owned()),
                Verdict::Failed("f".to_owned()),
                Verdict::Unchanged,
                Verdict::Rejected("r".to_owned()),
                Verdict::Failed("f".to_owned()),
            ]
        );
    }
}
