use std::collections::BTreeMap;

use super::doc::{Break, BreakMode, BreakTag, Choice, Doc, Group, HeaderMark, HugPoint, Indent};
use super::input::{CommentKind, Input, Tok, TokKind, Token};
use super::output::BlankLine;
use crate::pipeline::Located;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reality {
    Real,
    Imaginary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op<'s> {
    Open(Indent),
    Close,
    Break {
        mode: BreakMode,
        flat: &'static str,
        plus_indent: Indent,
        tag: Option<BreakTag>,
    },
    Space,
    Token {
        text: &'s str,
        comments_indent: Indent,
        trailing: Option<Indent>,
    },
    Lines {
        text: &'s str,
        lines: Vec<String>,
    },
    Fence,
    BlankLine(BlankLine),
    Sync(usize),
    Header(HeaderMark),
    OpenHuggable {
        plus_indent: Indent,
        hugged_plus_indent: Indent,
        point: HugPoint,
    },
    OpenHuggedArguments,
    HugPoint(HugPoint),
    Mark,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Role {
    Plain,
    Huggable {
        hugged_plus_indent: Indent,
        point: HugPoint,
    },
    Arguments,
}

pub type Region = (usize, usize);

pub struct Document<'a> {
    pub doc: Group<'a>,
    pub blank_lines: BTreeMap<usize, BlankLine>,
    pub regions: Vec<Region>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Unformatted {
    Deferred,
    Rejected { offset: usize, message: String },
    Unsynced,
    RejectedAt(Located),
}

#[derive(Debug, Clone)]
enum Event<'a> {
    Open(Indent, Role),
    HugPoint(HugPoint),
    Close,
    Break(Break),
    Token {
        token: &'a Token<'a>,
        reality: Reality,
        comments_indent: Indent,
        trailing: Option<Indent>,
        lines: Option<Vec<String>>,
    },
    Tok(&'a Tok<'a>),
    Space,
    Fence,
    Header(HeaderMark),
}

pub(super) fn rejected(position: Option<usize>, message: String) -> Unformatted {
    match position {
        Some(offset) => Unformatted::Rejected { offset, message },
        None => Unformatted::Unsynced,
    }
}

enum Item<'a> {
    Doc(Doc<'a>),
    Level(usize),
}

struct Level<'a> {
    indent: Indent,
    role: Role,
    items: Vec<Item<'a>>,
}

pub struct Builder<'a> {
    pub(super) input: &'a Input<'a>,
    events: Vec<Event<'a>>,
    pub(super) next: usize,
    tags: usize,
    points: usize,
    blank_lines: BTreeMap<usize, BlankLine>,
    pub(super) input_position: Option<usize>,
    boundary: Option<usize>,
    regions: Vec<Region>,
}

impl<'a> From<&'a Input<'a>> for Builder<'a> {
    fn from(input: &'a Input<'a>) -> Self {
        Builder {
            input,
            events: Vec::new(),
            next: 0,
            tags: 0,
            points: 0,
            blank_lines: BTreeMap::new(),
            input_position: None,
            boundary: None,
            regions: Vec::new(),
        }
    }
}

impl<'a> Builder<'a> {
    pub fn hug_point(&mut self) -> HugPoint {
        self.points += 1;
        HugPoint(self.points)
    }

    pub fn tag(&mut self) -> BreakTag {
        let tag = BreakTag(self.tags);
        self.tags += 1;
        tag
    }

