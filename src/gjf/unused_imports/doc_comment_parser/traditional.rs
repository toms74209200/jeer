use super::{
    AT, Alphabet, Brace, CLOSE_BRACE, GREATER, HYPHEN, Identifier, JAVA_WHITESPACE, LESS, Markup,
    NEWLINE, OPEN_BRACE, Parsed, Parser, Phase, Pre, Run, SLASH, SPACE, Signature, Step, TAB, Tree,
    UNQUOTED_ENDS, Value, identifier,
};
use std::convert::Infallible;

const EXCLAMATION: u16 = b'!' as u16;
const AMPERSAND: u16 = b'&' as u16;
const OPEN_BRACKET: u16 = b'[' as u16;
const CLOSE_BRACKET: u16 = b']' as u16;

const CDATA: [u16; 7] = [
    OPEN_BRACKET,
    b'C' as u16,
    b'D' as u16,
    b'A' as u16,
    b'T' as u16,
    b'A' as u16,
    OPEN_BRACKET,
];

const BLANKS: [char; 3] = [' ', '\t', '\u{c}'];

struct Html {
    pre: Pre,
}

impl Markup for Html {
    type Failure = Infallible;

    fn line_start(_: &mut Parser<Self>) -> Result<Run, Infallible> {
        Ok(Run::Blank)
    }

    fn character(parser: &mut Parser<Self>, c: u16, phase: Phase) -> Result<Step, Infallible> {
        match c {
            LESS => {
                let attributes = parser.html()?;
                Ok(Step::Element(phase, attributes, parser.markup.pre))
            }
            _ => {
                let rest = parser.buf.get(parser.bp + 1..).unwrap_or_default();
                let stepped = |c: u16| matches!(c, NEWLINE | OPEN_BRACE | CLOSE_BRACE | AT | LESS);
                let line = rest.iter().take_while(|&&c| !stepped(c)).count();
                let blank = rest.iter().take(line).rev();
                parser.bp += line - blank.take_while(|&&c| c == SPACE || c == TAB).count();
                parser.newline = false;
                parser.advance(1);
                Ok(Step::Text(phase, Run::Text { end: parser.bp }))
            }
        }
    }
}

impl Parser<'_, Html> {
    fn attributes(&mut self) -> Result<Vec<Tree>, Infallible> {
        let mut read = Vec::new();
        while let Some(value) = self.attribute() {
            while let Some(&c) = self.buf.get(self.bp)
                && match value {
                    Value::Empty => false,
                    Value::Quoted(quote) => c != quote,
                    Value::Unquoted => !UNQUOTED_ENDS.contains(&c),
                }
            {
                match c {
                    AMPERSAND => {
                        self.newline = false;
                        self.advance(1);
                    }
                    OPEN_BRACE => match self.brace()? {
                        Brace::Tag(tag) => read.extend(tag),
                        Brace::Escape | Brace::Unmatched => {}
                    },
                    _ => self.advance(1),
                }
            }
            match value {
                Value::Quoted(_) => self.advance(1),
                Value::Empty | Value::Unquoted => {}
            }
            self.skip_whitespace();
        }
        Ok(read)
    }

    fn html(&mut self) -> Result<Vec<Tree>, Infallible> {
        let name = |text: &[u16]| {
            let length = text
                .iter()
                .take_while(|&&c| identifier(Alphabet::Unicode, c) != Identifier::Other)
                .count();
            String::from_utf16_lossy(text.split_at(length).0)
        };
        let starts = |c: u16| identifier(Alphabet::Unicode, c) == Identifier::Start;
        let past = |text: &[u16], end: &[u16]| {
            text.windows(end.len())
                .position(|at| at == end)
                .map(|at| at + end.len())
        };
        let buf = self.buf;
        let start = self.bp;
        self.newline = false;
        self.advance(1);
        let read = match buf.get(self.bp..).unwrap_or_default() {
            rest @ [c, ..] if starts(*c) => {
                let element = name(rest);
                self.advance(element.encode_utf16().count());
                self.skip_whitespace();
                let attributes = self.attributes()?;
                if self.buf.get(self.bp) == Some(&SLASH) {
                    self.advance(1);
                }
                match self.buf.get(self.bp) {
                    Some(&GREATER) => {
                        self.advance(1);
                        if element.eq_ignore_ascii_case("pre") {
                            self.markup.pre = Pre::Open;
                        }
                        Some(attributes)
                    }
                    _ => None,
                }
            }
            [SLASH, rest @ ..] if rest.first().is_some_and(|&c| starts(c)) => {
                let element = name(rest);
                self.advance(1 + element.encode_utf16().count());
                self.skip_whitespace();
                match self.buf.get(self.bp) {
                    Some(&GREATER) => {
                        self.advance(1);
                        if element.eq_ignore_ascii_case("pre") {
                            self.markup.pre = Pre::Closed;
                        }
                        Some(Vec::new())
                    }
                    _ => None,
                }
            }
            [EXCLAMATION, HYPHEN, HYPHEN, rest @ ..] => {
                past(rest, &[HYPHEN, HYPHEN, GREATER]).map(|end| {
                    self.advance(3 + end);
                    Vec::new()
                })
            }
            [EXCLAMATION, rest @ ..] if name(rest).eq_ignore_ascii_case("doctype") => {
                self.advance("!doctype".len() + 1);
                past(buf.get(self.bp..).unwrap_or_default(), &[GREATER]).map(|end| {
                    self.advance(end);
                    Vec::new()
                })
            }
            [EXCLAMATION, rest @ ..] if rest.starts_with(&CDATA) => {
                self.advance(
                    1 + past(rest, &[CLOSE_BRACKET, CLOSE_BRACKET, GREATER]).unwrap_or(rest.len()),
                );
                Some(Vec::new())
            }
            _ => None,
        };
        Ok(match read {
            Some(read) => read,
            None => {
                self.bp = start;
                self.advance(1);
                Vec::new()
            }
        })
    }
}

