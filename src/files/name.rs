use std::fmt::{Display, Formatter};
use std::path::Path;

pub struct OneLine<'a>(&'a str);

pub struct Escaped<'a>(&'a [u8]);

pub enum Name<'a> {
    OneLine(OneLine<'a>),
    NotUtf8(Escaped<'a>),
    LineBreak(Escaped<'a>),
}

impl<'a> From<&'a Path> for Name<'a> {
    fn from(path: &'a Path) -> Self {
        let escaped = Escaped(path.as_os_str().as_encoded_bytes());
        match path.to_str() {
            None => Name::NotUtf8(escaped),
            Some(name) if name.contains(['\n', '\r']) => Name::LineBreak(escaped),
            Some(name) => Name::OneLine(OneLine(name)),
        }
    }
}

impl Display for Name<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Name::OneLine(OneLine(name)) => f.write_str(name),
            Name::NotUtf8(Escaped(bytes)) | Name::LineBreak(Escaped(bytes)) => {
                write!(f, "{}", bytes.escape_ascii())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    use super::*;

    #[test]
    fn when_name_with_each_path_then_returns_its_kind_shown_on_one_line() {
        let cases: [(&[u8], &str, &str); 9] = [
            (b"d/A.java", "one line", "d/A.java"),
            (b"d/a b\\c\t.java", "one line", "d/a b\\c\t.java"),
            (
                "d/\u{65e5}\u{672c}.java".as_bytes(),
                "one line",
                "d/\u{65e5}\u{672c}.java",
            ),
            (b"d/B\xff.java", "not UTF-8", "d/B\\xff.java"),
            (b"d\xff/B.java", "not UTF-8", "d\\xff/B.java"),
            (b"d/a\n\xff.java", "not UTF-8", "d/a\\n\\xff.java"),
            (b"d/a\nb.java", "line break", "d/a\\nb.java"),
            (b"d/a\rb.java", "line break", "d/a\\rb.java"),
            (
                b"d/a\\n\n\xc3\xa9.java",
                "line break",
                "d/a\\\\n\\n\\xc3\\xa9.java",
            ),
        ];
        for (path, kind, shown) in cases {
            let name = Name::from(Path::new(OsStr::from_bytes(path)));

            let found = match &name {
                Name::OneLine(_) => "one line",
                Name::NotUtf8(_) => "not UTF-8",
                Name::LineBreak(_) => "line break",
            };
            assert_eq!((found, name.to_string().as_str()), (kind, shown));
        }
    }
}