    pub fn add(&mut self, op: Op) -> Result<(), Unformatted> {
        match op {
            Op::Open(indent) => self.events.push(Event::Open(indent, Role::Plain)),
            Op::OpenHuggable {
                plus_indent,
                hugged_plus_indent,
                point,
            } => self.events.push(Event::Open(
                plus_indent,
                Role::Huggable {
                    hugged_plus_indent,
                    point,
                },
            )),
            Op::OpenHuggedArguments => self.events.push(Event::Open(ZERO_INDENT, Role::Arguments)),
            Op::HugPoint(point) => self.events.push(Event::HugPoint(point)),
            Op::Close => self.events.push(Event::Close),
            Op::Break {
                mode,
                flat,
                plus_indent,
                tag,
            } => self.events.push(Event::Break(Break {
                mode,
                flat,
                plus_indent,
                tag,
            })),
            Op::Space => self.events.push(Event::Space),
            Op::Sync(position) => {
                if Some(position) > self.input_position {
                    self.input_position = Some(position);
                    if let Some(token) = self.input.tokens.get(self.next)
                        && position > token.tok.position
                    {
                        return Err(Unformatted::Rejected {
                            offset: position,
                            message: format!("did not generate token \"{}\"", token.tok.text),
                        });
                    }
                }
            }
            Op::Fence => self.events.push(Event::Fence),
            Op::Header(mark) => self.events.push(Event::Header(mark)),
            Op::Token {
                text,
                comments_indent,
                trailing,
            } => self.real(text, comments_indent, trailing, None)?,
            Op::Lines { text, lines } => self.real(text, Indent::Const(0), None, Some(lines))?,
            Op::BlankLine(wanted) => {
                let token = self
                    .input
                    .tokens
                    .iter()
                    .chain([&self.input.eof])
                    .nth(self.next)
                    .ok_or_else(|| {
                        rejected(
                            self.input_position,
                            "blank line requested after the end of the input".to_owned(),
                        )
                    })?;
                let (k, _) = token.first();
                let merged = match self.blank_lines.remove(&k) {
                    Some(existing) => existing.merge(wanted),
                    None => wanted,
                };
                self.blank_lines.insert(k, merged);
            }
            Op::Mark => {
                let tokens = || self.input.tokens.iter().chain([&self.input.eof]);
                let region = self
                    .boundary
                    .filter(|&boundary| boundary < self.next)
                    .and_then(|boundary| {
                        let (first, _) = tokens().nth(boundary)?.first();
                        let (last, _) = tokens().nth(self.next - 1)?.last();
                        Some((first, last))
                    });
                self.regions.extend(region);
                self.boundary = Some(self.next);
            }
        }
        Ok(())
    }

    fn real(
        &mut self,
        text: &str,
        comments_indent: Indent,
        trailing: Option<Indent>,
        lines: Option<Vec<String>>,
    ) -> Result<(), Unformatted> {
        match self
            .input
            .tokens
            .iter()
            .chain([&self.input.eof])
            .nth(self.next)
        {
            Some(token) if token.tok.text == text => {
                self.next += 1;
                self.events.push(Event::Token {
                    token,
                    reality: Reality::Real,
                    comments_indent,
                    trailing,
                    lines,
                });
                Ok(())
            }
            Some(token) => Err(rejected(
                self.input_position,
                format!(
                    "expected token: '{}'; generated {text} instead",
                    token.tok.text
                ),
            )),
            None => Err(rejected(
                self.input_position,
                format!("expected token: 'null'; generated {text} instead"),
            )),
        }
    }