pub fn parse(comment: &str) -> Vec<Signature> {
    let lines: Vec<&str> = comment
        .trim_start_matches("/**")
        .trim_start_matches('*')
        .trim_start_matches(BLANKS)
        .split('\n')
        .flat_map(|line| line.split('\r'))
        .map(|line| {
            let line = match line.split_once("*/") {
                Some((last, _)) => {
                    let last = last.trim_end_matches('*');
                    match last.trim_start_matches(|c| c == '*' || BLANKS.contains(&c)) {
                        "" => "",
                        _ => last,
                    }
                }
                None => line,
            };
            let starred = line.trim_start_matches(BLANKS);
            match starred.starts_with('*') {
                true => starred.trim_start_matches('*'),
                false => line,
            }
        })
        .collect();
    let indent = lines
        .iter()
        .filter_map(|line| {
            line.chars()
                .position(|c| !u16::try_from(u32::from(c)).is_ok_and(JAVA_WHITESPACE))
        })
        .min()
        .unwrap_or(0);
    let body: Vec<u16> = lines
        .iter()
        .map(|line| {
            line.char_indices()
                .nth(indent)
                .map_or("", |(at, _)| &line[at..])
        })
        .collect::<Vec<&str>>()
        .join("\n")
        .encode_utf16()
        .collect();
    let Ok(Parsed::Transformable(trees) | Parsed::Untransformable(trees)) =
        Parser::parse(&body, Html { pre: Pre::Closed });
    trees
        .into_iter()
        .filter_map(|tree| match tree {
            Tree::Reference(signature) => Some(signature),
            Tree::Text(_) | Tree::UndescribedSerialField => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::{Parsed, Parser, Pre, Tree};
    use super::{Html, parse};

    #[test]
    fn when_parse_with_each_end_of_a_run_of_text_then_returns_the_text_read_up_to_it() {
        let cases: [(&str, &[(usize, usize)]); 9] = [
            ("ab c", &[(0, 4)]),
            ("ab ", &[(0, 2)]),
            ("ab\t", &[(0, 2)]),
            ("ab \t c", &[(0, 6)]),
            ("ab\nc", &[(0, 4)]),
            ("ab\n@see C", &[(0, 2)]),
            ("a*@/b", &[(0, 2), (4, 5)]),
            ("a{@code b}c", &[(0, 1), (10, 11)]),
            ("a{@code b}c}d", &[(0, 1), (10, 13)]),
        ];
        for (comment, expected) in cases {
            let units: Vec<u16> = comment.encode_utf16().collect();

            let Ok(Parsed::Transformable(trees) | Parsed::Untransformable(trees)) =
                Parser::parse(&units, Html { pre: Pre::Closed });

            let texts: Vec<(usize, usize)> = trees
                .into_iter()
                .flat_map(|tree| match tree {
                    Tree::Text(texts) => texts,
                    Tree::Reference(_) | Tree::UndescribedSerialField => Vec::new(),
                })
                .map(|text| (text.start, text.end))
                .collect();
            assert_eq!(texts, expected, "{comment:?}");
        }
    }

    #[test]
    fn when_parse_with_each_line_shape_then_returns_the_names_read_from_its_stripped_lines() {
        let cases: [(&str, &[&str]); 19] = [
            ("/** {@link B} */", &["B"]),
            ("/**\n * @see B\n */", &["B"]),
            ("/** x\r@see B */", &["B"]),
            ("/** x\n\t* @see B */", &["B"]),
            ("/** x\n\u{c}* @see B */", &["B"]),
            ("/** x\n\u{a0}* @see B */", &[]),
            ("/** x\n\u{c}@see B */", &[]),
            ("/** x\n *\u{c}@see B */", &[]),
            ("/** \u{c}@see B\n *x */", &["B"]),
            ("/**\t\u{c}@see B\n *x */", &["B"]),
            ("/***\u{c}@see B\n *x */", &["B"]),
            ("/**\n * \u{c}@see B\n */", &["B"]),
            ("/**\n * \u{c}@see B\n * x\n */", &[]),
            ("/**\n *  x\n * \u{c}@see B\n */", &["B"]),
            ("/** \u{2003}@see B */", &["B"]),
            ("/** \u{a0}@see B */", &[]),
            ("/** @see B**/", &["B"]),
            ("/**\n * \u{c}@see B\n * *\t\u{c}* */", &["B"]),
            ("/**\n * \u{c}@see B\n * *x*/", &[]),
        ];
        for (comment, expected) in cases {
            let names: Vec<String> = parse(comment).into_iter().flatten().collect();

            assert_eq!(names, expected, "{comment:?}");
        }
    }

    #[test]
    fn when_parse_with_each_tag_then_returns_the_names_of_its_accepted_signatures() {
        let cases: [(&str, &[&str]); 20] = [
            ("/** x\n * @serialField x B */", &["B"]),
            ("/** {@linkplain B label} */", &["B"]),
            ("/** {@link #a(@B int)} */", &[]),
            ("/** {@value B#X x} */", &[]),
            ("/** {@value \"%d\" B#X} */", &["B"]),
            ("/** {@link \\u0042} */", &["B"]),
            ("/** {@link B */", &["B"]),
            ("/** {@summary {@link B} */", &[]),
            ("/** {@code {@link B}} */", &[]),
            ("/** {@summary uses {@link B}} */", &["B"]),
            ("/** { @link B} */", &[]),
            ("/** @throws B() */", &[]),
            ("/** @throws B sometimes */", &["B"]),
            ("/** @param B */", &[]),
            ("/** text @see B */", &[]),
            ("/** [B] */", &[]),
            ("/** `{@link B}` */", &["B"]),
            ("/** \\{@link B} */", &["B"]),
            ("/**\n * x\n *\n *     {@link B}\n */", &["B"]),
            ("/** \u{e9} & {@link B} */", &["B"]),
        ];
        for (comment, expected) in cases {
            let names: Vec<String> = parse(comment).into_iter().flatten().collect();

            assert_eq!(names, expected, "{comment:?}");
        }
    }

    #[test]
    fn when_parse_with_each_element_then_returns_the_names_in_its_attributes() {
        let cases: [(&str, &[&str]); 17] = [
            (
                "/** <a b=\"{@link B}\" c='{@link C}' d={@link D}> */",
                &["B", "C", "D"],
            ),
            ("/** {@summary <a b=\"'}\"> {@link B}} */", &["B"]),
            ("/** {@summary <a b='\"}'> {@link B}} */", &["B"]),
            ("/** {@summary <a b=\"{\"> {@link B}} */", &["B"]),
            ("/** <a b=\"{@link B} */", &["B"]),
            ("/** <a b=\"{@link B}\" 1> */", &["B"]),
            ("/** {@summary <1 a=\"}\"> {@link B} */", &["B"]),
            ("/** x\n<a>@see B */", &[]),
            ("/** <a\n>@see B */", &["B"]),
            ("/** <a b=\"\n\">@see B */", &["B"]),
            ("/** <a b=\"\n&amp;\">@see B */", &[]),
            ("/** <\n@see B */", &["B"]),
            ("/** x\n<@see B */", &[]),
            ("/** x\n<a b=\"\n\" @see B */", &[]),
            ("/** </\n>@see B */", &[]),
            ("/** </a\n>@see B */", &["B"]),
            ("/** a < b {@link B} */", &["B"]),
        ];
        for (comment, expected) in cases {
            let names: Vec<String> = parse(comment).into_iter().flatten().collect();

            assert_eq!(names, expected, "{comment:?}");
        }
    }

    #[test]
    fn when_parse_with_each_pre_element_then_returns_the_names_its_inline_content_keeps() {
        let cases: [(&str, &[&str]); 16] = [
            ("/** {@summary {@link B} <pre> {@link C}} */", &["C"]),
            ("/** {@summary {@link B} <PRE> {@link C}} */", &["C"]),
            ("/** {@summary {@link B} <b> {@link C}} */", &["B", "C"]),
            ("/** {@summary {@link B} <pre/> {@link C}} */", &["C"]),
            (
                "/** {@summary {@link B} <pre /x> {@link C}} */",
                &["B", "C"],
            ),
            ("/** {@summary <pre a=\"{@link B}\"> {@link C}} */", &["C"]),
            (
                "/** {@summary {@link B} <pre> {@link C} <b> {@link D}} */",
                &["C", "D"],
            ),
            (
                "/** {@summary {@link B} <pre> {@link C} </pre> {@link D}} */",
                &["B", "C", "D"],
            ),
            (
                "/** {@summary {@link B} <pre> </PRE > {@link C}} */",
                &["B", "C"],
            ),
            ("/** {@summary {@link B} <pre> </b> {@link C}} */", &["C"]),
            (
                "/** {@summary {@link B} <pre> </pre x> {@link C}} */",
                &["C"],
            ),
            ("/** {@link B} <pre> {@link C} */", &["B", "C"]),
            ("/** <pre> {@summary {@link B} <b> {@link C}} */", &["C"]),
            ("/** <pre> {@summary {@link B} {@link C}} */", &["B", "C"]),
            (
                "/** {@summary {@link B} <pre a b-c = \"d\" e='f' g=h:}> {@link C}} */",
                &["C"],
            ),
            ("/** {@summary {@link B} <pre a=b> {@link C}} */", &["C"]),
        ];
        for (comment, expected) in cases {
            let names: Vec<String> = parse(comment).into_iter().flatten().collect();

            assert_eq!(names, expected, "{comment:?}");
        }
    }

    #[test]
    fn when_parse_with_each_end_of_an_unquoted_value_then_returns_the_names_after_it() {
        let cases: [(&str, &[&str]); 10] = [
            ("/** {@summary <a b=c\u{c}}> {@link B} */", &["B"]),
            ("/** {@summary <a b=c\n}> {@link B} */", &["B"]),
            ("/** {@summary <a b=c\t}> {@link B} */", &["B"]),
            ("/** {@summary <a b=c }> {@link B} */", &["B"]),
            ("/** {@summary <a b=c\"}> {@link B} */", &["B"]),
            ("/** {@summary <a b=c'}> {@link B} */", &["B"]),
            ("/** {@summary <a b=c`}> {@link B} */", &["B"]),
            ("/** {@summary <a b=c=}> {@link B} */", &["B"]),
            ("/** {@summary <a b=c<}> {@link B} */", &["B"]),
            ("/** {@summary <a b=c}> {@link B} */", &[]),
        ];
        for (comment, expected) in cases {
            let names: Vec<String> = parse(comment).into_iter().flatten().collect();

            assert_eq!(names, expected, "{comment:?}");
        }
    }

    #[test]
    fn when_parse_with_each_declaration_then_returns_the_names_outside_it() {
        let cases: [(&str, &[&str]); 22] = [
            ("/** <!-- {@link B} --> {@link C} */", &["C"]),
            ("/** x<!-- {@link B} --> */", &[]),
            ("/** <!-- {@link B} */", &["B"]),
            ("/** <!--> {@link B} --> */", &[]),
            ("/** <!---> {@link B} --> */", &[]),
            ("/** <!-- -- > {@link B} ---> {@link C} */", &["C"]),
            ("/** <!--\n-->@see B */", &["B"]),
            ("/** <!- {@link B} --> */", &["B"]),
            ("/** <! {@link B} > */", &["B"]),
            ("/** <!doctype {@link B}> {@link C} */", &["C"]),
            ("/** <!DOCTYPE {@link B}> */", &[]),
            ("/** <!doctype>{@link B}> */", &[]),
            ("/** <!doctype>{@link B} */", &["B"]),
            ("/** <!doctypes {@link B}> */", &["B"]),
            ("/** <!doctype\n>@see B */", &["B"]),
            ("/** <![CDATA[ {@link B} ]]> {@link C} */", &["C"]),
            ("/** <![CDATA[ {@link B} */", &[]),
            ("/** <![CDATA[ ]>]] > {@link B} ]]]> {@link C} */", &["C"]),
            ("/** <![CDATA[]]>{@link B} */", &["B"]),
            ("/** <![CDATA{@link B}]]> */", &["B"]),
            ("/** <![cdata[ {@link B} ]]> */", &["B"]),
            ("/** <![CDATA[\n]]>@see B */", &["B"]),
        ];
        for (comment, expected) in cases {
            let names: Vec<String> = parse(comment).into_iter().flatten().collect();

            assert_eq!(names, expected, "{comment:?}");
        }
    }
}
