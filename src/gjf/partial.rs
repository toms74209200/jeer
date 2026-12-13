use super::builder::Region;
use super::doc::Range;
use super::input::{Input, Token};
use super::output::Lines;
use super::reflow::Replacement;

pub struct Formatted {
    pub input: Input,
    pub lines: Lines,
    pub regions: Vec<Region>,
}

impl Formatted {
    pub fn replacements(
        &self,
        text: &str,
        ranges: impl Iterator<Item = (usize, usize)>,
    ) -> Vec<Replacement> {
        let tokens = || self.input.tokens.iter().chain([&self.input.eof]);
        let region = |k: usize| {
            self.regions
                .iter()
                .find(|(first, last)| (*first..=*last).contains(&k))
        };
        let breakable = ranges.filter_map(|(start, end)| {
            let enclosed: Vec<&Token> = tokens()
                .filter(|token| {
                    let (_, first) = token.first();
                    let (_, last) = token.last();
                    first.position < end && last.position + last.text.len() > start
                })
                .collect();
            let (low, _) = region(enclosed.first()?.index)?;
            let (_, high) = region(enclosed.last()?.index)?;
            Some((*low, *high + 1))
        });
        let merged = breakable.fold(Vec::<Region>::new(), |mut merged, (low, high)| {
            match merged.last_mut() {
                Some((_, previous)) if low <= *previous => *previous = high.max(*previous),
                Some(_) | None => merged.push((low, high)),
            }
            merged
        });
        let Lines { lines, ranges } = &self.lines;
        let lines_of = |k: usize| {
            let containing = |range: &Range| range.is_some_and(|(low, high)| low <= k && k < high);
            Some((
                ranges.iter().position(containing)?,
                ranges.iter().rposition(containing)? + 1,
            ))
        };
        let token_of = |k: usize| {
            tokens().find(|token| {
                let (first, _) = token.first();
                let (last, _) = token.last();
                first <= k && k <= last
            })
        };
        merged
            .into_iter()
            .filter_map(|(low, high)| {
                let (start_index, start) = token_of(low)?.first();
                let (end_index, end) = token_of(high - 1)?.last();
                let replace_from = text[..start.position]
                    .trim_end_matches(char::is_whitespace)
                    .len();
                let (first_line, _) = lines_of(start_index)?;
                let (_, last_line) = lines_of(end_index)?;
                let blank_before = lines
                    .iter()
                    .take(first_line)
                    .rev()
                    .take_while(|line| line.is_empty())
                    .count();
                let written: String = lines
                    .iter()
                    .enumerate()
                    .take(last_line)
                    .skip(first_line - blank_before)
                    .map(|(index, line)| match index {
                        0 => line.clone(),
                        _ => format!("\n{line}"),
                    })
                    .collect();
                let ended = match end_index + 1 == self.input.eof.index {
                    true => text.len(),
                    false => end.position + end.text.len(),
                };
                let rest = &text[ended..];
                let spaces = rest.len() - rest.trim_start_matches(char::is_whitespace).len();
                let newline = rest[..spaces].rfind('\n');
                let blank_after = lines
                    .iter()
                    .skip(last_line)
                    .take_while(|line| line.chars().all(char::is_whitespace))
                    .count();
                let separator = match newline {
                    Some(_) => "",
                    None => "\n",
                };
                Some((
                    (replace_from, ended + newline.unwrap_or(spaces)),
                    written + separator + &"\n".repeat(blank_after),
                ))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::parser;

    #[test]
    fn when_replacements_with_character_ranges_then_returns_what_gjf_replaces_on_its_regions() {
        let cases = [
            (
                "package p;\n\nimport a.B;\n\nclass A {\n  int a;\n\n  int b;\n}\n",
                vec![(8, 9)],
                vec![((0, 11), "package p;\n")],
            ),
            (
                "package p;\n\nimport a.B;\n\nclass A {\n  int a;\n\n  int b;\n}\n",
                vec![(19, 22)],
                vec![((10, 24), "\n\nimport a.B;\n")],
            ),
            (
                "package p;\n\nimport a.B;\n\nclass A {\n  int a;\n\n  int b;\n}\n",
                vec![(31, 32)],
                vec![((23, 34), "\n\nclass A {")],
            ),
            (
                "package p;\n\nimport a.B;\n\nclass A {\n  int a;\n\n  int b;\n}\n",
                vec![(41, 42)],
                vec![((34, 44), "\n  int a;\n")],
            ),
            (
                "package p;\n\nimport a.B;\n\nclass A {\n  int a;\n\n  int b;\n}\n",
                vec![(51, 52)],
                vec![((43, 53), "\n\n  int b;")],
            ),
            (
                "package p;\n\nimport a.B;\n\nclass A {\n  int a;\n\n  int b;\n}\n",
                vec![(47, 50), (51, 52)],
                vec![((43, 53), "\n\n  int b;")],
            ),
            (
                "package p;\n\nimport a.B;\n\nclass A {\n  int a;\n\n  int b;\n}\n",
                vec![(41, 42), (51, 52)],
                vec![((34, 53), "\n  int a;\n\n  int b;")],
            ),
            (
                "package p;\n\nimport a.B;\n\nclass A {\n  int a;\n\n  int b;\n}\n",
                vec![(8, 9), (51, 52)],
                vec![((0, 11), "package p;\n"), ((43, 53), "\n\n  int b;")],
            ),
            (
                "package p;\n\nimport a.B;\n\nclass A {\n  int a;\n\n  int b;\n}\n",
                vec![(54, 55)],
                vec![((53, 56), "\n}\n")],
            ),
            (
                "class A {}\n// end\n",
                vec![(6, 7)],
                vec![((0, 10), "class A {}")],
            ),
            (
                "class A {}\n// end\n",
                vec![(11, 17)],
                vec![((10, 18), "\n// end\n")],
            ),
            (
                "enum E {\n  X,\n  Y\n}\n",
                vec![(11, 12)],
                vec![((8, 13), "\n  X,")],
            ),
            (
                "enum E {\n  X,\n  Y\n}\n",
                vec![(16, 17)],
                vec![((13, 17), "\n  Y")],
            ),
            (
                "@A\nmodule a.b {\n  requires c;\n\n  exports d;\n}\n",
                vec![(1, 2)],
                vec![((0, 15), "@A\nmodule a.b {")],
            ),
            (
                "@A\nmodule a.b {\n  requires c;\n\n  exports d;\n}\n",
                vec![(27, 28)],
                vec![((15, 30), "\n  requires c;\n")],
            ),
            (
                "@A\nmodule a.b {\n  requires c;\n\n  exports d;\n}\n",
                vec![(41, 42)],
                vec![((29, 43), "\n\n  exports d;")],
            ),
        ];
        for (source, ranges, expected) in cases {
            let unit = parser::parse(source).ok();
            let formatted = unit.and_then(|unit| crate::gjf::format_cleaned(source, &unit).ok());

            let replacements =
                formatted.map(|formatted| formatted.replacements(source, ranges.iter().copied()));

            let expected = expected
                .into_iter()
                .map(|(range, text)| (range, text.to_owned()))
                .collect();
            assert_eq!(replacements, Some(expected), "{source:?} {ranges:?}");
        }
    }
}