    pub fn build(mut self) -> Result<Document<'a>, Unformatted> {
        for token in self
            .input
            .tokens
            .iter()
            .chain([&self.input.eof])
            .skip(self.next)
        {
            self.events.push(Event::Token {
                token,
                reality: Reality::Imaginary,
                comments_indent: Indent::Const(0),
                trailing: None,
                lines: None,
            });
            self.next += 1;
        }
        self.add(Op::Mark)?;
        let events = self.events;
        let forced = |plus_indent: Indent| Break {
            mode: BreakMode::Forced,
            flat: "",
            plus_indent,
            tag: None,
        };
        let mut blank_lines = self.blank_lines;
        let n = events.len();
        let mut around: Vec<Vec<Event>> = vec![Vec::new(); n + 1];
        for (i, event) in events.iter().enumerate() {
            let Event::Token {
                token,
                reality,
                comments_indent,
                trailing,
                ..
            } = event
            else {
                continue;
            };
            let mut first = i;
            while first > 0 && matches!(events[first - 1], Event::Open(..)) {
                first -= 1;
            }
            let mut last = i;
            while last + 1 < n && matches!(events[last + 1], Event::Close) {
                last += 1;
            }
            let mut before = Vec::new();
            let mut after = Vec::new();
            match reality {
                Reality::Real => {
                    let mut newlines = 0;
                    let mut space = false;
                    let mut last_comment = None;
                    for tok in &token.before {
                        let comment = match tok.kind {
                            TokKind::Newline => {
                                newlines += 1;
                                continue;
                            }
                            TokKind::Token(..) | TokKind::Space => continue,
                            TokKind::Comment(kind, _) | TokKind::UnreadComment(kind) => kind,
                        };
                        let slash_slash = match comment {
                            CommentKind::Line | CommentKind::MarkdownDoc => true,
                            CommentKind::Block | CommentKind::Doc => false,
                        };
                        let mode = match slash_slash {
                            true => BreakMode::Forced,
                            false => BreakMode::Unified,
                        };
                        before.push(Event::Break(Break {
                            mode,
                            flat: "",
                            plus_indent: comments_indent.clone(),
                            tag: None,
                        }));
                        before.push(Event::Tok(tok));
                        if slash_slash {
                            before.push(Event::Break(forced(Indent::Const(0))));
                        }
                        if let CommentKind::Doc | CommentKind::MarkdownDoc = comment {
                            before.push(Event::Break(forced(Indent::Const(0))));
                        }
                        space = !slash_slash;
                        newlines = 0;
                        last_comment = Some(comment);
                    }
                    let allow_blank = match last_comment {
                        Some(CommentKind::Line | CommentKind::Block | CommentKind::MarkdownDoc) => {
                            true
                        }
                        Some(CommentKind::Doc) | None => false,
                    };
                    if allow_blank && newlines > 1 {
                        let index = token.index;
                        let merged = match blank_lines.remove(&index) {
                            Some(existing) => existing.merge(BlankLine::Yes),
                            None => BlankLine::Yes,
                        };
                        blank_lines.insert(index, merged);
                    }
                    match (last_comment.is_some() && newlines > 0, space) {
                        (true, _) => before.push(Event::Break(forced(Indent::Const(0)))),
                        (false, true) => before.push(Event::Space),
                        (false, false) => {}
                    }
                    for tok in &token.after {
                        let (TokKind::Comment(comment, _) | TokKind::UnreadComment(comment)) =
                            tok.kind
                        else {
                            continue;
                        };
                        let slash_slash = match comment {
                            CommentKind::Line | CommentKind::MarkdownDoc => true,
                            CommentKind::Block | CommentKind::Doc => false,
                        };
                        let break_after = match comment {
                            CommentKind::Doc | CommentKind::MarkdownDoc => true,
                            CommentKind::Block => trailing.is_some(),
                            CommentKind::Line => false,
                        };
                        match break_after {
                            true => after.push(Event::Break(forced(
                                trailing.clone().unwrap_or(Indent::Const(0)),
                            ))),
                            false => after.push(Event::Space),
                        }
                        after.push(Event::Tok(tok));
                        if break_after || slash_slash {
                            after.push(Event::Break(forced(Indent::Const(0))));
                        }
                    }
                }
                Reality::Imaginary => {
                    let mut newlines = 0;
                    let mut last_was_comment = false;
                    for tok in &token.before {
                        match tok.kind {
                            TokKind::Newline => newlines += 1,
                            TokKind::Comment(..) | TokKind::UnreadComment(_) => {
                                newlines = 0;
                                last_was_comment = true;
                            }
                            TokKind::Token(..) | TokKind::Space => {}
                        }
                        if last_was_comment && newlines > 0 {
                            before.push(Event::Break(forced(Indent::Const(0))));
                        }
                        before.push(Event::Tok(tok));
                    }
                    after.extend(token.after.iter().map(Event::Tok));
                }
            }
            around[first].extend(before);
            around[last + 1].extend(after);
        }

        let is_forced = |event: &Event| {
            matches!(
                event,
                Event::Break(Break {
                    mode: BreakMode::Forced,
                    ..
                })
            )
        };
        let mut spliced = Vec::with_capacity(n);
        let mut after_forced = false;
        for (extra, event) in around
            .into_iter()
            .zip(events.into_iter().map(Some).chain([None]))
        {
            for event in extra {
                if !(after_forced && matches!(event, Event::Space)) {
                    after_forced = is_forced(&event);
                    spliced.push(event);
                }
            }
            let Some(event) = event else {
                continue;
            };
            let space_like = match &event {
                Event::Space => true,
                Event::Break(separator) => {
                    separator.plus_indent.eval(&[]) == 0 && separator.flat == " "
                }
                Event::Open(..)
                | Event::HugPoint(_)
                | Event::Close
                | Event::Token { .. }
                | Event::Tok(_)
                | Event::Fence
                | Event::Header(_) => false,
            };
            if after_forced && space_like {
                continue;
            }
            match &event {
                Event::Open(..) | Event::HugPoint(_) | Event::Fence | Event::Header(_) => {}
                Event::Close
                | Event::Break(_)
                | Event::Token { .. }
                | Event::Tok(_)
                | Event::Space => after_forced = is_forced(&event),
            }
            spliced.push(event);
        }

