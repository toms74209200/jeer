use std::collections::BTreeMap;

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
    text: String,
    ends: Vec<usize>,
    ranges: Vec<Range>,
    line_range: Range,
    spaces: String,
    newlines: usize,
}

#[derive(Debug, Default)]
pub struct JavaOutput {
    pub input_lines: Vec<Option<(usize, usize)>>,
    pub blank_lines: BTreeMap<usize, BlankLine>,
    pub taken: Vec<bool>,
    pub pending: Pending,
    pub eof: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Lines {
    pub text: String,
    ends: Vec<usize>,
    pub ranges: Vec<Range>,
}

impl Pending {
    fn word(&mut self, word: &str, range: Range) {
        if word.is_empty() {
            return;
        }
        for _ in 0..std::mem::take(&mut self.newlines) {
            if !self.text.is_empty() {
                self.text.push('\n');
                self.ends.push(self.text.len());
                self.ranges.push(std::mem::take(&mut self.line_range));
            }
        }
        self.text.push_str(&self.spaces);
        self.spaces.clear();
        self.text.push_str(word);
        self.line_range = union(self.line_range, range);
    }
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
            let pending = &mut self.pending;
            let rest = text
                .bytes()
                .enumerate()
                .filter(|(_, byte)| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
                .fold(0, |start, (at, byte)| {
                    pending.word(&text[start..at], range);
                    match byte {
                        b' ' | b'\t' => pending.spaces.push(char::from(byte)),
                        b'\n' if text[..at].ends_with('\r') => {}
                        _ => {
                            pending.spaces.clear();
                            pending.newlines += 1;
                        }
                    }
                    at + 1
                });
            pending.word(&text[rest..], range);
        }
        if let Some((_, high)) = range {
            self.pending.last = high;
        }
    }

    fn indent(&mut self, indent: usize) {
        self.pending.spaces.extend(std::iter::repeat_n(' ', indent));
    }
}

impl From<JavaOutput> for Lines {
    fn from(output: JavaOutput) -> Self {
        let JavaOutput {
            pending:
                Pending {
                    mut text,
                    mut ends,
                    ranges,
                    line_range,
                    ..
                },
            eof,
            ..
        } = output;
        let start = ends.last().copied().unwrap_or(0);
        let last_range = match (text[start..].chars().all(char::is_whitespace), line_range) {
            (false, range) => {
                text.push('\n');
                ends.push(text.len());
                Some(range)
            }
            (true, Some(range)) => {
                text.truncate(start);
                Some(Some(range))
            }
            (true, None) => {
                text.truncate(start);
                None
            }
        };
        Lines {
            text,
            ends,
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
        let reached = || self.ranges.iter().take(self.ends.len() + 1);
        Some((reached().position(holds)?, reached().rposition(holds)? + 1))
    }

    pub fn start(&self, line: usize) -> usize {
        match line.checked_sub(1) {
            None => 0,
            Some(previous) => self.ends.get(previous).map_or(self.text.len(), |end| *end),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_append_with_text_newlines_and_indents_then_returns_lines_as_java_output_does() {
        let cases: [(&[(&str, usize)], &str); 6] = [
            (&[("a", 0), ("\n", 4), ("b", 0)], "a\n    b\n"),
            (&[("a", 0), ("\n", 0), ("\n", 0), ("b", 0)], "a\nb\n"),
            (&[("a  ", 0), ("\n", 0), ("b", 0)], "a\nb\n"),
            (&[("\n", 0), ("a\n\nb", 0), ("  ", 0)], "a\n\nb\n"),
            (&[("a\r\nb\rc\t", 0)], "a\nb\nc\n"),
            (&[("a b\tc", 0)], "a b\tc\n"),
        ];
        for (appends, expected) in cases {
            let mut sink = JavaOutput::default();
            for (text, indent) in appends {
                sink.append(text, None);
                sink.indent(*indent);
            }

            let lines = Lines::from(sink).text;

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

            let lines = Lines::from(output);
            let written: Vec<&str> = lines.text.split_terminator('\n').collect();
            assert_eq!(written, expected, "{input_lines:?} {blank:?}");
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
                    text: "ab\nc\n".to_owned(),
                    ends: vec![3, 5],
                    ranges: vec![Some((Some(0), 2)), Some((Some(2), 3)), Some((Some(3), 4))],
                },
            ),
            (
                vec![("a", Some((Some(0), 1))), ("\n\n", None), ("b", None)],
                2,
                Lines {
                    text: "a\n\nb\n".to_owned(),
                    ends: vec![2, 3, 5],
                    ranges: vec![Some((Some(0), 1)), None, None, Some((Some(2), 3))],
                },
            ),
            (
                vec![("/* a\n b */", Some((Some(0), 1)))],
                1,
                Lines {
                    text: "/* a\n b */\n".to_owned(),
                    ends: vec![5, 11],
                    ranges: vec![Some((Some(0), 1)), Some((Some(0), 1)), Some((Some(1), 2))],
                },
            ),
            (
                vec![("a", Some((Some(0), 1))), ("\n", None), (" ", None)],
                1,
                Lines {
                    text: "a\n".to_owned(),
                    ends: vec![2],
                    ranges: vec![Some((Some(0), 1)), Some((Some(1), 2))],
                },
            ),
            (
                vec![("\u{c}", Some((None, 0))), ("\n", Some((None, 0)))],
                0,
                Lines {
                    text: String::new(),
                    ends: Vec::new(),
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
                    text: "\u{c}\n\u{c}// x\n".to_owned(),
                    ends: vec![2, 8],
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
                "a\nb\nc\n",
                vec![2, 4, 6],
                vec![
                    Some((Some(0), 1)),
                    Some((Some(1), 2)),
                    Some((Some(1), 3)),
                    Some((Some(3), 4)),
                ],
                1,
                Some((1, 3)),
            ),
            ("", vec![], vec![Some((Some(0), 1))], 0, Some((0, 1))),
            ("", vec![], vec![Some((None, 1))], 0, Some((0, 1))),
            (
                "",
                vec![],
                vec![Some((None, 0)), Some((Some(0), 1))],
                0,
                None,
            ),
            (
                "a\n",
                vec![2],
                vec![Some((Some(0), 1)), Some((None, 0)), Some((Some(1), 2))],
                1,
                None,
            ),
            (
                "a\n\n",
                vec![2, 3],
                vec![Some((Some(0), 1)), None, Some((Some(1), 2))],
                1,
                Some((2, 3)),
            ),
        ];
        for (text, ends, ranges, k, expected) in cases {
            let lines = Lines {
                text: text.to_owned(),
                ends,
                ranges,
            };

            let held = lines.holding(k);

            assert_eq!(held, expected, "{lines:?} {k}");
        }
    }

    #[test]
    fn when_start_with_each_place_of_a_line_then_returns_where_its_text_starts() {
        let cases = [(0, 0), (1, 2), (2, 5), (3, 5)];
        for (line, expected) in cases {
            let mut output = JavaOutput::default();
            output.append("a\nbc", None);
            let lines = Lines::from(output);

            let start = lines.start(line);

            assert_eq!(start, expected, "{line}");
        }
    }
}
