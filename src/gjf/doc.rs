use std::borrow::Cow;

use crate::lexer;
use crate::lexer::token::{Token, TokenKind};

pub const MAX_LINE_WIDTH: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakMode {
    Unified,
    Fill,
    Forced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BreakTag(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HugPoint(pub usize);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Indent {
    Const(i32),
    If(BreakTag, Box<Indent>, Box<Indent>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderMark {
    Start,
    End,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Break {
    pub mode: BreakMode,
    pub flat: &'static str,
    pub plus_indent: Indent,
    pub tag: Option<BreakTag>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group<'s> {
    plus_indent: Indent,
    docs: Vec<Doc<'s>>,
    width: usize,
    range: Range,
}

pub type Range = Option<(Option<usize>, usize)>;

pub(super) fn union(a: Range, b: Range) -> Range {
    match (a, b) {
        (Some((low, high)), Some((other_low, other_high))) => {
            Some((low.min(other_low), high.max(other_high)))
        }
        (Some(range), None) | (None, Some(range)) => Some(range),
        (None, None) => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice<'s> {
    pub hugged_plus_indent: Indent,
    pub prefix_width: usize,
    pub fallback: Group<'s>,
    pub fallback_if_flat_on_next_line: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Doc<'s> {
    Text(&'s str, Range),
    Lines(Vec<String>, Range),
    Comment {
        text: &'s str,
        position: usize,
        flat: Cow<'s, str>,
        width: usize,
        range: Range,
    },
    Space,
    Header(HeaderMark),
    Break(Break),
    Group(Group<'s>),
    Arguments(Group<'s>),
    Choice(Box<Choice<'s>>),
    Marker(HugPoint),
}

pub trait Comments {
    fn rewrite(&self, text: &str, position: usize, max_width: usize, column: usize) -> String;
}

impl<F: Fn(&str, usize, usize, usize) -> String> Comments for F {
    fn rewrite(&self, text: &str, position: usize, max_width: usize, column: usize) -> String {
        self(text, position, max_width, column)
    }
}

pub trait Sink {
    fn append(&mut self, text: &str, range: Range);
    fn indent(&mut self, indent: usize);
}

fn total_width(docs: &[Doc]) -> usize {
    let mut width = 0;
    for doc in docs {
        width = (width + doc.width()).min(MAX_LINE_WIDTH);
        if width == MAX_LINE_WIDTH {
            return width;
        }
    }
    width
}

fn append_flat(docs: &[Doc], flat: &mut String) {
    for doc in docs {
        match doc {
            Doc::Text(text, _) => flat.push_str(text),
            Doc::Comment { flat: text, .. } => flat.push_str(text),
            Doc::Break(separator) => flat.push_str(separator.flat),
            Doc::Group(group) | Doc::Arguments(group) => append_flat(&group.docs, flat),
            Doc::Choice(choice) => append_flat(&choice.fallback.docs, flat),
            Doc::Space => flat.push(' '),
            Doc::Lines(..) | Doc::Header(_) | Doc::Marker(_) => {}
        }
    }
}

fn width_before(mut widths: impl Iterator<Item = (Option<usize>, usize)>) -> Option<usize> {
    let found = widths.try_fold(0, |width, (before, own)| match (before, width + own) {
        (Some(before), _) => Err(Some((width + before).min(MAX_LINE_WIDTH))),
        (None, after) if after >= MAX_LINE_WIDTH => Err(None),
        (None, after) => Ok(after),
    });
    found.err().flatten()
}

fn first_break(text: &str) -> Option<usize> {
    let index = text.find(['\n', '\r'])?;
    let before: usize = text[..index].chars().map(char::len_utf16).sum();
    match text[index..].starts_with("\r\n") {
        true => Some(before + 2),
        false => Some(before + 1),
    }
}

pub fn parameter_comment(text: &str) -> Option<String> {
    let java_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r');
    let inner = text.strip_prefix("/*")?.strip_suffix("*/")?;
    let name = inner
        .trim_start_matches(java_space)
        .strip_suffix(|c| c == '=')
        .map(|n| n.trim_end_matches(java_space));
    let name = name.or_else(|| {
        let before = inner.trim_end_matches(java_space).strip_suffix('=')?;
        Some(before.trim_matches(java_space))
    })?;
    let identifier = name.strip_suffix("...").unwrap_or(name);
    let tokens = lexer::scan(identifier).ok()?.tokens;
    match (tokens.as_slice(), identifier.contains('\\')) {
        (
            [
                Token {
                    kind:
                        TokenKind::Identifier
                        | TokenKind::Keyword(_)
                        | TokenKind::True
                        | TokenKind::False
                        | TokenKind::Null,
                    ..
                },
            ],
            false,
        ) => Some(format!("/* {name}= */")),
        _ => None,
    }
}

impl Break {
    fn width(&self) -> usize {
        match self.mode {
            BreakMode::Forced => MAX_LINE_WIDTH,
            BreakMode::Unified | BreakMode::Fill => self.flat.chars().map(char::len_utf16).sum(),
        }
    }
}

impl<'s> Group<'s> {
    pub fn hugged_width_before(&self, marker: HugPoint) -> Option<usize> {
        let hugged = self.docs.iter().flat_map(|doc| match doc {
            Doc::Arguments(arguments) => arguments.docs.as_slice(),
            other => std::slice::from_ref(other),
        });
        let widths = hugged.map(|doc| match doc {
            Doc::Break(Break {
                mode: BreakMode::Forced,
                ..
            }) => None,
            Doc::Break(separator) => Some((None, Doc::Text(separator.flat, None).width())),
            other => Some((other.width_before(marker), other.width())),
        });
        let widths: Option<Vec<(Option<usize>, usize)>> = widths.collect();
        width_before(widths?.into_iter())
    }

    pub fn new(plus_indent: Indent, docs: Vec<Doc<'s>>) -> Group<'s> {
        let width = total_width(&docs);
        let range = docs.iter().map(Doc::range).fold(None, union);
        Group {
            plus_indent,
            docs,
            width,
            range,
        }
    }
}

impl<'s> Doc<'s> {
    pub fn comment(text: &'s str, position: usize, range: Range) -> Doc<'s> {
        let parameter = parameter_comment(text);
        let flat = match (
            text.starts_with("//") && !text.starts_with("// "),
            parameter,
        ) {
            (true, _) => Cow::Owned(format!("// {}", &text[2..])),
            (false, Some(reformatted)) => Cow::Owned(reformatted),
            (false, None) => Cow::Borrowed(text),
        };
        let width = match (
            text.starts_with("//") || text.starts_with("/*"),
            first_break(text),
        ) {
            (true, Some(second_line)) => second_line,
            (false, Some(_)) => MAX_LINE_WIDTH,
            (_, None) => flat.chars().map(char::len_utf16).sum(),
        };
        Doc::Comment {
            text,
            position,
            flat,
            width,
            range,
        }
    }

    pub fn width_before(&self, marker: HugPoint) -> Option<usize> {
        match self {
            Doc::Marker(point) if *point == marker => Some(0),
            Doc::Group(group) | Doc::Arguments(group) => width_before(
                group
                    .docs
                    .iter()
                    .map(|doc| (doc.width_before(marker), doc.width())),
            ),
            Doc::Choice(choice) => {
                let docs = choice.fallback.docs.iter();
                width_before(docs.map(|doc| (doc.width_before(marker), doc.width())))
            }
            Doc::Marker(_)
            | Doc::Text(..)
            | Doc::Lines(..)
            | Doc::Comment { .. }
            | Doc::Space
            | Doc::Header(_)
            | Doc::Break(_) => None,
        }
    }

    pub fn range(&self) -> Range {
        match self {
            Doc::Text(_, range) | Doc::Lines(_, range) | Doc::Comment { range, .. } => *range,
            Doc::Group(group) | Doc::Arguments(group) => group.range,
            Doc::Choice(choice) => choice.fallback.range,
            Doc::Space | Doc::Header(_) | Doc::Break(_) | Doc::Marker(_) => None,
        }
    }

    pub fn width(&self) -> usize {
        match self {
            Doc::Text(text, _) => match first_break(text) {
                Some(_) => MAX_LINE_WIDTH,
                None => text.chars().map(char::len_utf16).sum(),
            },
            Doc::Lines(..) => MAX_LINE_WIDTH,
            Doc::Comment { width, .. } => *width,
            Doc::Space => 1,
            Doc::Header(_) | Doc::Marker(_) => 0,
            Doc::Break(separator) => separator.width(),
            Doc::Group(group) | Doc::Arguments(group) => group.width,
            Doc::Choice(choice) => choice.fallback.width,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Action<'d> {
    Flat(&'d Group<'d>),
    Borrowed(&'d str, Range),
    Owned(String, Range),
    Newline(usize),
    IndentTo(usize),
}

#[derive(Debug, Clone, Copy)]
struct State {
    indent: i32,
    column: usize,
}

enum Ended {
    Yes,
    No,
}

#[derive(Debug, Clone, Copy)]
enum Trial {
    LineEnded(usize),
    Fit(usize),
}

struct Solver<'a, 'd> {
    max_width: usize,
    comments: &'a dyn Comments,
    actions: Vec<Action<'d>>,
    tags: Vec<bool>,
    first_line_ended: bool,
    first_line_end_column: usize,
    line_indent: usize,
    header_indents: Vec<usize>,
    trial_tags: Vec<Vec<(BreakTag, bool)>>,
}

impl Indent {
    pub fn eval(&self, tags: &[bool]) -> i32 {
        match self {
            Indent::Const(n) => *n,
            Indent::If(tag, then, otherwise) => match tags.get(tag.0) {
                Some(true) => then.eval(tags),
                Some(false) | None => otherwise.eval(tags),
            },
        }
    }
}

impl<'d> Solver<'_, 'd> {
    fn group(&mut self, group: &'d Group<'d>, state: State) -> State {
        if state.column + group.width <= self.max_width {
            self.actions.push(Action::Flat(group));
            return State {
                column: state.column + group.width,
                ..state
            };
        }
        let indent = state.indent + group.plus_indent.eval(&self.tags);
        let mut inner = State {
            indent,
            column: state.column,
        };
        let mut before: Option<&'d Break> = None;
        let mut previous_fits = true;
        let mut start = 0;
        for (index, doc) in group.docs.iter().enumerate() {
            if let Doc::Break(separator) = doc {
                let (next, fits) =
                    self.segment(before, &group.docs[start..index], previous_fits, inner);
                inner = next;
                if self.first_line_ended {
                    return State {
                        column: inner.column,
                        ..state
                    };
                }
                previous_fits = fits;
                before = Some(separator);
                start = index + 1;
            }
        }
        let (end, _) = self.segment(before, &group.docs[start..], previous_fits, inner);
        State {
            column: end.column,
            ..state
        }
    }

    fn segment(
        &mut self,
        before: Option<&'d Break>,
        segment: &'d [Doc<'d>],
        previous_fits: bool,
        mut state: State,
    ) -> (State, bool) {
        let width = total_width(segment);
        if let Some(separator) = before {
            let taken = match separator.mode {
                BreakMode::Unified | BreakMode::Forced => true,
                BreakMode::Fill => {
                    !previous_fits || state.column + separator.width() + width > self.max_width
                }
            };
            state = self.break_op(separator, taken, state);
            if self.first_line_ended {
                return (state, true);
            }
        }
        let fits = state.column + width <= self.max_width;
        for doc in segment {
            state = self.leaf(doc, state);
            if self.first_line_ended {
                return (state, fits);
            }
        }
        (state, fits)
    }

    fn break_op(&mut self, separator: &'d Break, taken: bool, state: State) -> State {
        if let Some(tag) = separator.tag {
            if self.tags.len() <= tag.0 {
                self.tags.resize(tag.0 + 1, false);
            }
            if let Some(saved) = self.trial_tags.last_mut() {
                saved.push((tag, self.tags[tag.0]));
            }
            self.tags[tag.0] = taken;
        }
        match taken {
            true => {
                if let Ended::Yes = self.end_line(state.column) {
                    return state;
                }
                let indent = (state.indent + separator.plus_indent.eval(&self.tags))
                    .max(0)
                    .unsigned_abs() as usize;
                self.line_indent = indent;
                self.actions.push(Action::Borrowed("\n", None));
                self.actions.push(Action::IndentTo(indent));
                State {
                    column: indent,
                    ..state
                }
            }
            false => {
                self.actions.push(Action::Borrowed(separator.flat, None));
                State {
                    column: state.column + separator.width(),
                    ..state
                }
            }
        }
    }

    fn text(&mut self, text: &'d str, range: Range, state: State) -> State {
        let width = match first_break(text) {
            Some(second_line) => {
                let _ = self.end_line(state.column + second_line);
                MAX_LINE_WIDTH
            }
            None => text.chars().map(char::len_utf16).sum(),
        };
        self.actions.push(Action::Borrowed(text, range));
        State {
            column: state.column + width,
            ..state
        }
    }

    fn leaf(&mut self, doc: &'d Doc<'d>, state: State) -> State {
        match doc {
            Doc::Marker(_) => state,
            Doc::Group(group) | Doc::Arguments(group) => self.group(group, state),
            Doc::Choice(choice) => self.choice(choice, state),
            Doc::Text(text, range) => self.text(text, *range, state),
            Doc::Lines(lines, range) => {
                let first = lines.first().map_or("", String::as_str);
                let first_width = first.chars().map(char::len_utf16).sum::<usize>();
                if let Ended::Yes = self.end_line(state.column + first_width) {
                    return state;
                }
                let indent = self.line_indent;
                self.actions.push(Action::Borrowed(first, *range));
                let mut newlines = 0;
                for line in lines.iter().skip(1) {
                    newlines += 1;
                    if line.is_empty() {
                        continue;
                    }
                    self.actions.push(Action::Newline(newlines));
                    newlines = 0;
                    if indent > 0 {
                        self.actions.push(Action::IndentTo(indent));
                    }
                    self.actions.push(Action::Borrowed(line, *range));
                }
                if newlines > 0 {
                    self.actions.push(Action::Newline(newlines));
                }
                State {
                    column: state.column + MAX_LINE_WIDTH,
                    ..state
                }
            }
            Doc::Space => {
                self.actions.push(Action::Borrowed(" ", None));
                State {
                    column: state.column + 1,
                    ..state
                }
            }
            Doc::Header(mark) => {
                match mark {
                    HeaderMark::Start => self.header_indents.push(self.line_indent),
                    HeaderMark::End => {
                        self.header_indents.pop();
                    }
                }
                state
            }
            Doc::Comment {
                text,
                position,
                range,
                ..
            } => {
                let rewritten =
                    self.comments
                        .rewrite(text, *position, self.max_width, state.column);
                if let Some(second_line) = first_break(&rewritten) {
                    let _ = self.end_line(state.column + second_line);
                }
                let last_line = rewritten.rsplit(['\n', '\r']).next().unwrap_or_default();
                let column = state.column + last_line.chars().map(char::len_utf16).sum::<usize>();
                self.actions.push(Action::Owned(rewritten, *range));
                State { column, ..state }
            }
            Doc::Break(_) => state,
        }
    }

    fn hugged(&mut self, choice: &'d Choice<'d>, state: State) -> State {
        let start = State {
            indent: state.indent + choice.hugged_plus_indent.eval(&self.tags),
            column: state.column,
        };
        let mut hugged = choice.fallback.docs.iter().flat_map(|doc| match doc {
            Doc::Arguments(arguments) => arguments.docs.as_slice(),
            other => std::slice::from_ref(other),
        });
        let laid = hugged.try_fold(start, |inner, doc| {
            let next = match doc {
                Doc::Break(separator) => self.text(separator.flat, None, inner),
                other => self.leaf(other, inner),
            };
            match self.first_line_ended {
                true => Err(next),
                false => Ok(next),
            }
        });
        let (Ok(end) | Err(end)) = laid;
        State {
            column: end.column,
            ..state
        }
    }

    fn choice(&mut self, choice: &'d Choice<'d>, state: State) -> State {
        let width = choice.fallback.width;
        if state.column + width <= self.max_width {
            self.actions.push(Action::Flat(&choice.fallback));
            return State {
                column: state.column + width,
                ..state
            };
        }
        if choice.fallback_if_flat_on_next_line {
            let docs = &choice.fallback.docs;
            let mut breaks = docs.iter().enumerate().filter_map(|(i, d)| match d {
                Doc::Break(separator) => Some((i, separator)),
                _ => None,
            });
            if let (Some((index, separator)), None) = (breaks.next(), breaks.next()) {
                let indent = (state.indent
                    + choice.fallback.plus_indent.eval(&self.tags)
                    + separator.plus_indent.eval(&self.tags))
                .max(0)
                .unsigned_abs() as usize;
                let prefix_fits = state.column + total_width(&docs[..index]) <= self.max_width;
                if prefix_fits && indent + total_width(&docs[index + 1..]) <= self.max_width {
                    return self.group(&choice.fallback, state);
                }
            }
        }
        let preferred_state = State {
            indent: i32::try_from(self.line_indent).unwrap_or(i32::MAX),
            column: state.column,
        };
        let prefix_end = state.column + choice.prefix_width;
        let on_header_line = self.header_indents.last() == Some(&self.line_indent);
        if prefix_end <= self.max_width && !on_header_line {
            let trial = self.first_line_end(choice, preferred_state);
            let (Trial::LineEnded(column) | Trial::Fit(column)) = trial;
            if prefix_end <= column && column <= self.max_width {
                if let Trial::LineEnded(_) = trial
                    && let Ended::Yes = self.end_line(column)
                {
                    return state;
                }
                let end = self.hugged(choice, preferred_state);
                return State {
                    column: end.column,
                    ..state
                };
            }
        }
        self.group(&choice.fallback, state)
    }

    fn first_line_end(&mut self, choice: &'d Choice<'d>, state: State) -> Trial {
        let mark = self.actions.len();
        let line_indent = self.line_indent;
        let header_indents = self.header_indents.clone();
        self.trial_tags.push(Vec::new());
        let end = self.hugged(choice, state);
        let trial = match self.first_line_ended {
            true => Trial::LineEnded(self.first_line_end_column),
            false => Trial::Fit(end.column),
        };
        self.first_line_ended = false;
        self.line_indent = line_indent;
        self.header_indents = header_indents;
        self.actions.truncate(mark);
        for (tag, previous) in self.trial_tags.pop().unwrap_or_default().into_iter().rev() {
            self.tags[tag.0] = previous;
        }
        trial
    }

    fn end_line(&mut self, column: usize) -> Ended {
        match self.trial_tags.last() {
            Some(_) => {
                self.first_line_ended = true;
                self.first_line_end_column = column;
                Ended::Yes
            }
            None => Ended::No,
        }
    }
}

pub struct Layout<'d> {
    actions: Vec<Action<'d>>,
    pub taken: Vec<bool>,
}

impl Layout<'_> {
    pub fn replay(self, sink: &mut dyn Sink) {
        for action in self.actions {
            match action {
                Action::Flat(group) => {
                    let mut flat = String::with_capacity(group.width);
                    append_flat(&group.docs, &mut flat);
                    sink.append(&flat, group.range)
                }
                Action::Borrowed(text, range) => sink.append(text, range),
                Action::Owned(text, range) => sink.append(&text, range),
                Action::Newline(count) => sink.append(&"\n".repeat(count), None),
                Action::IndentTo(spaces) => sink.indent(spaces),
            }
        }
    }
}

pub fn solve<'d>(doc: &'d Group<'d>, max_width: usize, comments: &dyn Comments) -> Layout<'d> {
    let mut solver = Solver {
        max_width,
        comments,
        actions: Vec::new(),
        tags: Vec::new(),
        first_line_ended: false,
        first_line_end_column: 0,
        line_indent: 0,
        header_indents: Vec::new(),
        trial_tags: Vec::new(),
    };
    let start = State {
        indent: 0,
        column: 0,
    };
    solver.group(doc, start);
    Layout {
        actions: solver.actions,
        taken: solver.tags,
    }
}

#[cfg(test)]
mod tests {
    use super::super::output::{JavaOutput, Lines};
    use super::*;

    #[test]
    fn when_format_with_layout_cases_then_returns_what_gjf_layout_solver_returns() {
        let text = |s: &'static str| Doc::Text(s, None);
        let brk = |mode: BreakMode, flat: &'static str, indent: i32| {
            Doc::Break(Break {
                mode,
                flat,
                plus_indent: Indent::Const(indent),
                tag: None,
            })
        };
        let group = |indent: i32, docs: Vec<Doc<'static>>| Group::new(Indent::Const(indent), docs);
        let modes = |mode: BreakMode| {
            group(
                0,
                vec![
                    text("aaa"),
                    brk(mode, " ", 4),
                    text("bbb"),
                    brk(mode, " ", 4),
                    text("ccc"),
                ],
            )
        };
        let tagged = || {
            let tag = BreakTag(0);
            group(
                0,
                vec![
                    text("first"),
                    Doc::Break(Break {
                        mode: BreakMode::Unified,
                        flat: " ",
                        plus_indent: Indent::Const(4),
                        tag: Some(tag),
                    }),
                    text("second"),
                    Doc::Break(Break {
                        mode: BreakMode::Unified,
                        flat: " ",
                        plus_indent: Indent::If(
                            tag,
                            Box::new(Indent::Const(8)),
                            Box::new(Indent::Const(2)),
                        ),
                        tag: None,
                    }),
                    text("third"),
                ],
            )
        };
        let body = || {
            group(
                0,
                vec![
                    text("{"),
                    brk(BreakMode::Forced, "", 2),
                    text("work();"),
                    brk(BreakMode::Forced, "", 0),
                    text("}"),
                ],
            )
        };
        let hug = || {
            let choice = Doc::Choice(Box::new(Choice {
                hugged_plus_indent: Indent::Const(0),
                prefix_width: 9,
                fallback: group(
                    0,
                    vec![
                        text("call("),
                        brk(BreakMode::Unified, "", 4),
                        Doc::Group(group(
                            0,
                            vec![
                                text("x ->"),
                                Doc::Marker(HugPoint(1)),
                                Doc::Space,
                                Doc::Group(body()),
                            ],
                        )),
                        text(")"),
                    ],
                ),
                fallback_if_flat_on_next_line: false,
            }));
            group(0, vec![choice])
        };
        let next_line = || {
            let choice = Doc::Choice(Box::new(Choice {
                hugged_plus_indent: Indent::Const(0),
                prefix_width: 6,
                fallback: group(
                    0,
                    vec![
                        text("f("),
                        brk(BreakMode::Unified, "", 4),
                        text("x ->"),
                        Doc::Marker(HugPoint(1)),
                        text(" g(x))"),
                    ],
                ),
                fallback_if_flat_on_next_line: true,
            }));
            group(0, vec![choice])
        };
        let hugged = || {
            group(
                0,
                vec![
                    text("{"),
                    brk(BreakMode::Forced, "", 2),
                    text("a();"),
                    brk(BreakMode::Forced, "", 0),
                    text("}"),
                ],
            )
        };
        let header = group(
            0,
            vec![
                Doc::Header(HeaderMark::Start),
                text("if ("),
                Doc::Choice(Box::new(Choice {
                    hugged_plus_indent: Indent::Const(0),
                    prefix_width: 9,
                    fallback: group(
                        0,
                        vec![
                            text("run("),
                            brk(BreakMode::Unified, "", 4),
                            Doc::Group(group(
                                0,
                                vec![
                                    text("() ->"),
                                    Doc::Marker(HugPoint(1)),
                                    Doc::Space,
                                    Doc::Group(hugged()),
                                ],
                            )),
                            text(")"),
                        ],
                    ),
                    fallback_if_flat_on_next_line: false,
                })),
                text(")"),
                Doc::Header(HeaderMark::End),
                text(" {}"),
            ],
        );
        let lines = group(
            2,
            vec![
                text("s ="),
                brk(BreakMode::Forced, " ", 4),
                Doc::Lines(
                    vec![
                        "\"\"\"".into(),
                        "  a".into(),
                        "".into(),
                        "b".into(),
                        "\"\"\";".into(),
                    ],
                    None,
                ),
            ],
        );
        let fallback_next_line = group(
            0,
            vec![Doc::Choice(Box::new(Choice {
                hugged_plus_indent: Indent::Const(0),
                prefix_width: 18,
                fallback: group(
                    0,
                    vec![
                        text("callSomething("),
                        brk(BreakMode::Unified, "", 4),
                        text("x ->"),
                        Doc::Marker(HugPoint(1)),
                        text(" gg(xx))"),
                    ],
                ),
                fallback_if_flat_on_next_line: true,
            }))],
        );
        let nested_choice = || {
            let tag = BreakTag(0);
            let inner = || {
                group(
                    0,
                    vec![
                        text("{"),
                        brk(BreakMode::Forced, "", 2),
                        text("b();"),
                        brk(BreakMode::Forced, "", 0),
                        text("}"),
                    ],
                )
            };
            let outer_body = group(
                0,
                vec![
                    text("{"),
                    Doc::Break(Break {
                        mode: BreakMode::Unified,
                        flat: "",
                        plus_indent: Indent::Const(2),
                        tag: Some(tag),
                    }),
                    Doc::Choice(Box::new(Choice {
                        hugged_plus_indent: Indent::Const(0),
                        prefix_width: 6,
                        fallback: group(
                            0,
                            vec![
                                text("g("),
                                brk(BreakMode::Unified, "", 4),
                                Doc::Group(group(
                                    0,
                                    vec![
                                        text("y ->"),
                                        Doc::Marker(HugPoint(1)),
                                        Doc::Space,
                                        Doc::Group(inner()),
                                    ],
                                )),
                                text(")"),
                            ],
                        ),
                        fallback_if_flat_on_next_line: false,
                    })),
                    Doc::Break(Break {
                        mode: BreakMode::Unified,
                        flat: "",
                        plus_indent: Indent::If(
                            tag,
                            Box::new(Indent::Const(0)),
                            Box::new(Indent::Const(6)),
                        ),
                        tag: None,
                    }),
                    text("}"),
                ],
            );
            let choice = Doc::Choice(Box::new(Choice {
                hugged_plus_indent: Indent::Const(0),
                prefix_width: 6,
                fallback: group(
                    0,
                    vec![
                        text("f("),
                        brk(BreakMode::Unified, "", 4),
                        Doc::Group(group(
                            0,
                            vec![
                                text("x ->"),
                                Doc::Marker(HugPoint(2)),
                                Doc::Space,
                                Doc::Group(outer_body),
                            ],
                        )),
                        text(")"),
                    ],
                ),
                fallback_if_flat_on_next_line: false,
            }));
            group(0, vec![choice])
        };
        let hugged_arguments = || {
            let choice = Doc::Choice(Box::new(Choice {
                hugged_plus_indent: Indent::Const(2),
                prefix_width: 9,
                fallback: group(
                    4,
                    vec![
                        text("call"),
                        Doc::Arguments(group(
                            0,
                            vec![
                                text("("),
                                brk(BreakMode::Unified, "", 4),
                                Doc::Group(group(
                                    0,
                                    vec![
                                        text("x ->"),
                                        Doc::Marker(HugPoint(1)),
                                        Doc::Space,
                                        Doc::Group(body()),
                                    ],
                                )),
                                brk(BreakMode::Unified, " ", 0),
                                text(")"),
                            ],
                        )),
                    ],
                ),
                fallback_if_flat_on_next_line: false,
            }));
            group(0, vec![choice])
        };
        let flat = group(
            0,
            vec![
                text("a"),
                Doc::Space,
                Doc::Group(group(
                    0,
                    vec![text("b"), brk(BreakMode::Unified, ", ", 4), text("c")],
                )),
                Doc::Header(HeaderMark::Start),
                Doc::Choice(Box::new(Choice {
                    hugged_plus_indent: Indent::Const(0),
                    prefix_width: 2,
                    fallback: group(
                        0,
                        vec![
                            text("d"),
                            Doc::Arguments(group(
                                0,
                                vec![
                                    text("("),
                                    Doc::Marker(HugPoint(1)),
                                    brk(BreakMode::Fill, "-", 0),
                                    text(")"),
                                ],
                            )),
                        ],
                    ),
                    fallback_if_flat_on_next_line: true,
                })),
                Doc::Header(HeaderMark::End),
            ],
        );
        let cases = [
            (
                "modes/UNIFIED/20",
                modes(BreakMode::Unified),
                20,
                "aaa bbb ccc",
            ),
            (
                "modes/UNIFIED/8",
                modes(BreakMode::Unified),
                8,
                "aaa\n    bbb\n    ccc",
            ),
            ("modes/FILL/20", modes(BreakMode::Fill), 20, "aaa bbb ccc"),
            (
                "modes/FILL/8",
                modes(BreakMode::Fill),
                8,
                "aaa bbb\n    ccc",
            ),
            (
                "modes/FORCED/20",
                modes(BreakMode::Forced),
                20,
                "aaa\n    bbb\n    ccc",
            ),
            (
                "modes/FORCED/8",
                modes(BreakMode::Forced),
                8,
                "aaa\n    bbb\n    ccc",
            ),
            (
                "previous-too-wide",
                group(
                    0,
                    vec![
                        text("a"),
                        brk(BreakMode::Fill, " ", 2),
                        text("bbbbbbbbbbbb"),
                        brk(BreakMode::Fill, " ", 2),
                        text("c"),
                    ],
                ),
                10,
                "a\n  bbbbbbbbbbbb\n  c",
            ),
            (
                "nested",
                group(
                    2,
                    vec![
                        text("return"),
                        brk(BreakMode::Unified, " ", 4),
                        Doc::Group(group(
                            0,
                            vec![text("f("), brk(BreakMode::Unified, "", 4), text("x)")],
                        )),
                        Doc::Space,
                        text("+ y;"),
                    ],
                ),
                12,
                "return\n      f(x) + y;",
            ),
            ("tagged/30", tagged(), 30, "first second third"),
            (
                "tagged/12",
                tagged(),
                12,
                "first\n    second\n        third",
            ),
            ("choice/40", hug(), 40, "call(x -> {\n  work();\n})"),
            ("choice/20", hug(), 20, "call(x -> {\n  work();\n})"),
            ("choice/12", hug(), 12, "call(x -> {\n  work();\n})"),
            ("choice-next-line/40", next_line(), 40, "f(x -> g(x))"),
            ("choice-next-line/16", next_line(), 16, "f(x -> g(x))"),
            (
                "choice-next-line-fallback",
                fallback_next_line,
                20,
                "callSomething(\n    x -> gg(xx))",
            ),
            (
                "nested-choice/24",
                nested_choice(),
                24,
                "f(x -> {\n  g(y -> {\n    b();\n  })\n})",
            ),
            (
                "nested-choice/14",
                nested_choice(),
                14,
                "f(x -> {\n  g(y -> {\n    b();\n  })\n})",
            ),
            (
                "header",
                header,
                30,
                "if (run(\n    () -> {\n  a();\n})) {}",
            ),
            (
                "lines",
                lines,
                20,
                "s =\n      \"\"\"\n        a\n\n      b\n      \"\"\";",
            ),
            (
                "multiline-text",
                group(
                    0,
                    vec![
                        text("x"),
                        Doc::Space,
                        text("/* a\n b */"),
                        Doc::Space,
                        text("y"),
                    ],
                ),
                40,
                "x /* a\n b */ y",
            ),
            (
                "hugged-arguments/40",
                hugged_arguments(),
                40,
                "call(x -> {\n    work();\n  } )",
            ),
            (
                "hugged-arguments/14",
                hugged_arguments(),
                14,
                "call(x -> {\n    work();\n  } )",
            ),
            (
                "hugged-arguments/10",
                hugged_arguments(),
                10,
                "call(\n        x -> {\n      work();\n    }\n    )",
            ),
            (
                "hugged-first-line",
                group(
                    0,
                    vec![Doc::Choice(Box::new(Choice {
                        hugged_plus_indent: Indent::Const(0),
                        prefix_width: 6,
                        fallback: group(
                            0,
                            vec![
                                text("f("),
                                brk(BreakMode::Unified, "", 4),
                                Doc::Group(group(
                                    0,
                                    vec![
                                        text("x ->"),
                                        Doc::Marker(HugPoint(1)),
                                        Doc::Space,
                                        Doc::Group(body()),
                                    ],
                                )),
                                text(","),
                                text("/* a\n b */"),
                                text(")"),
                            ],
                        ),
                        fallback_if_flat_on_next_line: false,
                    }))],
                ),
                12,
                "f(x -> {\n  work();\n},/* a\n b */)",
            ),
            (
                "multiline-text-column",
                group(
                    0,
                    vec![
                        text("/* a\n b */"),
                        Doc::Space,
                        Doc::Group(group(
                            0,
                            vec![text("c"), brk(BreakMode::Unified, " ", 4), text("d")],
                        )),
                    ],
                ),
                40,
                "/* a\n b */ c\n    d",
            ),
            ("flat", flat, 40, "a b, cd(-)"),
        ];
        for (name, doc, max_width, expected) in cases {
            let mut sink = JavaOutput::default();

            solve(&doc, max_width, &|t: &str, _, _, _| t.to_owned()).replay(&mut sink);

            assert_eq!(Lines::from(sink).lines.join("\n"), expected, "{name}");
        }
    }

    #[test]
    fn when_comment_with_each_kind_then_returns_the_flat_text_and_width_gjf_measures() {
        let cases = [
            ("//x", "// x", 4),
            ("// x", "// x", 4),
            ("/*foo=*/", "/* foo= */", 10),
            ("/* bar... = */", "/* bar...= */", 13),
            ("/* not a name */", "/* not a name */", 16),
            ("/*1=*/", "/*1=*/", 6),
            ("/*null=*/", "/* null= */", 11),
            ("/*_=*/", "/* _= */", 8),
            ("/*int=*/", "/* int= */", 10),
            ("/* a\n b */", "/* a\n b */", 5),
            ("/* a\r\n b */", "/* a\r\n b */", 6),
            ("/// a\n/// b", "// / a\n/// b", 6),
            ("\n", "\n", MAX_LINE_WIDTH),
            (" \u{c}", " \u{c}", 2),
        ];
        for (text, expected, width) in cases {
            let comment = Doc::comment(text, 0, None);
            let mut flat = String::new();

            append_flat(std::slice::from_ref(&comment), &mut flat);

            assert_eq!(
                (flat.as_str(), comment.width()),
                (expected, width),
                "{text:?}"
            );
        }
    }

    #[test]
    fn when_format_with_comments_then_returns_them_rewritten_at_their_column() {
        let doc = Group::new(
            Indent::Const(0),
            vec![
                Doc::Text("f(", None),
                Doc::comment("/*x*/", 0, None),
                Doc::Break(Break {
                    mode: BreakMode::Unified,
                    flat: " ",
                    plus_indent: Indent::Const(4),
                    tag: None,
                }),
                Doc::Text("a_long_argument)", None),
            ],
        );
        let mut sink = JavaOutput::default();

        solve(&doc, 10, &|t: &str, _, _, column: usize| {
            format!("{t}@{column}")
        })
        .replay(&mut sink);

        assert_eq!(
            Lines::from(sink).lines,
            ["f(/*x*/@2", "    a_long_argument)"]
        );
    }

    #[test]
    fn when_width_before_with_each_place_of_the_marker_then_returns_gjf_width_before() {
        let zero = || Indent::Const(0);
        let wide = "x".repeat(MAX_LINE_WIDTH);
        let cases = [
            (
                Doc::Group(Group::new(
                    zero(),
                    vec![Doc::Text("ab", None), Doc::Marker(HugPoint(1))],
                )),
                Some(2),
            ),
            (
                Doc::Group(Group::new(
                    zero(),
                    vec![Doc::Text(&wide, None), Doc::Marker(HugPoint(1))],
                )),
                None,
            ),
            (
                Doc::Choice(Box::new(Choice {
                    hugged_plus_indent: zero(),
                    prefix_width: 0,
                    fallback: Group::new(zero(), vec![Doc::Space, Doc::Marker(HugPoint(1))]),
                    fallback_if_flat_on_next_line: true,
                })),
                Some(1),
            ),
            (Doc::Marker(HugPoint(2)), None),
        ];
        for (doc, expected) in cases {
            let width = doc.width_before(HugPoint(1));

            assert_eq!(width, expected, "{doc:?}");
        }
    }

    #[test]
    fn when_hugged_width_before_with_each_shape_then_returns_the_prefix_gjf_hugs() {
        let text = |s: &'static str| Doc::Text(s, None);
        let brk = |mode: BreakMode, flat: &'static str| {
            Doc::Break(Break {
                mode,
                flat,
                plus_indent: Indent::Const(0),
                tag: None,
            })
        };
        let group = |docs: Vec<Doc<'static>>| Group::new(Indent::Const(0), docs);
        let marker = || Doc::Marker(HugPoint(1));
        let cases = [
            (
                "after-a-break",
                vec![text("ab"), brk(BreakMode::Unified, " "), marker()],
                Some(3),
            ),
            (
                "in-the-arguments",
                vec![
                    text("ab"),
                    Doc::Arguments(group(vec![
                        text("("),
                        brk(BreakMode::Fill, " "),
                        Doc::Group(group(vec![text("c"), marker()])),
                    ])),
                ],
                Some(5),
            ),
            (
                "forced-break",
                vec![text("ab"), marker(), brk(BreakMode::Forced, "")],
                None,
            ),
            (
                "forced-break-in-the-arguments",
                vec![
                    text("ab"),
                    marker(),
                    Doc::Arguments(group(vec![brk(BreakMode::Forced, "")])),
                ],
                None,
            ),
            (
                "break-with-a-line-break",
                vec![text("ab"), brk(BreakMode::Unified, "\n"), marker()],
                None,
            ),
            (
                "no-marker",
                vec![text("ab"), Doc::Marker(HugPoint(2))],
                None,
            ),
        ];
        for (name, docs, expected) in cases {
            let fallback = group(docs);

            let prefix = fallback.hugged_width_before(HugPoint(1));

            assert_eq!(prefix, expected, "{name}");
        }
    }
}