        let unbalanced = || rejected(self.input_position, "unbalanced close".to_owned());
        let mut levels = vec![Level {
            indent: Indent::Const(0),
            role: Role::Plain,
            items: Vec::new(),
        }];
        levels.reserve_exact(
            spliced
                .iter()
                .filter(|event| matches!(event, Event::Open(..)))
                .count(),
        );
        let mut stack = vec![0];
        let mut append = 0;
        for event in spliced {
            match event {
                Event::Open(indent, role) => {
                    levels.push(Level {
                        indent,
                        role,
                        items: Vec::new(),
                    });
                    stack.push(levels.len() - 1);
                }
                Event::Close => {
                    let top = stack.pop().ok_or_else(unbalanced)?;
                    let parent = *stack.last().ok_or_else(unbalanced)?;
                    levels[parent].items.push(Item::Level(top));
                }
                Event::Break(separator) => {
                    append = *stack.last().ok_or_else(unbalanced)?;
                    levels[append].items.push(Item::Doc(Doc::Break(separator)));
                }
                Event::Token { token, lines, .. } => {
                    let range = Some((Some(token.index), token.index + 1));
                    let doc = match lines {
                        Some(lines) => Doc::Lines(lines, range),
                        None => Doc::Text(token.tok.text, range),
                    };
                    levels[append].items.push(Item::Doc(doc));
                }
                Event::Tok(tok) => {
                    let range = Some((tok.index(), tok.index().map_or(0, |index| index + 1)));
                    levels[append].items.push(Item::Doc(Doc::comment(
                        tok.text,
                        tok.position,
                        range,
                    )));
                }
                Event::Space => levels[append].items.push(Item::Doc(Doc::Space)),
                Event::HugPoint(point) => levels[append].items.push(Item::Doc(Doc::Marker(point))),
                Event::Fence => {}
                Event::Header(mark) => {
                    let innermost = *stack.last().ok_or_else(unbalanced)?;
                    levels[innermost].items.push(Item::Doc(Doc::Header(mark)));
                }
            }
        }
        if stack.len() != 1 {
            return Err(rejected(
                self.input_position,
                format!("saw {} unclosed ops", stack.len() - 1),
            ));
        }
        let mut built: Vec<Option<(Role, Group)>> = vec![None; levels.len()];
        for (index, level) in levels.into_iter().enumerate().rev() {
            let children = level.items.into_iter().map(|item| match item {
                Item::Doc(doc) => Ok(doc),
                Item::Level(child) => match built[child].take().ok_or_else(unbalanced)? {
                    (Role::Plain, group) => Ok(Doc::Group(group)),
                    (Role::Arguments, group) => Ok(Doc::Arguments(group)),
                    (
                        Role::Huggable {
                            hugged_plus_indent,
                            point,
                        },
                        fallback,
                    ) => match fallback.hugged_width_before(point) {
                        Some(prefix_width) => Ok(Doc::Choice(Box::new(Choice {
                            hugged_plus_indent,
                            prefix_width,
                            fallback,
                            fallback_if_flat_on_next_line: true,
                        }))),
                        None => Ok(Doc::Group(fallback)),
                    },
                },
            });
            let children = children.collect::<Result<Vec<Doc>, Unformatted>>()?;
            built[index] = Some((level.role, Group::new(level.indent, children)));
        }
        let (_, root) = built.into_iter().next().flatten().ok_or_else(unbalanced)?;
        Ok(Document {
            doc: root,
            blank_lines,
            regions: self.regions,
        })
    }
}

const ZERO_INDENT: Indent = Indent::Const(0);

#[cfg(test)]
mod tests {
    use super::super::comments;
    use super::super::doc;
    use super::super::input;
    use super::super::output::{JavaOutput, Lines, Pending};
    use super::*;
    use crate::lexer;

