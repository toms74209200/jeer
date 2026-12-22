use std::collections::HashMap;

use super::doc::{BreakTag, Range, Sink, union};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlankLine {
    Yes,
    No,
    Preserve,
    Conditional(Vec<BreakTag>),
}

impl BlankLine {
    pub fn merge(self, other: BlankLine) -> BlankLine {
        match (self, other) {
            (BlankLine::Conditional(mut tags), BlankLine::Conditional(more)) => {
                tags.extend(more);
                BlankLine::Conditional(tags)
            }
            (BlankLine::Conditional(_), other) => other,
            (simple @ (BlankLine::Yes | BlankLine::No | BlankLine::Preserve), _) => simple,
        }
    }

    fn wanted(&self, taken: &[bool]) -> Option<bool> {
        match self {
            BlankLine::Yes => Some(true),
            BlankLine::No => Some(false),
            BlankLine::Preserve => None,
            BlankLine::Conditional(tags) => tags
                .iter()
                .any(|tag| taken.get(tag.0) == Some(&true))
                .then_some(true),
        }
    }
}

#[derive(Debug, Default)]
pub struct Pending {
    input_line: usize,
    last: usize,
    lines: Vec<String>,
    ranges: Vec<Range>,
    line: String,
    line_range: Range,
    spaces: String,
    newlines: usize,
}

#[derive(Debug, Default)]
pub struct JavaOutput {
    pub input_lines: Vec<Option<(usize, usize)>>,
    pub blank_lines: HashMap<usize, BlankLine>,
    pub taken: Vec<bool>,
    pub pending: Pending,
    pub eof: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Lines {
    pub lines: Vec<String>,
    pub ranges: Vec<Range>,
}

impl Sink for JavaOutput {
    fn append(&mut self, text: &str, range: Range) {
        if let Some((low, _)) = range {
            let mut saw_newlines = false;
            while let Some(line) = self.input_lines.get(self.pending.input_line) {
                match line {
                    None => saw_newlines = true,
                    Some((_, high)) if Some(*high) <= low => {}
                    Some(_) => break,
                }
                self.pending.input_line += 1;
            }
            let wanted = self
                .blank_lines
                .get(&self.pending.last)
                .map_or(Some(false), |blank| blank.wanted(&self.taken));
            let comment = text.starts_with("//") || text.starts_with("/*");
            if (saw_newlines && comment) || wanted.unwrap_or(saw_newlines) {
                self.pending.newlines += 1;
            }
        }
        if let "\n" | "\r\n" | "\r" = text {
            self.pending.newlines = self.pending.newlines.max(1);
            self.pending.spaces.clear();
        } else {
            let mut chars = text.chars().peekable();
            while let Some(c) = chars.next() {
                match c {
                    ' ' | '\t' => self.pending.spaces.push(c),
                    '\r' | '\n' => {
                        if c == '\r' && chars.peek() == Some(&'\n') {
                            chars.next();
                        }
                        self.pending.spaces.clear();
                        self.pending.newlines += 1;
                    }
                    _ => {
                        while self.pending.newlines > 0 {
                            if !self.pending.lines.is_empty() || !self.pending.line.is_empty() {
                                self.pending
                                    .lines
                                    .push(std::mem::take(&mut self.pending.line));
                                self.pending
                                    .ranges
                                    .push(std::mem::take(&mut self.pending.line_range));
                            }
                            self.pending.newlines -= 1;
                        }
                        self.pending.line.push_str(&self.pending.spaces);
                        self.pending.spaces.clear();
                        self.pending.line.push(c);
                        self.pending.line_range = union(self.pending.line_range, range);
                    }
                }
            }
        }
        if let Some((_, high)) = range {
            self.pending.last = high;
        }
    }

