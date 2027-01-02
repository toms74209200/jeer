use crate::pipeline::{LineColumn, Located};

pub fn decoded(bytes: Vec<u8>) -> Result<String, Located> {
    match String::from_utf8(bytes) {
        Ok(text) => Ok(text),
        Err(error) => {
            let start = LineColumn { line: 1, column: 1 };
            let place = String::from_utf8_lossy(error.as_bytes())
                .chars()
                .take_while(|&c| c != char::REPLACEMENT_CHARACTER)
                .fold(start, |LineColumn { line, column }, c| match c {
                    '\n' => LineColumn {
                        line: line + 1,
                        column: 1,
                    },
                    '\r' => LineColumn { line, column },
                    _ => LineColumn {
                        line,
                        column: column + c.len_utf16(),
                    },
                });
            Err(Located {
                line_column: Some(place),
                message: "Encoding error! Spotless uses UTF-8 by default.".to_owned(),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_decoded_with_utf8_then_returns_its_text() {
        let cases = [
            "",
            "class A {}\r\n",
            "// \u{e9}\u{3042}\u{20bb7}\n",
            "\u{feff}class A {}\n",
            "class A {\n  // \u{fffd}\n}\n",
        ];
        for text in cases {
            let source = decoded(text.as_bytes().to_vec());

            assert_eq!(source, Ok(text.to_owned()));
        }
    }

    #[test]
    fn when_decoded_with_bytes_that_are_not_utf8_then_returns_the_place_spotless_names() {
        let cases: [(&[u8], usize, usize); 17] = [
            (b"\xff", 1, 1),
            (b"\xff\xfec\0", 1, 1),
            (b"class A {\n  // \xff\n}\n", 2, 6),
            (b"class A {}\n// \xe3\x81", 2, 4),
            (b"class A {\n  // ab\xc0\xaf\n}\n", 2, 8),
            (b"class A {\n  // ab\xed\xa0\x80\n}\n", 2, 8),
            (b"class A {\n  // ab\xf4\x90\x80\x80\n}\n", 2, 8),
            (b"class A {\n  String s = \"a\xffb\";\n}\n", 2, 16),
            (b"class A {\n  int a\xff;\n}\n", 2, 8),
            (b"\xef\xbb\xbf\xffclass A {}\n", 1, 2),
            (b"class A {\r\n  int x;\r\n  // \xff\r\n}\r\n", 3, 6),
            (b"class A {\r  int x;\r  // \xff\r}\r", 1, 23),
            (b"class A {\n\t\tint x; //\t\xff\n}\n", 2, 13),
            (
                b"class A {\n  // \xc3\xa9\xf0\xa0\xae\xb7\xe3\x81\x82\xff\n}\n",
                2,
                10,
            ),
            (b"class A {\n  // \xff\n  // \xff\n}\n", 2, 6),
            (b"class A {\n  // \xef\xbf\xbd\n  int x; // \xff\n}\n", 2, 6),
            (b"class A {\n  // \xff\n  int x; // \xef\xbf\xbd\n}\n", 2, 6),
        ];
        for (bytes, line, column) in cases {
            let source = decoded(bytes.to_vec());

            assert_eq!(
                source,
                Err(Located {
                    line_column: Some(LineColumn { line, column }),
                    message: "Encoding error! Spotless uses UTF-8 by default.".to_owned(),
                }),
                "{bytes:?}"
            );
        }
    }
}
