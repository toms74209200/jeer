use std::fmt::{Display, Formatter, Write};
use std::path::Path;

use super::lines::{self, Edit};
use super::verdict::{Judged, Worst};
use crate::cli::Response;
use crate::pipeline::{LineColumn, Located};

pub enum Input<'a> {
    Stdin,
    File(&'a Path),
}

pub struct Entry {
    worst: Worst,
    object: String,
}

struct Quoted<'a>(&'a str);

impl Display for Quoted<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_char('"')?;
        self.0.chars().try_for_each(|c| match c {
            '"' | '\\' => write!(f, "\\{c}"),
            '\0'..' ' => write!(f, "\\u{:04x}", u32::from(c)),
            _ => f.write_char(c),
        })?;
        f.write_char('"')
    }
}

pub fn entry(input: &Input, judged: Judged) -> Entry {
    let source = match input {
        Input::Stdin => "\"stdin\":true".to_owned(),
        Input::File(path) => match path.to_str() {
            Some(path) => format!("\"path\":{}", Quoted(path)),
            None => format!("\"path_bytes\":{:?}", path.as_os_str().as_encoded_bytes()),
        },
    };
    let (worst, result) = match judged {
        Judged::Unchanged => (Worst::Unchanged, "\"status\":\"unchanged\"".to_owned()),
        Judged::Changed { source, formatted } => {
            let changes: Vec<String> = lines::edits(&source, formatted.as_bytes())
                .into_iter()
                .map(|Edit { old, new }| {
                    format!(
                        "{{\"start_line\":{},\"line_count\":{},\"formatted_start_line\":{},\"formatted_line_count\":{}}}",
                        old.start + 1,
                        old.len(),
                        new.start + 1,
                        new.len()
                    )
                })
                .collect();
            (
                Worst::Changed,
                format!("\"status\":\"changed\",\"changes\":[{}]", changes.join(",")),
            )
        }
        Judged::Rejected(Located {
            line_column,
            message,
        }) => {
            let place = line_column.map_or(String::new(), |LineColumn { line, column }| {
                format!("\"line\":{line},\"column\":{column},")
            });
            (
                Worst::Rejected,
                format!(
                    "\"status\":\"rejected\",{place}\"message\":{}",
                    Quoted(&message)
                ),
            )
        }
        Judged::Unread(error) => (
            Worst::Failed,
            format!("\"status\":\"failed\",\"message\":{}", Quoted(&error)),
        ),
    };
    Entry {
        worst,
        object: format!("{{{source},{result}}}"),
    }
}

pub fn document(entries: Vec<Entry>) -> Response {
    let (worst, objects) =
        entries
            .into_iter()
            .fold((Worst::Unchanged, Vec::new()), |(worst, objects), entry| {
                (
                    worst.max(entry.worst),
                    [objects, vec![entry.object]].concat(),
                )
            });
    Response {
        stdout: format!("{{\"inputs\":[\n{}\n]}}\n", objects.join(",\n")),
        ..Response::from(worst.with(String::new()))
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    use super::*;

    #[test]
    fn when_entry_with_each_judgement_then_returns_its_object_and_the_exit_code_of_it() {
        let cases = [
            (Judged::Unchanged, r#""status":"unchanged""#, 0),
            (
                Judged::Changed {
                    source: b"a\nx\nb".to_vec(),
                    formatted: "a\n\n\nb\n".to_owned(),
                },
                r#""status":"changed","changes":[{"start_line":2,"line_count":2,"formatted_start_line":2,"formatted_line_count":3}]"#,
                1,
            ),
            (
                Judged::Changed {
                    source: b"x\nb\n".to_vec(),
                    formatted: "b\nc\n".to_owned(),
                },
                r#""status":"changed","changes":[{"start_line":1,"line_count":1,"formatted_start_line":1,"formatted_line_count":0},{"start_line":3,"line_count":0,"formatted_start_line":2,"formatted_line_count":1}]"#,
                1,
            ),
            (
                Judged::Rejected(Located {
                    line_column: Some(LineColumn { line: 2, column: 3 }),
                    message: "illegal character: '\"'".to_owned(),
                }),
                r#""status":"rejected","line":2,"column":3,"message":"illegal character: '\"'""#,
                2,
            ),
            (
                Judged::Rejected(Located {
                    line_column: None,
                    message: "bad".to_owned(),
                }),
                r#""status":"rejected","message":"bad""#,
                2,
            ),
            (
                Judged::Unread("no \"access\"".to_owned()),
                r#""status":"failed","message":"no \"access\"""#,
                3,
            ),
        ];
        for (judged, result, code) in cases {
            let entry = entry(&Input::File(Path::new("d/A.java")), judged);

            assert_eq!(entry.object, format!(r#"{{"path":"d/A.java",{result}}}"#));
            assert_eq!(Response::from(entry.worst.with(String::new())).code, code);
        }
    }

    #[test]
    fn when_entry_with_each_input_then_returns_an_object_that_tells_it_from_any_other() {
        let file = |path: &'static [u8]| Input::File(Path::new(OsStr::from_bytes(path)));
        let cases = [
            (Input::Stdin, r#""stdin":true"#),
            (file(b"<stdin>"), r#""path":"<stdin>""#),
            (
                file("\u{65e5}\u{7f}.java".as_bytes()),
                "\"path\":\"\u{65e5}\u{7f}.java\"",
            ),
            (file(b"a\"\\b"), r#""path":"a\"\\b""#),
            (
                file(b"a\nb\r\x01\x1f c"),
                r#""path":"a\u000ab\u000d\u0001\u001f c""#,
            ),
            (file(b"B\xff"), r#""path_bytes":[66, 255]"#),
            (file(b"B\\xff"), r#""path":"B\\xff""#),
        ];
        for (input, source) in cases {
            let entry = entry(&input, Judged::Unchanged);

            assert_eq!(
                entry.object,
                format!(r#"{{{source},"status":"unchanged"}}"#)
            );
        }
    }

    #[test]
    fn when_document_with_entries_then_returns_every_one_in_order_with_the_worst_code() {
        let unchanged = || (Judged::Unchanged, r#"{"stdin":true,"status":"unchanged"}"#);
        let changed = || {
            (
                Judged::Changed {
                    source: Vec::new(),
                    formatted: "a\n".to_owned(),
                },
                r#"{"stdin":true,"status":"changed","changes":[{"start_line":1,"line_count":0,"formatted_start_line":1,"formatted_line_count":1}]}"#,
            )
        };
        let rejected = || {
            (
                Judged::Rejected(Located {
                    line_column: None,
                    message: "bad".to_owned(),
                }),
                r#"{"stdin":true,"status":"rejected","message":"bad"}"#,
            )
        };
        let failed = || {
            (
                Judged::Unread("gone".to_owned()),
                r#"{"stdin":true,"status":"failed","message":"gone"}"#,
            )
        };
        let cases = [
            (vec![], 0),
            (vec![unchanged()], 0),
            (vec![changed(), unchanged()], 1),
            (vec![rejected(), changed()], 2),
            (vec![unchanged(), failed(), rejected(), changed()], 3),
        ];
        for (inputs, code) in cases {
            let (judged, objects): (Vec<Judged>, Vec<&str>) = inputs.into_iter().unzip();
            let entries = judged
                .into_iter()
                .map(|judged| entry(&Input::Stdin, judged))
                .collect();

            let response = document(entries);

            assert_eq!(
                (response.stdout, response.stderr.as_str(), response.code),
                (
                    format!("{{\"inputs\":[\n{}\n]}}\n", objects.join(",\n")),
                    "",
                    code
                )
            );
        }
    }
}