    fn indent(&mut self, indent: usize) {
        self.pending.spaces.push_str(&" ".repeat(indent));
    }
}

impl From<JavaOutput> for Lines {
    fn from(output: JavaOutput) -> Self {
        let JavaOutput {
            pending:
                Pending {
                    lines,
                    ranges,
                    line,
                    line_range,
                    ..
                },
            eof,
            ..
        } = output;
        let (last_line, last_range) = match (line.chars().all(char::is_whitespace), line_range) {
            (false, range) => (Some(line), Some(range)),
            (true, Some(range)) => (None, Some(Some(range))),
            (true, None) => (None, None),
        };
        Lines {
            lines: lines.into_iter().chain(last_line).collect(),
            ranges: ranges
                .into_iter()
                .chain(last_range)
                .chain([Some((Some(eof), eof + 1))])
                .collect(),
        }
    }
}

impl Lines {
    pub fn holding(&self, k: usize) -> Option<(usize, usize)> {
        let holds = |range: &Range| range.is_some_and(|(low, high)| low <= Some(k) && k < high);
        let reached = || self.ranges.iter().take(self.lines.len() + 1);
        Some((reached().position(holds)?, reached().rposition(holds)? + 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_append_with_text_newlines_and_indents_then_returns_lines_as_java_output_does() {
        let cases: [(&[(&str, usize)], &str); 5] = [
            (&[("a", 0), ("\n", 4), ("b", 0)], "a\n    b"),
            (&[("a", 0), ("\n", 0), ("\n", 0), ("b", 0)], "a\nb"),
            (&[("a  ", 0), ("\n", 0), ("b", 0)], "a\nb"),
            (&[("\n", 0), ("a\n\nb", 0), ("  ", 0)], "a\n\nb"),
            (&[("a\r\nb\rc\t", 0)], "a\nb\nc"),
        ];
        for (appends, expected) in cases {
            let mut sink = JavaOutput::default();
            for (text, indent) in appends {
                sink.append(text, None);
                sink.indent(*indent);
            }

            let lines = Lines::from(sink).lines.join("\n");

            assert_eq!(lines, expected, "{appends:?}");
        }
    }

    #[test]
    fn when_append_with_blank_line_requests_then_returns_blank_lines_as_java_output_does() {
        let cases = [
            (vec![Some((0, 1)), None, Some((1, 2))], None, vec!["a", "b"]),
            (
                vec![Some((0, 1)), None, Some((1, 2))],
                Some(BlankLine::Preserve),
                vec!["a", "", "b"],
            ),
            (
                vec![Some((0, 1)), None, Some((1, 2))],
                Some(BlankLine::No),
                vec!["a", "b"],
            ),
            (
                vec![Some((0, 1)), Some((1, 2))],
                Some(BlankLine::Yes),
                vec!["a", "", "b"],
            ),
            (
                vec![Some((0, 1)), Some((1, 2))],
                Some(BlankLine::Preserve),
                vec!["a", "b"],
            ),
            (
                vec![Some((0, 1)), Some((1, 2))],
                Some(BlankLine::Conditional(vec![BreakTag(0)])),
                vec!["a", "", "b"],
            ),
            (
                vec![Some((0, 1)), Some((1, 2))],
                Some(BlankLine::Conditional(vec![BreakTag(1)])),
                vec!["a", "b"],
            ),
        ];
        for (input_lines, blank, expected) in cases {
            let blank_lines = blank.iter().map(|b| (1, b.clone())).collect();
            let mut output = JavaOutput {
                input_lines: input_lines.clone(),
                blank_lines,
                taken: vec![true, false],
                ..JavaOutput::default()
            };

            output.append("a", Some((Some(0), 1)));
            output.append("\n", None);
            output.append("b", Some((Some(1), 2)));

            let lines = Lines::from(output).lines;
            assert_eq!(lines, expected, "{input_lines:?} {blank:?}");
        }
    }

    #[test]
    fn when_merge_with_blank_lines_then_returns_the_request_gjf_keeps() {
        let cases = [
            (BlankLine::Yes, BlankLine::No, BlankLine::Yes),
            (BlankLine::Preserve, BlankLine::Yes, BlankLine::Preserve),
            (
                BlankLine::Conditional(vec![BreakTag(0)]),
                BlankLine::No,
                BlankLine::No,
            ),
            (
                BlankLine::Conditional(vec![BreakTag(0)]),
                BlankLine::Conditional(vec![BreakTag(1)]),
                BlankLine::Conditional(vec![BreakTag(0), BreakTag(1)]),
            ),
        ];
        for (first, second, expected) in cases {
            let merged = first.clone().merge(second.clone());

            assert_eq!(merged, expected, "{first:?} {second:?}");
        }
    }

    #[test]
    fn when_lines_with_ranged_appends_then_returns_each_line_range_then_the_eof_range() {
        let cases = [
            (
                vec![
                    ("a", Some((Some(0), 1))),
                    ("b", Some((Some(1), 2))),
                    ("\n", None),
                    ("c", Some((Some(2), 3))),
                ],
                3,
                Lines {
                    lines: vec!["ab".to_owned(), "c".to_owned()],
                    ranges: vec![Some((Some(0), 2)), Some((Some(2), 3)), Some((Some(3), 4))],
                },
            ),
            (
                vec![("a", Some((Some(0), 1))), ("\n\n", None), ("b", None)],
                2,
                Lines {
                    lines: vec!["a".to_owned(), String::new(), "b".to_owned()],
                    ranges: vec![Some((Some(0), 1)), None, None, Some((Some(2), 3))],
                },
            ),
            (
                vec![("/* a\n b */", Some((Some(0), 1)))],
                1,
                Lines {
                    lines: vec!["/* a".to_owned(), " b */".to_owned()],
                    ranges: vec![Some((Some(0), 1)), Some((Some(0), 1)), Some((Some(1), 2))],
                },
            ),
            (
                vec![("a", Some((Some(0), 1))), ("\n", None), (" ", None)],
                1,
                Lines {
                    lines: vec!["a".to_owned()],
                    ranges: vec![Some((Some(0), 1)), Some((Some(1), 2))],
                },
            ),
            (
                vec![("\u{c}", Some((None, 0))), ("\n", Some((None, 0)))],
                0,
                Lines {
                    lines: Vec::new(),
                    ranges: vec![Some((None, 0)), Some((Some(0), 1))],
                },
            ),
            (
                vec![
                    ("\u{c}", Some((None, 0))),
                    ("\n", Some((None, 0))),
                    ("\u{c}", Some((None, 0))),
                    ("// x", Some((Some(0), 1))),
                ],
                1,
                Lines {
                    lines: vec!["\u{c}".to_owned(), "\u{c}// x".to_owned()],
                    ranges: vec![Some((None, 0)), Some((None, 1)), Some((Some(1), 2))],
                },
            ),
        ];
        for (appends, eof, expected) in cases {
            let mut output = JavaOutput {
                eof,
                ..JavaOutput::default()
            };
            for (text, range) in appends.iter().copied() {
                output.append(text, range);
            }

            let lines = Lines::from(output);

            assert_eq!(lines, expected, "{appends:?}");
        }
    }

    #[test]
    fn when_holding_with_each_place_of_an_index_then_returns_the_lines_gjf_maps_it_to() {
        let cases = [
            (
                vec!["a", "b", "c"],
                vec![
                    Some((Some(0), 1)),
                    Some((Some(1), 2)),
                    Some((Some(1), 3)),
                    Some((Some(3), 4)),
                ],
                1,
                Some((1, 3)),
            ),
            (vec![], vec![Some((Some(0), 1))], 0, Some((0, 1))),
            (vec![], vec![Some((None, 1))], 0, Some((0, 1))),
            (vec![], vec![Some((None, 0)), Some((Some(0), 1))], 0, None),
            (
                vec!["a"],
                vec![Some((Some(0), 1)), Some((None, 0)), Some((Some(1), 2))],
                1,
                None,
            ),
            (
                vec!["a", ""],
                vec![Some((Some(0), 1)), None, Some((Some(1), 2))],
                1,
                Some((2, 3)),
            ),
        ];
        for (lines, ranges, k, expected) in cases {
            let lines = Lines {
                lines: lines.into_iter().map(str::to_owned).collect(),
                ranges,
            };

            let held = lines.holding(k);

            assert_eq!(held, expected, "{lines:?} {k}");
        }
    }
}