    #[test]
    fn when_build_with_ops_then_returns_the_layout_gjf_builds_for_them() {
        let token = |text: &'static str| Op::Token {
            text,
            comments_indent: Indent::Const(0),
            trailing: None,
        };
        let forced = Op::Break {
            mode: BreakMode::Forced,
            flat: "",
            plus_indent: Indent::Const(0),
            tag: None,
        };
        let hugged = |separator: BreakMode| {
            vec![
                token("f"),
                Op::OpenHuggable {
                    plus_indent: Indent::Const(4),
                    hugged_plus_indent: Indent::Const(0),
                    point: HugPoint(1),
                },
                token("("),
                Op::Break {
                    mode: BreakMode::Unified,
                    flat: "",
                    plus_indent: Indent::Const(4),
                    tag: None,
                },
                Op::OpenHuggedArguments,
                token("a"),
                token(","),
                Op::Break {
                    mode: separator,
                    flat: " ",
                    plus_indent: Indent::Const(0),
                    tag: None,
                },
                token("x"),
                Op::HugPoint(HugPoint(1)),
                Op::Space,
                Op::Open(Indent::Const(0)),
                token("{"),
                Op::Break {
                    mode: BreakMode::Forced,
                    flat: "",
                    plus_indent: Indent::Const(2),
                    tag: None,
                },
                token("g"),
                token(";"),
                forced.clone(),
                token("}"),
                Op::Close,
                Op::Close,
                token(")"),
                Op::Close,
            ]
        };
        let cases: [(&str, Vec<Op>, &str); 11] = [
            (
                "a b",
                vec![
                    Op::OpenHuggedArguments,
                    token("a"),
                    Op::Space,
                    token("b"),
                    Op::Close,
                ],
                "a b\n",
            ),
            (
                "a b",
                vec![token("a"), forced.clone(), Op::Space, token("b")],
                "a\nb\n",
            ),
            (
                "/* c */ a",
                vec![Op::Open(Indent::Const(0)), token("a"), Op::Close],
                "/* c */ a\n",
            ),
            ("// c\na", vec![token("a")], "// c\na\n"),
            (
                "a // c\nb",
                vec![token("a"), forced.clone(), token("b")],
                "a // c\nb\n",
            ),
            ("// c\n\na", vec![token("a")], "// c\n\na\n"),
            (
                "a\n// end\n",
                vec![token("a"), forced.clone()],
                "a\n// end\n",
            ),
            (
                "a\n\nb",
                vec![
                    token("a"),
                    forced.clone(),
                    Op::BlankLine(BlankLine::Preserve),
                    Op::BlankLine(BlankLine::Yes),
                    token("b"),
                ],
                "a\n\nb\n",
            ),
            (
                "a /* c */\nb",
                vec![
                    Op::Token {
                        text: "a",
                        comments_indent: Indent::Const(0),
                        trailing: Some(Indent::Const(2)),
                    },
                    forced.clone(),
                    token("b"),
                    Op::Fence,
                ],
                "a\n  /* c */\nb\n",
            ),
            (
                "f(a, x { g; })",
                hugged(BreakMode::Unified),
                "f(a, x {\n  g;\n})\n",
            ),
            (
                "f(a, x { g; })",
                hugged(BreakMode::Forced),
                "f(\n        a,\n    x {\n      g;\n    })\n",
            ),
        ];
        for (source, ops, expected) in cases {
            let tokens = lexer::scan(source)
                .map(|lexed| lexed.tokens)
                .unwrap_or_default();
            let input = input::build(source, &tokens);
            let mut builder = Builder::from(&input);

            let built = ops
                .into_iter()
                .try_for_each(|op| builder.add(op))
                .and_then(|()| builder.build());

            let rendered = built.map(
                |Document {
                     doc, blank_lines, ..
                 }| {
                    let rewrite = |text: &str, _: usize, max_width: usize, column: usize| {
                        comments::rewrite(text, max_width, column)
                    };
                    let layout = doc::solve(&doc, 100, &rewrite);
                    let mut output = JavaOutput {
                        input_lines: input.line_ranges.clone(),
                        blank_lines,
                        taken: layout.taken.clone(),
                        pending: Pending::default(),
                        eof: input.eof.index,
                    };
                    layout.replay(&mut output);
                    Lines::from(output).text
                },
            );
            assert_eq!(rendered, Ok(expected.to_owned()), "{source:?}");
        }
    }

    #[test]
    fn when_build_with_a_token_the_input_does_not_have_then_returns_gjf_rejection() {
        let token = |text| Op::Token {
            text,
            comments_indent: Indent::Const(0),
            trailing: None,
        };
        let cases = [
            (
                "a",
                vec![Op::Sync(0), token("b")],
                Unformatted::Rejected {
                    offset: 0,
                    message: "expected token: 'a'; generated b instead".to_owned(),
                },
            ),
            (
                "",
                vec![Op::Sync(0), token("b")],
                Unformatted::Rejected {
                    offset: 0,
                    message: "expected token: ''; generated b instead".to_owned(),
                },
            ),
            (
                "",
                vec![Op::Sync(0), token(""), token("b")],
                Unformatted::Rejected {
                    offset: 0,
                    message: "expected token: 'null'; generated b instead".to_owned(),
                },
            ),
            ("a", vec![token("b")], Unformatted::Unsynced),
            ("", vec![token(""), token("b")], Unformatted::Unsynced),
        ];
        for (source, ops, expected) in cases {
            let tokens = lexer::scan(source)
                .map(|lexed| lexed.tokens)
                .unwrap_or_default();
            let input = input::build(source, &tokens);
            let mut builder = Builder::from(&input);

            let added = ops.into_iter().try_for_each(|op| builder.add(op));

            assert_eq!(added, Err(expected), "{source:?}");
        }
    }

    #[test]
    fn when_build_with_levels_or_blank_lines_past_their_end_then_returns_the_rejection() {
        let rejected = |message: &str| Unformatted::Rejected {
            offset: 0,
            message: message.to_owned(),
        };
        let written = Op::Token {
            text: "",
            comments_indent: Indent::Const(0),
            trailing: None,
        };
        let cases = [
            (
                vec![Op::Sync(0), written, Op::BlankLine(BlankLine::Yes)],
                rejected("blank line requested after the end of the input"),
            ),
            (vec![Op::Sync(0), Op::Close], rejected("unbalanced close")),
            (
                vec![Op::Sync(0), Op::Open(Indent::Const(0))],
                rejected("saw 1 unclosed ops"),
            ),
            (vec![Op::Open(Indent::Const(0))], Unformatted::Unsynced),
        ];
        for (ops, expected) in cases {
            let input = input::build("", &[]);
            let mut builder = Builder::from(&input);

            let built = ops
                .into_iter()
                .try_for_each(|op| builder.add(op))
                .and_then(|()| builder.build());

            assert_eq!(built.err(), Some(expected));
        }
    }

    #[test]
    fn when_build_with_a_sync_then_returns_gjf_rejection_only_past_an_unwritten_token() {
        let cases: [(&str, &[Op], Result<(), Unformatted>); 3] = [
            (
                "a b",
                &[Op::Sync(2)],
                Err(Unformatted::Rejected {
                    offset: 2,
                    message: "did not generate token \"a\"".to_owned(),
                }),
            ),
            ("a b", &[Op::Sync(0)], Ok(())),
            (
                "a b",
                &[
                    Op::Token {
                        text: "a",
                        comments_indent: Indent::Const(0),
                        trailing: None,
                    },
                    Op::Sync(2),
                    Op::Sync(1),
                ],
                Ok(()),
            ),
        ];
        for (source, ops, expected) in cases {
            let tokens = lexer::scan(source)
                .map(|lexed| lexed.tokens)
                .unwrap_or_default();
            let input = input::build(source, &tokens);
            let mut builder = Builder::from(&input);

            let added = ops.iter().try_for_each(|op| builder.add(op.clone()));

            assert_eq!(added, expected, "{source:?}");
        }
    }

    #[test]
    fn when_build_with_marks_then_returns_the_regions_gjf_marks_for_partial_format() {
        let token = |text: &'static str| Op::Token {
            text,
            comments_indent: Indent::Const(0),
            trailing: None,
        };
        let cases: [(&str, Vec<Op>, Vec<Region>); 4] = [
            ("a b", vec![token("a"), token("b")], vec![]),
            (
                "a b",
                vec![Op::Mark, token("a"), Op::Mark, Op::Mark, token("b")],
                vec![(0, 0), (1, 2)],
            ),
            (
                "/* c */ a // d\nb",
                vec![Op::Mark, token("a"), Op::Mark],
                vec![(0, 2), (3, 4)],
            ),
            ("a b", vec![token("a"), Op::Mark, token("b")], vec![(1, 2)]),
        ];
        for (source, ops, expected) in cases {
            let tokens = lexer::scan(source)
                .map(|lexed| lexed.tokens)
                .unwrap_or_default();
            let input = input::build(source, &tokens);
            let mut builder = Builder::from(&input);

            let built = ops
                .into_iter()
                .try_for_each(|op| builder.add(op))
                .and_then(|()| builder.build());

            let regions = built.map(|document| document.regions);
            assert_eq!(regions, Ok(expected), "{source:?}");
        }
    }
}
