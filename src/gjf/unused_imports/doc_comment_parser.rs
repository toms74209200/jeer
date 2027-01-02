pub(super) mod traditional;

use super::reference_parser::{Invalid, Part, Typed, names, read};
use super::unicode_identifier_table::{JAVA_PART, JAVA_START, PART, START};
use std::num::NonZeroUsize;
use std::ops::{ControlFlow, Range};

const NEWLINE: u16 = b'\n' as u16;
const FORM_FEED: u16 = 0x0c;
const CARRIAGE_RETURN: u16 = b'\r' as u16;
const SPACE: u16 = b' ' as u16;
const TAB: u16 = b'\t' as u16;
const AT: u16 = b'@' as u16;
const STAR: u16 = b'*' as u16;
const OPEN_BRACE: u16 = b'{' as u16;
const CLOSE_BRACE: u16 = b'}' as u16;
const DOT: u16 = b'.' as u16;
const HYPHEN: u16 = b'-' as u16;
const COLON: u16 = b':' as u16;
const BACKSLASH: u16 = b'\\' as u16;
const BACKTICK: u16 = b'`' as u16;
const TILDE: u16 = b'~' as u16;
const EQUALS: u16 = b'=' as u16;
const QUOTE: u16 = b'"' as u16;
const APOSTROPHE: u16 = b'\'' as u16;
const LESS: u16 = b'<' as u16;
const GREATER: u16 = b'>' as u16;
const SLASH: u16 = b'/' as u16;
const HASH: u16 = b'#' as u16;
const PERCENT: u16 = b'%' as u16;
const OPEN_PAREN: u16 = b'(' as u16;
const CLOSE_PAREN: u16 = b')' as u16;

const END: u16 = 0x1a;

const PLACEHOLDER: &str = "\u{fffc}";

enum Reader {
    Content,
    Snippet,
    SystemProperty,
    Index,
    Link,
    InheritDoc,
    Value,
}

const READERS: [(&str, Reader); 9] = [
    ("summary", Reader::Content),
    ("return", Reader::Content),
    ("snippet", Reader::Snippet),
    ("systemProperty", Reader::SystemProperty),
    ("index", Reader::Index),
    ("link", Reader::Link),
    ("linkplain", Reader::Link),
    ("inheritDoc", Reader::InheritDoc),
    ("value", Reader::Value),
];

enum Value {
    Empty,
    Quoted(u16),
    Unquoted,
}

const UNQUOTED_ENDS: [u16; 10] = [
    FORM_FEED, NEWLINE, TAB, SPACE, QUOTE, APOSTROPHE, BACKTICK, EQUALS, LESS, GREATER,
];

enum Tail {
    Description(Option<Tree>),
    DescriptionBehind(Tree),
    Erroneous,
    Tags(Vec<Tree>),
}

enum Brace {
    Tag(Vec<Tree>),
    Escape,
    Unmatched,
}

enum Block {
    Reference,
    See,
    Spec,
    Param,
    SerialField,
    InlineOnly,
}

const BLOCKS: [(&str, Block); 19] = [
    ("exception", Block::Reference),
    ("throws", Block::Reference),
    ("uses", Block::Reference),
    ("provides", Block::Reference),
    ("see", Block::See),
    ("spec", Block::Spec),
    ("param", Block::Param),
    ("serialField", Block::SerialField),
    ("code", Block::InlineOnly),
    ("docRoot", Block::InlineOnly),
    ("index", Block::InlineOnly),
    ("inheritDoc", Block::InlineOnly),
    ("link", Block::InlineOnly),
    ("linkplain", Block::InlineOnly),
    ("literal", Block::InlineOnly),
    ("snippet", Block::InlineOnly),
    ("summary", Block::InlineOnly),
    ("systemProperty", Block::InlineOnly),
    ("value", Block::InlineOnly),
];

#[derive(Clone, Copy)]
pub(super) enum Members {
    Disallowed,
    Optional,
    Required,
}

pub(super) fn split(signature: &[u16], members: Members) -> Result<Signature, Invalid> {
    match signature.iter().position(|&c| c == SLASH) {
        Some(0) => Err(Invalid),
        Some(slash) => read(Part::Module, &signature[..slash])
            .and_then(|()| member(members, &signature[slash + 1..])),
        None if signature.is_empty() => Err(Invalid),
        None => member(members, signature),
    }
}

fn member(members: Members, signature: &[u16]) -> Result<Signature, Invalid> {
    let find = |c: u16, from: usize| {
        signature
            .iter()
            .skip(from)
            .position(|&at| at == c)
            .map(|at| from + at)
    };
    let hash = find(HASH, 0);
    let open = find(OPEN_PAREN, hash.map_or(0, |hash| hash + 1));
    let end = open.unwrap_or(signature.len());
    let qualifier = match (hash, open, members) {
        _ if signature.is_empty() => Ok(Vec::new()),
        (None, None, Members::Disallowed | Members::Optional) => names(Typed::Type, signature),
        (_, _, Members::Disallowed) => Err(Invalid),
        (None, _, Members::Optional | Members::Required) => {
            read(Part::Member, &signature[..end]).map(|()| Vec::new())
        }
        (Some(hash), _, Members::Optional | Members::Required) => match hash {
            0 => Ok(Vec::new()),
            _ => names(Typed::Type, &signature[..hash]),
        }
        .and_then(|qualifier| match (signature.get(hash + 1), members) {
            (Some(&HASH), Members::Optional) => Ok(qualifier),
            (Some(&HASH), _) => Err(Invalid),
            _ => read(Part::Member, &signature[hash + 1..end]).map(|()| qualifier),
        }),
    }?;
    match open {
        None => Ok(Signature(qualifier)),
        Some(open) => match find(CLOSE_PAREN, open) {
            Some(close) if close + 1 == signature.len() => {
                match line_kind(&signature[open + 1..close]) {
                    Line::Blank => Ok(Signature(qualifier)),
                    _ => names(Typed::Parameters, &signature[open + 1..close])
                        .map(|parameters| Signature([qualifier, parameters].concat())),
                }
            }
            _ => Err(Invalid),
        },
    }
}

enum Word {
    Read,
    Missing,
}

#[derive(Debug, Clone, Copy)]
enum Alphabet {
    Unicode,
    Java,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Identifier {
    Start,
    Part,
    Other,
}

fn identifier(alphabet: Alphabet, c: u16) -> Identifier {
    let within = |table: &[(u16, u16)]| {
        table
            .get(table.partition_point(|&(_, high)| high < c))
            .is_some_and(|&(low, _)| low <= c)
    };
    match alphabet {
        Alphabet::Unicode if within(START) => Identifier::Start,
        Alphabet::Unicode if within(PART) => Identifier::Part,
        Alphabet::Java if within(JAVA_START) => Identifier::Start,
        Alphabet::Java if within(JAVA_PART) => Identifier::Part,
        Alphabet::Unicode | Alphabet::Java => Identifier::Other,
    }
}

fn tag_name(text: &[u16]) -> Option<&[u16]> {
    let length = text
        .iter()
        .take_while(|&&c| {
            identifier(Alphabet::Unicode, c) != Identifier::Other
                || matches!(c, DOT | HYPHEN | COLON)
        })
        .count();
    match text.first().map(|&c| identifier(Alphabet::Unicode, c)) {
        Some(Identifier::Start) => Some(text.split_at(length).0),
        Some(Identifier::Part | Identifier::Other) | None => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Body,
    Inline(NonZeroUsize),
}

#[derive(Clone, Copy)]
enum Pre {
    Open,
    Closed,
}

#[derive(Clone, Copy)]
enum Run {
    Blank,
    Text { end: usize },
}

enum Tree {
    Text(Vec<Range<usize>>),
    Reference(Signature),
    UndescribedSerialField,
}

enum Parsed {
    Transformable(Vec<Tree>),
    Untransformable(Vec<Tree>),
}

enum Step {
    Text(Phase, Run),
    Tree(Phase, Range<usize>, Vec<Tree>),
    Element(Phase, Vec<Tree>, Pre),
    Closed(usize),
    Unterminated,
}

#[derive(Default)]
struct Read {
    trees: Vec<Tree>,
    texts: Vec<Range<usize>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Signature(Vec<String>);

impl IntoIterator for Signature {
    type Item = String;
    type IntoIter = std::vec::IntoIter<String>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Found {
    Reference(Signature),
    Markdown(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Thrown {
    OutOfBounds { begin: usize, length: usize },
    Endless,
    NullDescription,
    NullNode,
    NoSourceSpan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    Blank,
    Break,
    Fence,
    ListItem,
    Quote,
    Other,
}

const JAVA_WHITESPACE: fn(u16) -> bool = |c| {
    matches!(
        c,
        0x09..=0x0d
            | 0x1c..=0x20
            | 0x1680
            | 0x2000..=0x2006
            | 0x2008..=0x200a
            | 0x2028
            | 0x2029
            | 0x205f
            | 0x3000
    )
};

fn line_kind(line: &[u16]) -> Line {
    let dots = |text: &[u16]| {
        text.iter()
            .all(|c| !matches!(c, 0x0a | 0x0d | 0x85 | 0x2028 | 0x2029))
    };
    let run = |c: u8| line.iter().take_while(|&&at| at == u16::from(c)).count();
    let spaced =
        |text: &[u16]| matches!(text.split_first(), Some((&(SPACE | TAB), rest)) if dots(rest));
    let hashes = run(b'#');
    let atx = (1..=6).contains(&hashes) && (hashes == line.len() || spaced(&line[hashes..]));
    let setext = b"=-".iter().copied().any(|c| {
        let underline = run(c);
        underline > 0 && line[underline..].iter().all(|&at| at == SPACE || at == TAB)
    });
    let thematic = b"*-_".iter().copied().any(|c| {
        run(c) > 0
            && line
                .iter()
                .all(|&at| at == u16::from(c) || at == SPACE || at == TAB)
            && line.iter().filter(|&&at| at == u16::from(c)).count() >= 3
    });
    let ticks = run(b'`');
    let tildes = run(b'~');
    let fence =
        ticks >= 3 && !line[ticks..].contains(&BACKTICK) || tildes >= 3 && dots(&line[tildes..]);
    let bullet = matches!(line.split_first(), Some((&(0x2a | 0x2b | 0x2d), rest)) if spaced(rest));
    let digits = line
        .iter()
        .take_while(|&&at| (0x30..=0x39).contains(&at))
        .count();
    let ordered = (1..=9).contains(&digits)
        && matches!(line[digits..].split_first(), Some((&(0x29 | 0x2e), rest)) if spaced(rest));
    let quote = matches!(line.split_first(), Some((&0x3e, rest)) if dots(rest));
    match () {
        () if line.iter().copied().all(JAVA_WHITESPACE) => Line::Blank,
        () if atx || setext || thematic => Line::Break,
        () if fence => Line::Fence,
        () if bullet || ordered => Line::ListItem,
        () if quote => Line::Quote,
        () => Line::Other,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Leaf {
    Absent,
    Paragraph,
    FencedCode,
    IndentedCode,
}

#[derive(Clone, Copy)]
enum ContainerKind {
    ListItem,
    Quote,
}

#[derive(Clone, Copy)]
struct Container {
    kind: ContainerKind,
    indent: usize,
}

enum Code {
    Closed,
    Unclosed,
}

trait Markup: Sized {
    type Failure;

    fn line_start(parser: &mut Parser<Self>) -> Result<Run, Self::Failure>;

    fn character(parser: &mut Parser<Self>, c: u16, phase: Phase) -> Result<Step, Self::Failure>;
}

struct Markdown {
    containers: Vec<Container>,
    leaf: Leaf,
    block: usize,
}

struct Parser<'a, M> {
    buf: &'a [u16],
    bp: usize,
    newline: bool,
    markup: M,
}

impl<'a, M: Markup> Parser<'a, M> {
    fn parse(buf: &'a [u16], markup: M) -> Result<Parsed, M::Failure> {
        let mut parser = Parser {
            buf,
            bp: 0,
            newline: true,
            markup,
        };
        let body = parser.content(Phase::Body, None)?;
        let tags = std::iter::from_fn(|| parser.block_tag().transpose())
            .collect::<Result<Vec<Vec<Tree>>, M::Failure>>()?;
        let trees: Vec<Tree> = body.into_iter().chain(tags.into_iter().flatten()).collect();
        let holds = |held: fn(&Tree) -> bool| trees.iter().any(held);
        Ok(
            match holds(|tree| matches!(tree, Tree::Text(_)))
                && holds(|tree| matches!(tree, Tree::UndescribedSerialField))
            {
                true => Parsed::Untransformable(trees),
                false => Parsed::Transformable(trees),
            },
        )
    }

    fn advance(&mut self, by: usize) {
        let end = (self.bp + by).min(self.buf.len());
        let entered = self
            .buf
            .get(self.bp + 1..(end + 1).min(self.buf.len()))
            .unwrap_or_default();
        self.newline = self.newline || entered.contains(&NEWLINE);
        self.bp = end;
    }

    fn indent(&mut self, initial: usize) -> usize {
        let rest = self.buf.get(self.bp..).unwrap_or_default();
        let run = rest.iter().take_while(|&&c| c == SPACE || c == TAB).count();
        self.advance(run);
        rest.iter().take(run).fold(initial, |indent, &c| match c {
            TAB => indent + 4 - indent % 4,
            _ => indent + 1,
        })
    }
}

impl<'a> Parser<'a, Markdown> {
    fn run(&mut self, term: u16) -> usize {
        let count = self
            .buf
            .get(self.bp..)
            .unwrap_or_default()
            .iter()
            .take_while(|&&c| c == term)
            .count();
        self.advance(count);
        count
    }

    fn update(&mut self) -> Result<(), Thrown> {
        let previous = self.markup.leaf;
        let indent = self.indent(0);
        let buf = self.buf;
        let line = buf
            .get(self.bp..)
            .unwrap_or_default()
            .split(|&c| c == NEWLINE)
            .next()
            .unwrap_or_default();
        self.examine(previous, indent, line, 0, 0)
    }

    fn examine(
        &mut self,
        previous: Leaf,
        indent: usize,
        line: &'a [u16],
        peek: usize,
        index: usize,
    ) -> Result<(), Thrown> {
        let kind = |peek: usize| {
            line.get(peek..).map(line_kind).ok_or(Thrown::OutOfBounds {
                begin: peek,
                length: line.len(),
            })
        };
        let code_indent = self.markup.containers.last().map_or(0, |last| last.indent) + 4;
        match self.markup.containers.get(index).copied() {
            None if previous == Leaf::FencedCode => Ok(()),
            None if indent >= code_indent && previous != Leaf::Paragraph => {
                self.markup.block += usize::from(previous != Leaf::IndentedCode);
                self.markup.leaf = Leaf::IndentedCode;
                Ok(())
            }
            None => match kind(peek)? {
                Line::ListItem => {
                    let marker = self
                        .buf
                        .get(self.bp..)
                        .unwrap_or_default()
                        .iter()
                        .position(|&c| c == SPACE || c == TAB)
                        .ok_or(Thrown::Endless)?;
                    self.advance(marker);
                    let item = self.indent(indent + marker);
                    self.markup.containers.push(Container {
                        kind: ContainerKind::ListItem,
                        indent: item,
                    });
                    self.markup.block += 1;
                    self.examine(previous, indent, line, item - indent, index + 1)
                }
                Line::Quote => {
                    self.markup.containers.push(Container {
                        kind: ContainerKind::Quote,
                        indent: indent + 1,
                    });
                    self.markup.block += 1;
                    self.examine(previous, indent, line, peek + 1, index + 1)
                }
                Line::Other => {
                    self.markup.leaf = Leaf::Paragraph;
                    Ok(())
                }
                Line::Blank | Line::Break => {
                    self.markup.leaf = Leaf::Absent;
                    self.markup.block += 1;
                    Ok(())
                }
                Line::Fence => {
                    self.markup.leaf = Leaf::FencedCode;
                    self.markup.block += 1;
                    Ok(())
                }
            },
            Some(Container {
                kind: ContainerKind::ListItem,
                indent: item,
            }) if indent >= item => self.examine(previous, indent, line, peek, index + 1),
            Some(container) => match (container.kind, kind(peek)?) {
                (ContainerKind::ListItem, Line::Blank) => {
                    self.examine(previous, indent, line, peek, index + 1)
                }
                (ContainerKind::Quote, Line::Quote) => {
                    self.examine(previous, indent, line, peek + 1, index + 1)
                }
                (_, Line::Other) if previous == Leaf::Paragraph => Ok(()),
                _ => {
                    self.markup.containers.truncate(index);
                    self.markup.block += 1;
                    self.examine(previous, indent, line, peek, index)
                }
            },
        }
    }

    fn skip_code(&mut self, term: u16) -> Result<Code, Thrown> {
        let count = self.run(term);
        let fenced = self.markup.leaf == Leaf::FencedCode;
        let block = self.markup.block;
        while let Some(&c) = self.buf.get(self.bp) {
            match c {
                NEWLINE => {
                    self.advance(1);
                    self.update()?;
                    match fenced {
                        true if (self.markup.leaf == Leaf::FencedCode
                            && self.buf.get(self.bp) == Some(&term)
                            && self.run(term) >= count)
                            || self.markup.block != block =>
                        {
                            self.markup.leaf = Leaf::Absent;
                            return Ok(Code::Closed);
                        }
                        false if self.markup.block != block => return Ok(Code::Unclosed),
                        true | false => {}
                    }
                }
                c if c == term && !fenced => {
                    if self.run(term) == count {
                        return Ok(Code::Closed);
                    }
                    self.advance(1);
                }
                _ => self.advance(1),
            }
        }
        Ok(Code::Unclosed)
    }
}

impl Markup for Markdown {
    type Failure = Thrown;

    fn line_start(parser: &mut Parser<Self>) -> Result<Run, Thrown> {
        parser.update()?;
        if parser.markup.leaf == Leaf::IndentedCode {
            let rest = parser.buf.get(parser.bp..).unwrap_or_default();
            parser.advance(
                rest.iter()
                    .position(|&c| c == NEWLINE)
                    .unwrap_or(rest.len()),
            );
            return Ok(Run::Text { end: parser.bp });
        }
        Ok(Run::Blank)
    }

    fn character(parser: &mut Parser<Self>, c: u16, phase: Phase) -> Result<Step, Thrown> {
        let end = match c {
            BACKSLASH => {
                parser.advance(2);
                let end = parser.bp + 1;
                parser.newline = false;
                parser.advance(1);
                end
            }
            BACKTICK | TILDE if c == BACKTICK || parser.markup.leaf == Leaf::FencedCode => {
                parser.newline = false;
                let fenced = parser.markup.leaf == Leaf::FencedCode;
                let start = parser.bp;
                match (parser.skip_code(c)?, fenced) {
                    (Code::Unclosed, false) => {
                        parser.bp = start;
                        parser.newline = false;
                        parser.advance(1);
                    }
                    (Code::Closed, _) | (Code::Unclosed, true) => {}
                }
                parser.bp
            }
            _ => {
                parser.newline = false;
                parser.advance(1);
                parser.bp
            }
        };
        Ok(Step::Text(phase, Run::Text { end }))
    }
}

impl<M: Markup> Parser<'_, M> {
    fn inline_text(&mut self) {
        let rest = self.buf.get(self.bp..).unwrap_or_default();
        let close = rest
            .iter()
            .scan(1usize, |depth, &c| {
                *depth = match c {
                    OPEN_BRACE => *depth + 1,
                    CLOSE_BRACE => *depth - 1,
                    _ => *depth,
                };
                Some(*depth)
            })
            .position(|depth| depth == 0);
        match close {
            Some(close) => {
                self.newline = rest
                    .get(..close)
                    .unwrap_or_default()
                    .iter()
                    .rev()
                    .take_while(|&&c| {
                        matches!(c, NEWLINE | CARRIAGE_RETURN | FORM_FEED | SPACE | TAB)
                    })
                    .any(|&c| c == NEWLINE);
                self.bp += close;
                self.advance(1);
            }
            None => self.bp = self.buf.len(),
        }
    }

    fn skip_whitespace(&mut self) {
        let rest = self.buf.get(self.bp..).unwrap_or_default();
        self.advance(
            rest.iter()
                .take_while(|c| line_kind(std::slice::from_ref(c)) == Line::Blank)
                .count(),
        );
    }

    fn attribute(&mut self) -> Option<Value> {
        let (&first, name) = self.buf.get(self.bp..)?.split_first()?;
        if identifier(Alphabet::Unicode, first) != Identifier::Start {
            return None;
        }
        self.advance(
            1 + name
                .iter()
                .take_while(|&&c| {
                    identifier(Alphabet::Unicode, c) != Identifier::Other || c == HYPHEN
                })
                .count(),
        );
        self.skip_whitespace();
        if self.buf.get(self.bp) != Some(&EQUALS) {
            return Some(Value::Empty);
        }
        self.advance(1);
        self.skip_whitespace();
        match self.buf.get(self.bp) {
            Some(&quote @ (QUOTE | APOSTROPHE)) => {
                self.newline = false;
                self.advance(1);
                Some(Value::Quoted(quote))
            }
            _ => Some(Value::Unquoted),
        }
    }

    fn snippet(&mut self) {
        while let Some(value) = self.attribute() {
            let rest = self.buf.get(self.bp..).unwrap_or_default();
            match value {
                Value::Empty => {}
                Value::Quoted(quote) => {
                    self.advance(1 + rest.iter().take_while(|&&c| c != quote).count());
                }
                Value::Unquoted => self.advance(
                    rest.iter()
                        .take_while(|c| {
                            !UNQUOTED_ENDS.contains(c) && !matches!(**c, CLOSE_BRACE | COLON)
                        })
                        .count(),
                ),
            }
            self.skip_whitespace();
        }
        match self.buf.get(self.bp) {
            Some(&CLOSE_BRACE) => self.advance(1),
            Some(&COLON) => {
                self.newline = false;
                self.advance(1);
                let rest = self.buf.get(self.bp..).unwrap_or_default();
                self.advance(rest.iter().take_while(|&&c| c == SPACE || c == TAB).count());
                if self.newline {
                    self.inline_text();
                }
            }
            _ => {}
        }
    }

    fn system_property(&mut self) {
        match self.buf.get(self.bp) {
            Some(&CLOSE_BRACE) => {}
            _ => {
                let name = self.buf.get(self.bp + 1..).unwrap_or_default();
                self.advance(
                    1 + name
                        .iter()
                        .take_while(|&&c| {
                            identifier(Alphabet::Unicode, c) != Identifier::Other || c == DOT
                        })
                        .count(),
                );
                self.skip_whitespace();
                self.advance(1);
            }
        }
    }

    fn quoted_string(&mut self) -> Word {
        let string = self.buf.get(self.bp + 1..).unwrap_or_default();
        let stop = string
            .iter()
            .scan(false, |crossed, &c| {
                *crossed = *crossed || c == NEWLINE;
                Some((*crossed, c))
            })
            .enumerate()
            .find(|&(_, (crossed, c))| c == QUOTE || c == AT && crossed);
        match stop {
            Some((at, (_, QUOTE))) => {
                self.newline = false;
                self.advance(2 + at);
                Word::Read
            }
            Some((at, _)) => {
                self.advance(1 + at);
                Word::Missing
            }
            None => {
                self.bp = self.buf.len();
                Word::Missing
            }
        }
    }

    fn inline_word(&mut self) -> Word {
        let rest = self.buf.get(self.bp..).unwrap_or_default();
        let stop = rest
            .iter()
            .scan(0usize, |depth, &c| {
                let at = *depth;
                *depth = match c {
                    OPEN_BRACE => at + 1,
                    CLOSE_BRACE => at.saturating_sub(1),
                    _ => at,
                };
                Some((at, c))
            })
            .position(|(depth, c)| {
                matches!(c, NEWLINE | FORM_FEED | SPACE | TAB) || c == CLOSE_BRACE && depth == 0
            });
        match rest.first() {
            Some(&AT) if self.newline => Word::Missing,
            _ => {
                self.newline = false;
                self.advance(stop.unwrap_or(rest.len()));
                Word::Read
            }
        }
    }

    fn reference(&mut self, members: Members) -> Result<Option<Tree>, Invalid> {
        let buf = self.buf;
        let rest = buf.get(self.bp..).unwrap_or_default();
        if rest.first() == Some(&CLOSE_BRACE) {
            return Ok(None);
        }
        let read = rest.iter().enumerate().try_fold(
            (0isize, self.newline),
            |(depth, newline), (at, &c)| {
                let newline = newline || c == NEWLINE;
                match c {
                    NEWLINE | FORM_FEED | SPACE | TAB if depth == 0 => {
                        ControlFlow::Break((at, depth, newline))
                    }
                    NEWLINE | FORM_FEED | SPACE | TAB => ControlFlow::Continue((depth, newline)),
                    OPEN_PAREN | LESS => ControlFlow::Continue((depth + 1, false)),
                    CLOSE_PAREN | GREATER => ControlFlow::Continue((depth - 1, false)),
                    CLOSE_BRACE => ControlFlow::Break((at, depth, false)),
                    AT if newline => ControlFlow::Break((at, depth, newline)),
                    _ => ControlFlow::Continue((depth, false)),
                }
            },
        );
        let (stop, depth, newline) = match read {
            ControlFlow::Break(stopped) => stopped,
            ControlFlow::Continue((depth, newline)) => (rest.len(), depth, newline),
        };
        self.newline = newline;
        self.bp += stop;
        if depth > 0 {
            return Err(Invalid);
        }
        split(rest.split_at(stop).0, members).map(|signature| Some(Tree::Reference(signature)))
    }

    fn java_identifier(&mut self) -> Word {
        self.skip_whitespace();
        let rest = self.buf.get(self.bp..).unwrap_or_default();
        match rest.split_first() {
            Some((&c, part)) if identifier(Alphabet::Java, c) == Identifier::Start => {
                self.advance(
                    1 + part
                        .iter()
                        .take_while(|&&c| identifier(Alphabet::Java, c) != Identifier::Other)
                        .count(),
                );
                Word::Read
            }
            _ => Word::Missing,
        }
    }

    fn index(&mut self) -> Result<Vec<Tree>, M::Failure> {
        let term = match self.buf.get(self.bp) {
            None | Some(&CLOSE_BRACE) => Word::Missing,
            Some(&QUOTE) => self.quoted_string(),
            Some(_) => self.inline_word(),
        };
        match term {
            Word::Read => {
                self.skip_whitespace();
                match self.buf.get(self.bp) {
                    Some(&CLOSE_BRACE) => {
                        self.advance(1);
                        Ok(Vec::new())
                    }
                    _ => self.content(Phase::Inline(NonZeroUsize::MIN), None),
                }
            }
            Word::Missing => Ok(Vec::new()),
        }
    }

    fn block_tag(&mut self) -> Result<Option<Vec<Tree>>, M::Failure> {
        if self.buf.get(self.bp) != Some(&AT) {
            return Ok(None);
        }
        self.newline = false;
        self.advance(1);
        let buf = self.buf;
        let block = tag_name(buf.get(self.bp..).unwrap_or_default()).map(|name| {
            self.advance(name.len());
            BLOCKS
                .iter()
                .find(|(tag, _)| tag.encode_utf16().eq(name.iter().copied()))
        });
        let tail = match block {
            Some(Some((_, Block::Reference))) => {
                self.skip_whitespace();
                match self.reference(Members::Disallowed) {
                    Ok(reference) => Tail::Description(reference),
                    Err(Invalid) => Tail::Erroneous,
                }
            }
            Some(Some((_, Block::See))) => {
                self.skip_whitespace();
                match self.buf.get(self.bp) {
                    Some(&QUOTE) => match self.quoted_string() {
                        Word::Read => {
                            self.skip_whitespace();
                            match self.buf.get(self.bp) {
                                Some(&AT) | None => Tail::Tags(Vec::new()),
                                Some(_) => Tail::Erroneous,
                            }
                        }
                        Word::Missing => Tail::Erroneous,
                    },
                    Some(&LESS) => Tail::Description(None),
                    Some(&c) if identifier(Alphabet::Java, c) == Identifier::Start || c == HASH => {
                        match self.reference(Members::Optional) {
                            Ok(reference) => {
                                reference.map_or(Tail::Description(None), Tail::DescriptionBehind)
                            }
                            Err(Invalid) => Tail::Erroneous,
                        }
                    }
                    _ => Tail::Erroneous,
                }
            }
            Some(Some((_, Block::Spec))) => {
                self.skip_whitespace();
                match self.buf.get(self.bp) {
                    Some(&CLOSE_BRACE) => Tail::Erroneous,
                    _ => {
                        self.inline_word();
                        self.skip_whitespace();
                        Tail::Description(None)
                    }
                }
            }
            Some(Some((_, Block::Param))) => {
                self.skip_whitespace();
                match self.buf.get(self.bp) {
                    Some(&LESS) => {
                        self.advance(1);
                        match (self.java_identifier(), self.buf.get(self.bp)) {
                            (Word::Read, Some(&GREATER)) => {
                                self.advance(1);
                                self.skip_whitespace();
                                Tail::Description(None)
                            }
                            (Word::Read | Word::Missing, _) => Tail::Erroneous,
                        }
                    }
                    _ => match self.java_identifier() {
                        Word::Read => {
                            self.skip_whitespace();
                            Tail::Description(None)
                        }
                        Word::Missing => Tail::Erroneous,
                    },
                }
            }
            Some(Some((_, Block::SerialField))) => match self.java_identifier() {
                Word::Read => {
                    self.skip_whitespace();
                    match self.reference(Members::Disallowed) {
                        Ok(reference)
                            if self.buf.get(self.bp).is_some_and(|c| {
                                line_kind(std::slice::from_ref(c)) == Line::Blank
                            }) =>
                        {
                            self.skip_whitespace();
                            Tail::Description(reference)
                        }
                        Ok(reference) => Tail::Tags(
                            reference
                                .into_iter()
                                .chain([Tree::UndescribedSerialField])
                                .collect(),
                        ),
                        Err(Invalid) => Tail::Erroneous,
                    }
                }
                Word::Missing => Tail::Erroneous,
            },
            Some(Some((_, Block::InlineOnly))) => Tail::Tags(Vec::new()),
            Some(None) => Tail::Description(None),
            None => Tail::Erroneous,
        };
        match tail {
            Tail::Description(reference) => {
                self.indent(0);
                let description = self.content(Phase::Body, None)?;
                Ok(Some(reference.into_iter().chain(description).collect()))
            }
            Tail::DescriptionBehind(reference) => {
                self.indent(0);
                let description = self.content(Phase::Body, Some(self.bp..self.bp))?;
                Ok(Some([reference].into_iter().chain(description).collect()))
            }
            Tail::Erroneous => {
                self.indent(0);
                self.content(Phase::Body, None)?;
                Ok(Some(Vec::new()))
            }
            Tail::Tags(trees) => Ok(Some(trees)),
        }
    }

    fn content(
        &mut self,
        phase: Phase,
        before: Option<Range<usize>>,
    ) -> Result<Vec<Tree>, M::Failure> {
        let from = self.bp;
        let start = Step::Text(phase, M::line_start(self)?);
        let (outer, read, _) =
            std::iter::successors(Some(Ok((start, self.bp))), |read| match read {
                Ok((
                    Step::Text(phase, _) | Step::Tree(phase, _, _) | Step::Element(phase, _, _),
                    _,
                )) => {
                    let step = self.step(*phase);
                    Some(step.map(|step| (step, self.bp)))
                }
                Ok((Step::Closed(_) | Step::Unterminated, _)) | Err(_) => None,
            })
            .try_fold(
                (
                    None::<Vec<Tree>>,
                    Read {
                        trees: Vec::new(),
                        texts: before.into_iter().collect(),
                    },
                    from..from,
                ),
                |(outer, mut read, text), step| {
                    let (step, bp) = step?;
                    Ok(match step {
                        Step::Text(_, Run::Blank) => (outer, read, text),
                        Step::Text(_, Run::Text { end }) => (outer, read, text.start..end),
                        Step::Tree(_, tree, trees) => {
                            read.trees.extend(trees);
                            read.texts.push(text.start..tree.start);
                            (outer, read, tree.end..tree.end)
                        }
                        Step::Element(_, attributes, pre) => {
                            read.trees.extend(attributes);
                            match (pre, outer) {
                                (Pre::Open, None) => {
                                    let inner = Read {
                                        trees: Vec::new(),
                                        texts: read.texts,
                                    };
                                    (Some(read.trees), inner, text)
                                }
                                (Pre::Closed, Some(outer)) => {
                                    let trees = outer.into_iter().chain(read.trees).collect();
                                    let merged = Read {
                                        trees,
                                        texts: read.texts,
                                    };
                                    (None, merged, text)
                                }
                                (Pre::Open, outer @ Some(_)) | (Pre::Closed, outer @ None) => {
                                    (outer, read, text)
                                }
                            }
                        }
                        Step::Closed(end) => {
                            read.texts.push(match phase {
                                Phase::Body => text,
                                Phase::Inline(_) => text.start..end,
                            });
                            (outer, read, bp..bp)
                        }
                        Step::Unterminated => (None, Read::default(), bp..bp),
                    })
                },
            )?;
        let text = match read.texts.iter().all(Range::is_empty) {
            true => None,
            false => Some(Tree::Text(read.texts)),
        };
        let outer = match phase {
            Phase::Body => outer,
            Phase::Inline(_) => None,
        };
        Ok(outer
            .into_iter()
            .flatten()
            .chain(read.trees)
            .chain(text)
            .collect())
    }

    fn brace(&mut self) -> Result<Brace, M::Failure> {
        self.newline = false;
        let buf = self.buf;
        Ok(match buf.get(self.bp + 1..).unwrap_or_default() {
            [AT, AT, ..] => {
                self.advance(3);
                Brace::Escape
            }
            [AT, rest @ ..] => match tag_name(rest) {
                Some(name) => {
                    self.advance(2 + name.len());
                    let read = match READERS
                        .iter()
                        .find(|(tag, _)| tag.encode_utf16().eq(name.iter().copied()))
                    {
                        Some((_, reader)) => {
                            self.skip_whitespace();
                            match reader {
                                Reader::Content => {
                                    self.content(Phase::Inline(NonZeroUsize::MIN), None)?
                                }
                                Reader::Snippet => {
                                    self.snippet();
                                    Vec::new()
                                }
                                Reader::SystemProperty => {
                                    self.system_property();
                                    Vec::new()
                                }
                                Reader::Index => self.index()?,
                                Reader::Link => match self.reference(Members::Optional) {
                                    Ok(reference) => {
                                        self.skip_whitespace();
                                        let label =
                                            self.content(Phase::Inline(NonZeroUsize::MIN), None)?;
                                        reference.into_iter().chain(label).collect()
                                    }
                                    Err(Invalid) => Vec::new(),
                                },
                                Reader::InheritDoc => match self.reference(Members::Disallowed) {
                                    Ok(reference) => {
                                        self.skip_whitespace();
                                        match self.buf.get(self.bp) {
                                            Some(&CLOSE_BRACE) => {
                                                self.advance(1);
                                                reference.into_iter().collect()
                                            }
                                            _ => {
                                                self.inline_text();
                                                Vec::new()
                                            }
                                        }
                                    }
                                    Err(Invalid) => Vec::new(),
                                },
                                Reader::Value => {
                                    match self.buf.get(self.bp) {
                                        Some(&PERCENT) => {
                                            self.inline_word();
                                            self.skip_whitespace();
                                        }
                                        Some(&QUOTE) => {
                                            self.quoted_string();
                                            self.skip_whitespace();
                                        }
                                        _ => {}
                                    }
                                    match self.reference(Members::Required) {
                                        Ok(reference) => {
                                            self.skip_whitespace();
                                            let after = buf.get(self.bp);
                                            self.advance(1);
                                            match after {
                                                Some(&CLOSE_BRACE) => {
                                                    reference.into_iter().collect()
                                                }
                                                _ => Vec::new(),
                                            }
                                        }
                                        Err(Invalid) => Vec::new(),
                                    }
                                }
                            }
                        }
                        None => {
                            self.inline_text();
                            Vec::new()
                        }
                    };
                    Brace::Tag(read)
                }
                None => {
                    self.advance(2);
                    Brace::Tag(Vec::new())
                }
            },
            _ => {
                self.advance(1);
                Brace::Unmatched
            }
        })
    }

    fn step(&mut self, phase: Phase) -> Result<Step, M::Failure> {
        let Some(&c) = self.buf.get(self.bp) else {
            return Ok(match phase {
                Phase::Body => Step::Closed(self.bp),
                Phase::Inline(_) => Step::Unterminated,
            });
        };
        let at = self.bp;
        Ok(match c {
            NEWLINE => {
                self.advance(1);
                Step::Text(phase, M::line_start(self)?)
            }
            SPACE | TAB => {
                self.advance(1);
                Step::Text(phase, Run::Blank)
            }
            OPEN_BRACE => {
                let brace = self.brace()?;
                let deeper = match phase {
                    Phase::Inline(depth) => Phase::Inline(depth.saturating_add(1)),
                    Phase::Body => Phase::Body,
                };
                match brace {
                    Brace::Tag(read) => Step::Tree(phase, at..self.bp, read),
                    Brace::Escape => {
                        let rest = self.buf.get(self.bp..).unwrap_or_default();
                        let closes = match phase {
                            Phase::Inline(_) => {
                                rest.iter().take_while(|&&c| c == CLOSE_BRACE).count()
                            }
                            Phase::Body => 0,
                        };
                        let resumed = match rest.get(closes) {
                            Some(&NEWLINE) => self.bp + closes + 1,
                            Some(_) | None => self.bp + closes,
                        };
                        Step::Tree(deeper, at + 1..resumed, Vec::new())
                    }
                    Brace::Unmatched => Step::Text(deeper, Run::Text { end: self.bp + 1 }),
                }
            }
            CLOSE_BRACE => {
                self.newline = false;
                self.advance(1);
                match phase {
                    Phase::Inline(depth) => NonZeroUsize::new(depth.get() - 1)
                        .map_or(Step::Closed(at), |depth| {
                            Step::Text(Phase::Inline(depth), Run::Text { end: self.bp })
                        }),
                    Phase::Body => Step::Text(phase, Run::Text { end: self.bp }),
                }
            }
            AT => match (
                self.newline,
                self.buf.get(self.bp + 1),
                self.buf.get(..self.bp).and_then(<[u16]>::last),
                phase,
            ) {
                (true, Some(&(AT | STAR)), _, _) | (false, Some(&SLASH), Some(&STAR), _) => {
                    self.advance(1);
                    self.newline = false;
                    self.advance(1);
                    Step::Tree(phase, at..self.bp, Vec::new())
                }
                (true, _, _, Phase::Body) => Step::Closed(at),
                (false, _, _, _) | (true, _, _, Phase::Inline(_)) => {
                    self.newline = false;
                    self.advance(1);
                    Step::Text(phase, Run::Text { end: self.bp })
                }
            },
            c => M::character(self, c, phase)?,
        })
    }
}

pub fn parse(lines: &[&str]) -> Result<Vec<Result<Found, Thrown>>, Thrown> {
    let skipped = |line: &str| line.len() - line.trim_start_matches([' ', '\t', '\u{c}']).len();
    let indent = lines
        .iter()
        .filter(|line| skipped(line) < line.len())
        .map(|line| skipped(line))
        .min()
        .unwrap_or(0);
    let marked: Vec<u16> = lines
        .iter()
        .map(|line| line.get(indent..).unwrap_or_default())
        .collect::<Vec<&str>>()
        .join("\n")
        .encode_utf16()
        .chain([END])
        .collect();
    let parsed = Parser::parse(
        marked.split_at(marked.len() - 1).0,
        Markdown {
            containers: Vec::new(),
            leaf: Leaf::Absent,
            block: 0,
        },
    )?;
    let (trees, thrown) = match parsed {
        Parsed::Transformable(trees) => (trees, None),
        Parsed::Untransformable(trees) => (trees, Some(Thrown::NullDescription)),
    };
    Ok(trees
        .into_iter()
        .filter_map(|tree| match tree {
            Tree::Reference(signature) => Some(Ok(Found::Reference(signature))),
            Tree::Text(texts) => {
                let texts: Vec<String> = texts
                    .into_iter()
                    .map(|text| String::from_utf16_lossy(marked.get(text).unwrap_or_default()))
                    .collect();
                Some(Ok(Found::Markdown(texts.join(PLACEHOLDER))))
            }
            Tree::UndescribedSerialField => thrown.clone().map(Err),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::{
        Alphabet, Found, Identifier, Invalid, Line, Members, Signature, Thrown, identifier,
        line_kind, parse, split, tag_name,
    };

    #[test]
    fn when_identifier_with_each_class_boundary_then_returns_its_class() {
        let cases = [
            (Alphabet::Unicode, 'a', Identifier::Start),
            (Alphabet::Unicode, '\u{2118}', Identifier::Start),
            (Alphabet::Unicode, '\u{e9}', Identifier::Start),
            (Alphabet::Unicode, '_', Identifier::Part),
            (Alphabet::Unicode, '0', Identifier::Part),
            (Alphabet::Unicode, '\u{b7}', Identifier::Part),
            (Alphabet::Unicode, '$', Identifier::Other),
            (Alphabet::Unicode, '-', Identifier::Other),
            (Alphabet::Unicode, ' ', Identifier::Other),
            (Alphabet::Java, 'a', Identifier::Start),
            (Alphabet::Java, '$', Identifier::Start),
            (Alphabet::Java, '_', Identifier::Start),
            (Alphabet::Java, '\u{e9}', Identifier::Start),
            (Alphabet::Java, '0', Identifier::Part),
            (Alphabet::Java, '\u{0}', Identifier::Part),
            (Alphabet::Java, '\u{b7}', Identifier::Other),
            (Alphabet::Java, '\u{2118}', Identifier::Other),
            (Alphabet::Java, '-', Identifier::Other),
            (Alphabet::Java, '#', Identifier::Other),
        ];
        for (alphabet, c, expected) in cases {
            let class = identifier(alphabet, c as u16);

            assert_eq!(class, expected, "{alphabet:?} {c:?}");
        }
    }

    #[test]
    fn when_tag_name_with_each_start_or_stop_then_returns_the_name_read() {
        let cases = [
            ("link}", Some("link")),
            ("a.b-c:d e", Some("a.b-c:d")),
            ("a\u{b7}$", Some("a\u{b7}")),
            ("\u{2118}", Some("\u{2118}")),
            ("_a", None),
            ("1a", None),
            ("$a", None),
            (" a", None),
            ("", None),
        ];
        for (text, expected) in cases {
            let units: Vec<u16> = text.encode_utf16().collect();

            let name = tag_name(&units);

            assert_eq!(
                name.map(String::from_utf16_lossy),
                expected.map(String::from),
                "{text:?}"
            );
        }
    }

    #[test]
    fn when_line_kind_with_each_pattern_boundary_then_returns_its_kind() {
        let cases = [
            ("", Line::Blank),
            (" \t", Line::Blank),
            ("\u{2028}\u{3000}", Line::Blank),
            ("\u{a0}", Line::Other),
            ("#", Line::Break),
            ("###### a", Line::Break),
            ("####### a", Line::Other),
            ("#a", Line::Other),
            ("# a\u{85}", Line::Other),
            ("=", Line::Break),
            ("-- \t", Line::Break),
            ("== a", Line::Other),
            ("* * *", Line::Break),
            ("_\t_ _", Line::Break),
            ("**", Line::Other),
            ("- - -", Line::Break),
            ("```", Line::Fence),
            ("```a", Line::Fence),
            ("```a`", Line::Other),
            ("``", Line::Other),
            ("~~~`", Line::Fence),
            ("~~~a\u{2029}", Line::Other),
            ("- a", Line::ListItem),
            ("+\t", Line::ListItem),
            ("* a\u{2028}", Line::Other),
            ("-a", Line::Other),
            ("1. a", Line::ListItem),
            ("123456789) a", Line::ListItem),
            ("1234567890. a", Line::Other),
            ("1.a", Line::Other),
            ("1: a", Line::Other),
            ("> a", Line::Quote),
            (">", Line::Quote),
            (">\u{85}", Line::Other),
            ("a", Line::Other),
        ];
        for (line, expected) in cases {
            let units: Vec<u16> = line.encode_utf16().collect();

            let kind = line_kind(&units);

            assert_eq!(kind, expected, "{line:?}");
        }
    }

    #[test]
    fn when_parse_with_a_list_marker_past_its_line_then_returns_the_substring_out_of_bounds() {
        let cases: [(&[&str], Result<(), Thrown>); 8] = [
            (
                &["-\ta"],
                Err(Thrown::OutOfBounds {
                    begin: 4,
                    length: 3,
                }),
            ),
            (&["-\tab"], Ok(())),
            (
                &["1.\t\ta"],
                Err(Thrown::OutOfBounds {
                    begin: 8,
                    length: 5,
                }),
            ),
            (&["1.\ta"], Ok(())),
            (&["  -\ta", "", " b"], Ok(())),
            (
                &["   1.\t\ta", " ", "  b"],
                Err(Thrown::OutOfBounds {
                    begin: 7,
                    length: 5,
                }),
            ),
            (
                &["\u{c}-\ta"],
                Err(Thrown::OutOfBounds {
                    begin: 4,
                    length: 3,
                }),
            ),
            (&[], Ok(())),
        ];
        for (lines, expected) in cases {
            let parsed = parse(lines).map(drop);

            assert_eq!(parsed, expected, "{lines:?}");
        }
    }

    #[test]
    fn when_parse_with_a_nested_list_marker_read_twice_then_returns_its_reading_into_the_next_line()
    {
        let cases: [(&[&str], Result<(), Thrown>); 3] = [
            (
                &["- - a", "bb\t\tc"],
                Err(Thrown::OutOfBounds {
                    begin: 12,
                    length: 5,
                }),
            ),
            (&["- - a", "b\tc"], Ok(())),
            (&["- - a"], Err(Thrown::Endless)),
        ];
        for (lines, expected) in cases {
            let parsed = parse(lines).map(drop);

            assert_eq!(parsed, expected, "{lines:?}");
        }
    }

    #[test]
    fn when_parse_with_each_open_block_before_a_list_marker_then_returns_whether_it_is_examined() {
        let thrown = Err(Thrown::OutOfBounds {
            begin: 4,
            length: 3,
        });
        let cases: [(&[&str], Result<(), Thrown>); 14] = [
            (&["~~~", "-\ta"], Ok(())),
            (&["```", "-\ta"], Ok(())),
            (&["~~~", "x", "~~~", "-\ta"], thrown.clone()),
            (&["a", "", "    -\ta"], Ok(())),
            (&["# a", "    -\ta"], Ok(())),
            (&["a", "    -\ta"], thrown.clone()),
            (&["a", "", "    \\b", "-\ta"], thrown.clone()),
            (&["> -\ta"], Ok(())),
            (&[">-\ta"], Ok(())),
            (&["> a", "", "-\ta"], thrown.clone()),
            (&["- x", "  -\ta"], Ok(())),
            (&["- a", "-\ta"], thrown.clone()),
            (&["-   x", "", "    -\ta"], thrown.clone()),
            (
                &["- a", "      1.\t\ta"],
                Err(Thrown::OutOfBounds {
                    begin: 10,
                    length: 5,
                }),
            ),
        ];
        for (lines, expected) in cases {
            let parsed = parse(lines).map(drop);

            assert_eq!(parsed, expected, "{lines:?}");
        }
    }

    #[test]
    fn when_parse_with_each_code_span_or_fence_then_returns_whether_the_lines_after_it_are_examined()
     {
        let thrown = Err(Thrown::OutOfBounds {
            begin: 4,
            length: 3,
        });
        let cases: [(&[&str], Result<(), Thrown>); 10] = [
            (&["`a", "-\ta"], thrown.clone()),
            (&["``a` b`` \\c", "-\ta"], Ok(())),
            (&["`a` b", "-\ta"], thrown.clone()),
            (&["`a` \\b", "-\ta"], Ok(())),
            (&["` a\\", "", "-\ta"], Ok(())),
            (&["- ~~~", "-\ta"], Ok(())),
            (&["- ~~~", "-\ta", "-\ta"], thrown.clone()),
            (&["- `a", "b` \\c", "-\ta"], Ok(())),
            (&["> `a", "> b` \\c", "-\ta"], Ok(())),
            (&["~a", "-\ta"], thrown.clone()),
        ];
        for (lines, expected) in cases {
            let parsed = parse(lines).map(drop);

            assert_eq!(parsed, expected, "{lines:?}");
        }
    }

    #[test]
    fn when_parse_with_each_escape_brace_or_tag_then_returns_whether_the_scan_goes_on() {
        let thrown = Err(Thrown::OutOfBounds {
            begin: 4,
            length: 3,
        });
        let cases: [(&[&str], Result<(), Thrown>); 15] = [
            (&["a\\", "-\ta"], Ok(())),
            (&["a}", "-\ta"], thrown.clone()),
            (&["a\\b", "-\ta"], Ok(())),
            (&["a\\bc", "-\ta"], thrown.clone()),
            (&["@@", "-\ta"], thrown.clone()),
            (&["@*", "-\ta"], thrown.clone()),
            (&["@code", "-\ta"], Ok(())),
            (&["a", " @code", "-\ta"], Ok(())),
            (&["a@code", "-\ta"], thrown.clone()),
            (&["{ @x", "-\ta"], thrown.clone()),
            (&["{a", "-\ta"], thrown.clone()),
            (&["{@@", "-\ta"], thrown.clone()),
            (&["{@ x", "-\ta"], thrown.clone()),
            (&["{@x", "-\ta"], Ok(())),
            (&["{@\u{e9}", "-\ta"], Ok(())),
        ];
        for (lines, expected) in cases {
            let parsed = parse(lines).map(drop);

            assert_eq!(parsed, expected, "{lines:?}");
        }
    }

    #[test]
    fn when_parse_with_each_inline_tag_read_as_text_then_returns_whether_the_lines_after_it_are_examined()
     {
        let thrown = Err(Thrown::OutOfBounds {
            begin: 4,
            length: 3,
        });
        let cases: [(&[&str], Result<(), Thrown>); 16] = [
            (&["{@code", "-\ta}"], Ok(())),
            (&["{@code x}", "-\ta"], thrown.clone()),
            (&["{@code {a}", "-\ta}"], Ok(())),
            (&["{@code {a} }", "-\ta"], thrown.clone()),
            (&["{@literal", "-\ta"], Ok(())),
            (&["{@see x}", "-\ta"], thrown.clone()),
            (&["{@docRoot}", "-\ta"], thrown.clone()),
            (&["{@foo}", "-\ta"], thrown.clone()),
            (&["{@code", "}@code", "-\ta"], Ok(())),
            (&["{@code a", " \t}@code", "-\ta"], Ok(())),
            (&["{@code a}", "@code", "-\ta"], Ok(())),
            (&["{@code", "a}@code", "-\ta"], thrown.clone()),
            (&["{@code a}@code", "-\ta"], thrown.clone()),
            (&["{@code a}@@", "-\ta"], thrown.clone()),
            (&["{@code", "}@@", "-\ta"], thrown.clone()),
            (&["{@code a}\\", "-\ta"], Ok(())),
        ];
        for (lines, expected) in cases {
            let parsed = parse(lines).map(drop);

            assert_eq!(parsed, expected, "{lines:?}");
        }
    }

    #[test]
    fn when_parse_with_each_tag_name_boundary_then_returns_whether_it_is_read_as_text() {
        let thrown = Err(Thrown::OutOfBounds {
            begin: 4,
            length: 3,
        });
        let cases: [(&[&str], Result<(), Thrown>); 18] = [
            (&["{@summary}", "-\ta"], thrown.clone()),
            (&["{@return}", "-\ta"], thrown.clone()),
            (&["{@snippet}", "-\ta"], thrown.clone()),
            (&["{@systemProperty}", "-\ta"], thrown.clone()),
            (&["{@index}", "-\ta"], thrown.clone()),
            (&["{@link}", "-\ta"], thrown.clone()),
            (&["{@linkplain}", "-\ta"], thrown.clone()),
            (&["{@inheritDoc}", "-\ta"], thrown.clone()),
            (&["{@value}", "-\ta"], thrown.clone()),
            (&["{@Link}", "-\ta"], thrown.clone()),
            (&["{@link-}", "-\ta"], thrown.clone()),
            (&["{@link.}", "-\ta"], thrown.clone()),
            (&["{@link:}", "-\ta"], thrown.clone()),
            (&["{@link\u{b7}}", "-\ta"], thrown.clone()),
            (&["{@link$}", "-\ta"], thrown.clone()),
            (&["{@\u{2118}", "-\ta", "}"], Ok(())),
            (&["{@_", "-\ta", "}"], thrown.clone()),
            (&["{@$", "-\ta", "}"], thrown.clone()),
        ];
        for (lines, expected) in cases {
            let parsed = parse(lines).map(drop);

            assert_eq!(parsed, expected, "{lines:?}");
        }
    }

    #[test]
    fn when_parse_with_each_inline_content_start_then_returns_whether_its_list_marker_is_examined()
    {
        let thrown = Err(Thrown::OutOfBounds {
            begin: 4,
            length: 3,
        });
        let cases: [(&[&str], Result<(), Thrown>); 9] = [
            (&["{@summary -\t}"], thrown.clone()),
            (&["{@summary -\tab}"], Ok(())),
            (&["{@summary\u{3000}-\t}"], thrown.clone()),
            (&["{@summary     -\t}"], thrown.clone()),
            (&["{@summary", "-\t}"], thrown.clone()),
            (&["{@return -\t}"], thrown.clone()),
            (&["{@return", "-\ta}"], Ok(())),
            (&["{@summary a", "-\t}"], thrown.clone()),
            (&["{@summary a", "-\ta}"], Ok(())),
        ];
        for (lines, expected) in cases {
            let parsed = parse(lines).map(drop);

            assert_eq!(parsed, expected, "{lines:?}");
        }
    }

    #[test]
    fn when_parse_with_each_brace_tag_or_line_start_in_inline_content_then_returns_where_it_ends() {
        let thrown = Err(Thrown::OutOfBounds {
            begin: 4,
            length: 3,
        });
        let cases: [(&[&str], Result<(), Thrown>); 16] = [
            (&["{@summary {@ x}", "@summary}", "-\ta"], Ok(())),
            (&["{@summary {@@}", "@summary}", "-\ta"], thrown.clone()),
            (&["{@summary {a}", "@summary}", "-\ta"], thrown.clone()),
            (&["{@summary {a}}", "@summary}", "-\ta"], Ok(())),
            (&["{@summary `}`", "@summary}", "-\ta"], thrown.clone()),
            (&["{@summary", "@summary", "-\ta"], thrown.clone()),
            (&["{@summary", "@summary}", "-\ta"], thrown.clone()),
            (&["{@summary", "@@}", "-\ta"], thrown.clone()),
            (&["{@summary {@code }", "@summary}", "-\ta"], thrown.clone()),
            (&["{@summary {@code }}", "@summary}", "-\ta"], Ok(())),
            (
                &["{@summary {@return }", "@summary}", "-\ta"],
                thrown.clone(),
            ),
            (&["{@summary {@return }}", "@summary}", "-\ta"], Ok(())),
            (&["{@summary {@summary", "-\t}", "}"], thrown.clone()),
            (&["{@summary {@code", "-\t}", "}"], Ok(())),
            (&["a", "@summary}", "-\ta"], Ok(())),
            (&["{a", "@summary", "-\ta"], Ok(())),
        ];
        for (lines, expected) in cases {
            let parsed = parse(lines).map(drop);

            assert_eq!(parsed, expected, "{lines:?}");
        }
    }

    #[test]
    fn when_parse_with_each_snippet_attribute_or_body_then_returns_where_the_body_resumes() {
        let thrown = Err(Thrown::OutOfBounds {
            begin: 4,
            length: 3,
        });
        let cases: [(&[&str], Result<(), Thrown>); 20] = [
            (&["{@snippet :", "-\t}"], Ok(())),
            (&["{@snippet : \t", "-\t}"], Ok(())),
            (&["{@snippet :", "a}", "-\ta"], thrown.clone()),
            (&["{@snippet :", "-\ta"], Ok(())),
            (&["{@snippet :", "}@code", "-\ta"], Ok(())),
            (&["{@snippet : a", "-\t}"], thrown.clone()),
            (&["{@snippet : a}", "-\ta"], thrown.clone()),
            (&["{@snippet", "-\t}"], Ok(())),
            (&["{@summary {@snippet}", "@code", "-\ta"], thrown.clone()),
            (&["{@snippet a=\"", "-\t\"", "}"], Ok(())),
            (&["{@snippet a='", "-\t'", "}"], Ok(())),
            (&["{@snippet a = \"", "-\t\"", "}"], Ok(())),
            (&["{@snippet", "a=\"x\"}@code", "-\ta"], thrown.clone()),
            (&["{@snippet a-b=\"", "-\t\"", "}"], Ok(())),
            (&["{@snippet a b=\"", "-\t\"", "}"], Ok(())),
            (&["{@snippet a=-b c=\"", "-\t\"", "}"], Ok(())),
            (&["{@snippet a=b}", "-\ta"], thrown.clone()),
            (&["{@snippet a=b: x", "-\ta"], thrown.clone()),
            (&["{@snippet a=b:", "-\t}"], Ok(())),
            (&["{@snippet a=b", "-\t}"], Ok(())),
        ];
        for (lines, expected) in cases {
            let parsed = parse(lines).map(drop);

            assert_eq!(parsed, expected, "{lines:?}");
        }
    }

    #[test]
    fn when_parse_with_each_unquoted_snippet_value_stop_then_returns_the_body_resumed_at_it() {
        let stops = ['\u{c}', '\t', '"', '\'', '`', '=', '<', '>'];
        for stop in stops {
            let first = format!("{{@snippet a=b{stop}-");

            let parsed = parse(&[&first, "-\ta"]).map(drop);

            assert_eq!(
                parsed,
                Err(Thrown::OutOfBounds {
                    begin: 4,
                    length: 3
                }),
                "{stop:?}"
            );
        }
    }

    #[test]
    fn when_parse_with_an_unquoted_snippet_value_to_its_line_end_then_returns_the_next_line_unexamined()
     {
        let parsed = parse(&["{@snippet a=b-", "-\ta"]).map(drop);

        assert_eq!(parsed, Ok(()));
    }

    #[test]
    fn when_parse_with_each_index_term_or_description_then_returns_where_the_body_resumes() {
        let thrown = Err(Thrown::OutOfBounds {
            begin: 4,
            length: 3,
        });
        let cases: [(&[&str], Result<(), Thrown>); 17] = [
            (&["{@index", "-\t}"], Ok(())),
            (&["{@index a", "-\t}"], thrown.clone()),
            (&["{@index a -\t}"], thrown.clone()),
            (&["{@index a}", "-\ta"], thrown.clone()),
            (&["{@index a} -\t}"], Ok(())),
            (&["{@summary {@index a}", "@code", "-\ta"], thrown.clone()),
            (&["{@index", "}@code", "-\ta"], thrown.clone()),
            (&["{@summary {@index", "@a -\t}"], Ok(())),
            (&["{@index", "a}@code", "-\ta"], thrown.clone()),
            (&["{@index a{b}c -\t}"], thrown.clone()),
            (&["{@index a{b}} -\t}"], Ok(())),
            (&["{@index \"a", "-\t\"", "}"], Ok(())),
            (&["{@index \"a\"", "-\t}"], thrown.clone()),
            (&["{@index \"a@b\" -\t}"], thrown.clone()),
            (&["{@summary {@index \"a", "@b\" -\t}"], Ok(())),
            (&["{@summary {@index \"a", "-\t}", "@b\""], Ok(())),
            (&["{@index", "\"a\"}@code", "-\ta"], thrown.clone()),
        ];
        for (lines, expected) in cases {
            let parsed = parse(lines).map(drop);

            assert_eq!(parsed, expected, "{lines:?}");
        }
    }

    #[test]
    fn when_parse_with_a_quoted_index_term_to_the_end_then_returns_the_rest_unexamined() {
        let parsed = parse(&["{@summary {@index \"a", "-\ta"]).map(drop);

        assert_eq!(parsed, Ok(()));
    }

    #[test]
    fn when_parse_with_each_bare_index_term_stop_then_returns_the_description_examined_after_it() {
        let stops = ['\n', '\u{c}', '\t', ' '];
        for stop in stops {
            let line = format!("{{@index a{stop}-\t}}");

            let parsed = parse(&line.split('\n').collect::<Vec<&str>>()).map(drop);

            assert_eq!(
                parsed,
                Err(Thrown::OutOfBounds {
                    begin: 4,
                    length: 3
                }),
                "{stop:?}"
            );
        }
    }

    #[test]
    fn when_parse_with_each_system_property_name_then_returns_where_the_body_resumes() {
        let thrown = Err(Thrown::OutOfBounds {
            begin: 4,
            length: 3,
        });
        let cases: [(&[&str], Result<(), Thrown>); 9] = [
            (&["{@systemProperty a}", "-\ta"], thrown.clone()),
            (&["{@systemProperty", "-\t}"], Ok(())),
            (&["{@systemProperty a", "-\t}"], Ok(())),
            (&["{@systemProperty a b}", "-\ta"], thrown.clone()),
            (
                &["{@summary {@systemProperty a}", "@code", "-\ta"],
                thrown.clone(),
            ),
            (
                &["{@summary {@systemProperty a.b}", "@code", "-\ta"],
                thrown.clone(),
            ),
            (
                &["{@summary {@systemProperty -}", "@code", "-\ta"],
                thrown.clone(),
            ),
            (
                &["{@summary {@systemProperty a b}", "@code", "-\ta"],
                Ok(()),
            ),
            (&["{@summary {@systemProperty }", "@code", "-\ta"], Ok(())),
        ];
        for (lines, expected) in cases {
            let parsed = parse(lines).map(drop);

            assert_eq!(parsed, expected, "{lines:?}");
        }
    }

    #[test]
    fn when_parse_with_each_reference_then_returns_the_names_of_the_signatures_javac_accepts() {
        let cases: [(&[&str], &[&str]); 52] = [
            (&["{@link #a(@B int)}"], &[]),
            (&["{@link #a(A{}class/**/Y/**/extends/**/B) -\t}"], &[]),
            (&["{@link B}"], &["B"]),
            (&["{@link m/B}"], &["B"]),
            (&["{@link m/B()}"], &[]),
            (&["{@linkplain B x}"], &["B"]),
            (&["{@link B {@link C}}"], &["B", "C"]),
            (&["{@link C {@link B}"], &["C"]),
            (&["{@link C {@inheritDoc B x}}"], &["C"]),
            (&["{@link B"], &["B"]),
            (&["{@summary {@link B}}"], &["B"]),
            (&["{@summary {@link B}"], &[]),
            (&["{@link x {a {@link B} } }"], &["x", "B"]),
            (&["{@index x {@link B}}"], &["B"]),
            (&["{@index x {@link B}"], &[]),
            (&["{@index x} {@link B}"], &["B"]),
            (&["{@value \"%d\" C#X}"], &["C"]),
            (&["{@value %d B#x x}"], &[]),
            (&["{@value B}"], &[]),
            (&["{@value B x}"], &[]),
            (&["{@inheritDoc B}"], &["B"]),
            (&["{@inheritDoc B x}"], &[]),
            (&["{@inheritDoc} {@link B}"], &["B"]),
            (&["`{@link B}`"], &[]),
            (&["{@foo {@link B}}"], &[]),
            (&["@see B"], &["B"]),
            (&["@see B()"], &[]),
            (&["@see C {@link B}"], &["C", "B"]),
            (&["@see 1 {@link B}"], &[]),
            (&["@see <a>{@link B}</a>"], &["B"]),
            (&["@see \"x\" {@link B}"], &[]),
            (&["@see \"x {@link B}"], &[]),
            (&["@see #1 {@link B}"], &[]),
            (&["@exception C"], &["C"]),
            (&["@throws C {@link B}"], &["C", "B"]),
            (&["@throws C() {@link B}"], &[]),
            (&["@uses B"], &["B"]),
            (&["@provides B"], &["B"]),
            (&["@spec u {@link B}"], &["B"]),
            (&["@spec } {@link B}"], &[]),
            (&["@param x {@link B}"], &["B"]),
            (&["@param 1 {@link B}"], &[]),
            (&["@param <T> {@link B}"], &["B"]),
            (&["@param <T {@link B}"], &[]),
            (&["@serialField x B"], &["B"]),
            (&["@serialField x C {@link B}"], &["C", "B"]),
            (&["@serialField x C() {@link B}"], &[]),
            (&["@serialField 1 {@link B}"], &[]),
            (&["@foo {@link B}"], &["B"]),
            (&["@ {@link B}"], &[]),
            (&["@link {@link B}"], &[]),
            (&["x", "@throws B#a", "@throws C"], &["C"]),
        ];
        for (lines, expected) in cases {
            let names = parse(lines).map(|found| {
                found
                    .into_iter()
                    .filter_map(|found| match found {
                        Ok(Found::Reference(signature)) => Some(signature),
                        Ok(Found::Markdown(_)) | Err(_) => None,
                    })
                    .flatten()
                    .collect::<Vec<String>>()
            });

            assert_eq!(
                names,
                Ok(expected.iter().map(|name| name.to_string()).collect()),
                "{lines:?}"
            );
        }
    }

    #[test]
    fn when_parse_with_each_content_then_returns_the_markdown_text_of_its_list_with_its_trees_replaced()
     {
        let cases: [(&[&str], &[&str]); 70] = [
            (&["x\\)"], &["x\\)\u{1a}"]),
            (&["x\\"], &["x\\\u{1a}"]),
            (&["x\\)", ""], &["x\\)\n"]),
            (&["x\\)y"], &["x\\)y"]),
            (&["x\\)yz"], &["x\\)yz"]),
            (&["a{"], &["a{\u{1a}"]),
            (&["a{b"], &["a{b"]),
            (&["a{", "@since b"], &["a{\n", "b"]),
            (&["@since x\\)"], &["x\\)\u{1a}"]),
            (&["{@link C} x\\)"], &["\u{fffc} x\\)\u{1a}"]),
            (&["{@summary a\\}b} c"], &["a\\}b", "\u{fffc} c"]),
            (&["{@summary a\\)} c"], &[]),
            (&["a}"], &["a}"]),
            (&["{@summary a{b}} c"], &["a{b}", "\u{fffc} c"]),
            (&["a@"], &["a@"]),
            (&["a", "    b"], &["a\n    b"]),
            (&["a", "", "    b"], &["a\n\n    b"]),
            (&["`a`"], &["`a`"]),
            (&["a `b"], &["a `b"]),
            (&["```", "b"], &["```\nb"]),
            (&[" a [B]"], &["a [B]"]),
            (&["a ` ``", "", "@see ` C"], &["a ` ``\n\n@see ` C"]),
            (&["a ` ``", "- @see ` C"], &["a ` ``\n- @see ` C"]),
            (&["a ` ``x", "", "@see ` C"], &["a ` ``x"]),
            (&["a ` ``", "x", "", "@see ` C"], &["a ` ``\nx"]),
            (&["a \t", " "], &["a"]),
            (&["a", "", "    [B]", ""], &["a\n\n    [B]"]),
            (&["a {@code [B]} b"], &["a \u{fffc} b"]),
            (&["a{@code x}{@code y}"], &["a\u{fffc}\u{fffc}"]),
            (&["{@code [B]}{@literal [B]}"], &[]),
            (&["{@foo [B]}"], &[]),
            (&["{@link C [B]}"], &["[B]"]),
            (&["{@link C} [B]"], &["\u{fffc} [B]"]),
            (&["{@link C [B]} x"], &["[B]", "\u{fffc} x"]),
            (&["{@link 1 [B]}"], &["\u{fffc} [B]}"]),
            (&["{@index C [B]}"], &["[B]"]),
            (&["{@summary [B] }"], &["[B] "]),
            (&["{@summary {a} [B]}"], &["{a} [B]"]),
            (&["{@summary [B]"], &[]),
            (&["{@summary [B] {@code x}"], &[]),
            (&["a {@summary [B]"], &["a \u{fffc}"]),
            (&["{@inheritDoc C [B]}"], &[]),
            (&["{@value C x [B]}"], &["\u{fffc} [B]}"]),
            (&["a{@@b"], &["a{\u{fffc}b"]),
            (&["{@summary {@@} b}"], &["{\u{fffc} b"]),
            (&["{@summary {@@}", "b}"], &["{\u{fffc}b"]),
            (&["{@summary {@@a} b}"], &["{\u{fffc}a} b"]),
            (&["{@summary {@@}} b"], &["{\u{fffc}", "\u{fffc} b"]),
            (&["{@@} b"], &["{\u{fffc}} b"]),
            (&["{@@", "b"], &["{\u{fffc}b"]),
            (&["{@@b", "c"], &["{\u{fffc}b\nc"]),
            (&["a", "@@b"], &["a\n\u{fffc}b"]),
            (&["a", "@*b"], &["a\n\u{fffc}b"]),
            (&["a*@/b"], &["a*\u{fffc}b"]),
            (&["a", "@foo b", "@bar c"], &["a", "b", "c"]),
            (&["@throws C [B]"], &["[B]"]),
            (&["@throws 1 [B]"], &[]),
            (&["@see 1 [B]"], &[]),
            (&["@see [B]x"], &[]),
            (&["@see \"x\" [B]"], &[]),
            (&["@see C # [B]"], &["\u{fffc}# [B]"]),
            (&["@see #f", "    [B]"], &["\u{fffc}\n    [B]"]),
            (&["@see C"], &[]),
            (&["@see C {@code x}"], &[]),
            (&["@see C {@code x} a"], &["\u{fffc}\u{fffc} a"]),
            (&["@see C {@link D [B]}"], &["[B]"]),
            (&["@see <a> [B]"], &["<a> [B]"]),
            (&["@throws C # [B]"], &["# [B]"]),
            (&["@param x [B]"], &["[B]"]),
            (&["@code [B]"], &[]),
        ];
        for (lines, expected) in cases {
            let texts = parse(lines).map(|found| {
                found
                    .into_iter()
                    .filter_map(|found| match found {
                        Ok(Found::Markdown(text)) => Some(text),
                        Ok(Found::Reference(_)) | Err(_) => None,
                    })
                    .collect::<Vec<String>>()
            });

            assert_eq!(
                texts,
                Ok(expected.iter().map(|text| text.to_string()).collect()),
                "{lines:?}"
            );
        }
    }

    #[test]
    fn when_split_with_each_signature_disallowing_members_then_returns_its_verdict() {
        let cases: [(&str, Result<&[&str], Invalid>); 9] = [
            ("a()", Err(Invalid)),
            ("a", Ok(&["a"])),
            ("#a", Err(Invalid)),
            ("a#b", Err(Invalid)),
            ("a./b", Err(Invalid)),
            ("a/b", Ok(&["b"])),
            ("1", Err(Invalid)),
            ("m/", Ok(&[])),
            ("A<B>", Ok(&["A", "B"])),
        ];
        for (signature, expected) in cases {
            let units: Vec<u16> = signature.encode_utf16().collect();

            let verdict = split(&units, Members::Disallowed);

            assert_eq!(
                verdict,
                expected.map(|names| {
                    Signature(names.iter().map(|name| name.to_string()).collect())
                }),
                "{signature:?}"
            );
        }
    }

    #[test]
    fn when_split_with_each_signature_requiring_a_member_then_returns_its_verdict() {
        let cases: [(&str, Result<&[&str], Invalid>); 14] = [
            ("##a", Err(Invalid)),
            ("#a", Ok(&[])),
            ("a", Ok(&[])),
            ("", Err(Invalid)),
            ("1", Err(Invalid)),
            ("a()", Ok(&[])),
            ("A#a", Ok(&["A"])),
            ("1#a", Err(Invalid)),
            ("#1", Err(Invalid)),
            ("A##a", Err(Invalid)),
            ("m/", Ok(&[])),
            ("#a(int)", Ok(&[])),
            ("#a(1)", Err(Invalid)),
            ("A#a(B)", Ok(&["A", "B"])),
        ];
        for (signature, expected) in cases {
            let units: Vec<u16> = signature.encode_utf16().collect();

            let verdict = split(&units, Members::Required);

            assert_eq!(
                verdict,
                expected.map(|names| {
                    Signature(names.iter().map(|name| name.to_string()).collect())
                }),
                "{signature:?}"
            );
        }
    }

    #[test]
    fn when_split_with_each_signature_with_an_optional_member_then_returns_its_verdict() {
        let cases: [(&str, Result<&[&str], Invalid>); 31] = [
            ("", Err(Invalid)),
            ("/a", Err(Invalid)),
            ("m/", Ok(&[])),
            ("a.b/A", Ok(&["A"])),
            ("a./A", Err(Invalid)),
            ("a/1", Err(Invalid)),
            ("A", Ok(&["A"])),
            ("A<B>", Ok(&["A", "B"])),
            ("1", Err(Invalid)),
            ("a()", Ok(&[])),
            ("1()", Err(Invalid)),
            ("a(", Err(Invalid)),
            ("#a", Ok(&[])),
            ("#1", Err(Invalid)),
            ("A#a", Ok(&["A"])),
            ("1#a", Err(Invalid)),
            ("A#1", Err(Invalid)),
            ("A##1", Ok(&["A"])),
            ("a##", Ok(&["a"])),
            ("##a", Ok(&[])),
            ("##a()", Ok(&[])),
            ("##a( \t)", Ok(&[])),
            ("##a)", Ok(&[])),
            ("##a(b)", Ok(&["b"])),
            ("##a(1)", Err(Invalid)),
            ("##a()b", Err(Invalid)),
            ("##a)(", Err(Invalid)),
            ("#a(int)", Ok(&[])),
            ("#a(1)", Err(Invalid)),
            ("m/a()", Ok(&[])),
            ("A#a(B c)", Ok(&["A", "B"])),
        ];
        for (signature, expected) in cases {
            let units: Vec<u16> = signature.encode_utf16().collect();

            let verdict = split(&units, Members::Optional);

            assert_eq!(
                verdict,
                expected.map(|names| {
                    Signature(names.iter().map(|name| name.to_string()).collect())
                }),
                "{signature:?}"
            );
        }
    }

    #[test]
    fn when_parse_with_each_reference_tag_then_returns_whether_the_lines_after_it_are_examined() {
        let thrown = Err(Thrown::OutOfBounds {
            begin: 4,
            length: 3,
        });
        let cases: [(&[&str], Result<(), Thrown>); 31] = [
            (&["{@summary {@link}", "@code", "-\ta"], thrown.clone()),
            (
                &["{@summary {@inheritDoc}", "@code", "-\ta"],
                thrown.clone(),
            ),
            (&["{@summary {@value}", "@code", "-\ta"], thrown.clone()),
            (&["{@link ## -\t}"], thrown.clone()),
            (&["{@link ## -\tab}"], Ok(())),
            (&["{@linkplain ##a() -\t}"], thrown.clone()),
            (&["{@link /a}", "-\ta"], thrown.clone()),
            (&["{@link /a -\t}"], Ok(())),
            (&["{@link ##a)( -\t}"], Ok(())),
            (&["{@link ##a()b -\t}"], Ok(())),
            (&["{@inheritDoc #a}", "-\ta"], thrown.clone()),
            (&["{@inheritDoc a()}", "-\ta"], thrown.clone()),
            (&["{@value ##a}", "-\ta"], thrown.clone()),
            (&["{@link ##a()b}", "-\ta"], thrown.clone()),
            (&["{@value %d}", "-\ta"], thrown.clone()),
            (&["{@value \"%d\"}", "-\ta"], thrown.clone()),
            (&["{@value %d }", "-\ta"], thrown.clone()),
            (&["{@value \"d\" }", "-\ta"], thrown.clone()),
            (&["{@value \"a", "-\t\"", "}"], Ok(())),
            (&["{@summary {@link (a", "@code", "-\ta"], thrown.clone()),
            (&["{@link (a", "-\ta"], Ok(())),
            (&["{@inheritDoc a}", "-\ta"], thrown.clone()),
            (
                &["{@summary {@inheritDoc a}", "@code", "-\ta"],
                thrown.clone(),
            ),
            (
                &["{@summary {@inheritDoc a b}", "@code", "-\ta"],
                thrown.clone(),
            ),
            (&["{@inheritDoc a", "}@foo -\ta"], thrown.clone()),
            (&["{@inheritDoc a b", "-\t}"], Ok(())),
            (&["{@summary {@value #a }", "@code", "-\ta"], thrown.clone()),
            (&["{@summary {@value #a b}", "@code", "-\ta"], Ok(())),
            (&["{@value #a", "}@foo -\ta"], thrown.clone()),
            (&["{@value #a b", "-\ta"], thrown.clone()),
            (&["{@value #a", "-\t}"], Ok(())),
        ];
        for (lines, expected) in cases {
            let parsed = parse(lines).map(drop);

            assert_eq!(parsed, expected, "{lines:?}");
        }
    }

    #[test]
    fn when_parse_with_each_reference_bracket_brace_or_at_sign_then_returns_where_the_signature_ends()
     {
        let thrown = Err(Thrown::OutOfBounds {
            begin: 4,
            length: 3,
        });
        let cases: [(&[&str], Result<(), Thrown>); 10] = [
            (&["{@link ##a<", "> -\t}"], thrown.clone()),
            (&["{@link ##a(", ") -\t}"], thrown.clone()),
            (&["{@link ##<", "-\t>}"], Ok(())),
            (&["{@summary {@link ##} -\t}", "}"], Ok(())),
            (&["{@summary {@link ##a@b -\t}", "}"], thrown.clone()),
            (&["{@summary {@link ##<", "@b> -\t}", "}"], Ok(())),
            (&["{@summary {@link ##<", "a@b> -\t}", "}"], thrown.clone()),
            (&["{@summary {@link ##<", "<@b>> -\t}", "}"], thrown.clone()),
            (&["{@summary {@link ##<<", ">@b> -\t}", "}"], thrown.clone()),
            (&["{@link ##a", "-\t}"], thrown.clone()),
        ];
        for (lines, expected) in cases {
            let parsed = parse(lines).map(drop);

            assert_eq!(parsed, expected, "{lines:?}");
        }
    }

    #[test]
    fn when_parse_with_each_reference_whitespace_stop_then_returns_the_label_examined_after_it() {
        let stops = ['\u{c}', '\t', ' '];
        for stop in stops {
            let line = format!("{{@link ##a{stop}-\t}}");

            let parsed = parse(&[&line]).map(drop);

            assert_eq!(
                parsed,
                Err(Thrown::OutOfBounds {
                    begin: 4,
                    length: 3
                }),
                "{stop:?}"
            );
        }
    }

    #[test]
    fn when_parse_with_each_block_tag_then_returns_whether_its_content_is_examined() {
        let thrown = Err(Thrown::OutOfBounds {
            begin: 4,
            length: 3,
        });
        let cases: [(&[&str], Result<(), Thrown>); 19] = [
            (&["@foo -\ta"], thrown.clone()),
            (&["@foo -\tab"], Ok(())),
            (&["a", "@foo -\ta"], thrown.clone()),
            (&["@since x", "-\ta"], thrown.clone()),
            (&["@foo x", "@bar -\ta"], thrown.clone()),
            (&["@foo x", "@code", "-\ta"], Ok(())),
            (&["@foo    -\ta"], thrown.clone()),
            (&["@foo\t-\ta"], thrown.clone()),
            (&["@foo @bar -\ta"], Ok(())),
            (&["@foo.a-b:c -\ta"], thrown.clone()),
            (&["@ -\ta"], thrown.clone()),
            (&["@", "-\ta"], thrown.clone()),
            (&["@1 -\ta"], Ok(())),
            (&["@code -\ta"], Ok(())),
            (&["@code", "@bar -\ta"], Ok(())),
            (&["@throws@a<", "-\ta"], Ok(())),
            (&["@foo a<", "-\ta"], thrown.clone()),
            (&["@spec", "-\ta"], Ok(())),
            (&["@param a", "-\ta"], thrown.clone()),
        ];
        for (lines, expected) in cases {
            let parsed = parse(lines).map(drop);

            assert_eq!(parsed, expected, "{lines:?}");
        }
    }

    #[test]
    fn when_parse_with_each_block_content_tag_then_returns_its_content_examined() {
        let tags = [
            "author",
            "deprecated",
            "hidden",
            "return",
            "serial",
            "serialData",
            "since",
            "version",
        ];
        for tag in tags {
            let line = format!("@{tag} -\ta");

            let parsed = parse(&[&line]).map(drop);

            assert_eq!(
                parsed,
                Err(Thrown::OutOfBounds {
                    begin: 4,
                    length: 3
                }),
                "{tag:?}"
            );
        }
    }

    #[test]
    fn when_parse_with_each_tag_reading_a_reference_first_then_returns_the_scan_stopped_at_it() {
        let tags = [
            "exception",
            "throws",
            "uses",
            "provides",
            "see",
            "serialField a",
        ];
        for tag in tags {
            let line = format!("@{tag} b<");

            let parsed = parse(&[&line, "-\ta"]).map(drop);

            assert_eq!(parsed, Ok(()), "{tag:?}");
        }
    }

    #[test]
    fn when_parse_with_each_tag_reading_a_reference_without_members_then_returns_its_content_examined_after_it()
     {
        let tags = ["exception", "throws", "uses", "provides"];
        let signatures = ["#a", "a"];
        for tag in tags {
            for signature in signatures {
                let line = format!("@{tag} {signature} -\ta");

                let parsed = parse(&[&line]).map(drop);

                assert_eq!(
                    parsed,
                    Err(Thrown::OutOfBounds {
                        begin: 4,
                        length: 3
                    }),
                    "{line:?}"
                );
            }
        }
    }

    #[test]
    fn when_parse_with_each_block_tag_argument_then_returns_whether_the_content_after_it_is_examined()
     {
        let thrown = Err(Thrown::OutOfBounds {
            begin: 4,
            length: 3,
        });
        let cases: [(&[&str], Result<(), Thrown>); 28] = [
            (&["@throws #a -\tab"], Ok(())),
            (&["@throws", "#a -\ta"], thrown.clone()),
            (&["@throws } -\ta"], Ok(())),
            (&["@see \"a\" -\ta"], thrown.clone()),
            (&["@see \"a\" @foo -\ta"], thrown.clone()),
            (&["@see \"a\" @foo -\tab"], Ok(())),
            (&["@see \"a", "-\ta"], Ok(())),
            (&["@see \"a", "@foo -\ta"], thrown.clone()),
            (&["@see \"a\"", "@foo -\ta"], thrown.clone()),
            (&["@see \"a\""], Ok(())),
            (&["@see", "\"a\" -\ta"], thrown.clone()),
            (&["@see \"a\"\u{3000}-\ta"], thrown.clone()),
            (&["@see <a>", "-\ta"], thrown.clone()),
            (&["@see <a> -\ta"], Ok(())),
            (&["@see ##a -\ta"], thrown.clone()),
            (&["@see ##a -\tab"], Ok(())),
            (&["@see $(a", "-\ta"], Ok(())),
            (&["@see _(a", "-\ta"], Ok(())),
            (&["@see -(a", "-\ta"], thrown.clone()),
            (&["@see \u{2118}(a", "-\ta"], thrown.clone()),
            (&["@see } -\ta"], Ok(())),
            (&["@spec u -\ta"], thrown.clone()),
            (&["@spec u -\tab"], Ok(())),
            (&["@spec", "@foo -\ta"], thrown.clone()),
            (&["@spec u", "@foo -\ta"], thrown.clone()),
            (&["@spec u \u{3000}-\ta"], thrown.clone()),
            (&["@spec\u{3000} -\ta"], Ok(())),
            (&["@spec } -\ta"], Ok(())),
        ];
        for (lines, expected) in cases {
            let parsed = parse(lines).map(drop);

            assert_eq!(parsed, expected, "{lines:?}");
        }
    }

    #[test]
    fn when_parse_with_each_block_tag_identifier_then_returns_whether_the_content_after_it_is_examined()
     {
        let thrown = Err(Thrown::OutOfBounds {
            begin: 4,
            length: 3,
        });
        let cases: [(&[&str], Result<(), Thrown>); 28] = [
            (&["@param a -\ta"], thrown.clone()),
            (&["@param a\u{3000}-\ta"], thrown.clone()),
            (&["@param <a>\u{3000}-\ta"], thrown.clone()),
            (&["@param a -\tab"], Ok(())),
            (&["@param a$-\ta"], thrown.clone()),
            (&["@param a0-\ta"], thrown.clone()),
            (&["@param a\u{b7}-\ta"], Ok(())),
            (&["@param $-\ta"], thrown.clone()),
            (&["@param \u{2118}-\ta"], Ok(())),
            (&["@param a b -\ta"], Ok(())),
            (&["@param", "a -\ta"], thrown.clone()),
            (&["@param <a> -\ta"], thrown.clone()),
            (&["@param < a> -\ta"], thrown.clone()),
            (&["@param <a-\ta"], thrown.clone()),
            (&["@param <-\ta"], thrown.clone()),
            (&["@serialField -\ta"], thrown.clone()),
            (&["@serialField \u{2118} #b -\ta"], Ok(())),
            (&["@serialField a #b -\ta"], thrown.clone()),
            (&["@serialField a #b -\tab"], Ok(())),
            (&["@serialField a$ #b -\ta"], thrown.clone()),
            (&["@serialField a", "#b -\ta"], thrown.clone()),
            (&["@serialField a #b}", "-\ta"], thrown.clone()),
            (&["@serialField a }", "-\ta"], Ok(())),
            (&["@serialField a }@foo -\ta"], Ok(())),
            (&["@serialField a b -\ta"], thrown.clone()),
            (&["@serialField a b -\tab"], Ok(())),
            (&["@serialField a b}", "-\ta"], Ok(())),
            (&["@serialField a b \u{3000}-\ta"], thrown.clone()),
        ];
        for (lines, expected) in cases {
            let parsed = parse(lines).map(drop);

            assert_eq!(parsed, expected, "{lines:?}");
        }
    }

    #[test]
    fn when_parse_with_each_text_before_an_undescribed_serial_field_then_returns_whether_a_text_node_is_read()
     {
        let thrown = Err(Thrown::NullDescription);
        let cases: [(&[&str], Result<(), Thrown>); 41] = [
            (&[], Ok(())),
            (&["a"], thrown.clone()),
            (&["\\ab"], thrown.clone()),
            (&["`"], thrown.clone()),
            (&["{"], thrown.clone()),
            (&["}"], thrown.clone()),
            (&["> "], thrown.clone()),
            (&["+ "], Ok(())),
            (&["- {@link B}"], thrown.clone()),
            (&["- @*"], thrown.clone()),
            (&["    a"], thrown.clone()),
            (&["{@link B}"], Ok(())),
            (&["{@link B} "], Ok(())),
            (&["{@link B}a"], thrown.clone()),
            (&["{@link B}@"], thrown.clone()),
            (&["{@link B}{@link C}"], Ok(())),
            (&["{@link B} {@link C}"], thrown.clone()),
            (&["{@link B}\t{@link C}"], thrown.clone()),
            (&["{@link B}", "{@link C}"], thrown.clone()),
            (&["{@link B}", "", "    a"], thrown.clone()),
            (&["{@link B c}"], thrown.clone()),
            (&["{@link B - }"], thrown.clone()),
            (&["{@link B#1}"], thrown.clone()),
            (&["{@summary }"], Ok(())),
            (&["{@summary {@link B}}"], Ok(())),
            (&["{@summary {@link B} }"], thrown.clone()),
            (&["{@summary {}}"], thrown.clone()),
            (&["{@summary", "@}"], thrown.clone()),
            (&["{@index a}"], Ok(())),
            (&["{@index a b}"], thrown.clone()),
            (&["{@code a}"], Ok(())),
            (&["@@"], Ok(())),
            (&["@*"], Ok(())),
            (&["@*@/"], Ok(())),
            (&["@*@a"], thrown.clone()),
            (&["@@@/"], thrown.clone()),
            (&["@param a"], Ok(())),
            (&["@param a b"], thrown.clone()),
            (&["@param 1 b"], Ok(())),
            (&["@see \"a\""], Ok(())),
            (&["@see <a>"], thrown.clone()),
        ];
        for (lines, expected) in cases {
            let lines = [lines, &["@serialField x B"]].concat();

            let parsed = parse(&lines)
                .and_then(|found| found.into_iter().collect::<Result<Vec<Found>, Thrown>>())
                .map(drop);

            assert_eq!(parsed, expected, "{lines:?}");
        }
    }

    #[test]
    fn when_parse_with_each_serial_field_after_text_then_returns_whether_its_description_is_read() {
        let thrown = Err(Thrown::NullDescription);
        let cases: [(&[&str], Result<(), Thrown>); 9] = [
            (&["@serialField x B"], thrown.clone()),
            (&["@serialField x }"], thrown.clone()),
            (&["@serialField x B}"], thrown.clone()),
            (&["@serialField x B d"], Ok(())),
            (&["@serialField x B "], Ok(())),
            (&["@serialField x B", ""], Ok(())),
            (&["@serialField x"], Ok(())),
            (&["@serialField 1 B"], Ok(())),
            (&["@serialField x B#a"], Ok(())),
        ];
        for (lines, expected) in cases {
            let lines = [&["Text.", ""], lines].concat();

            let parsed = parse(&lines)
                .and_then(|found| found.into_iter().collect::<Result<Vec<Found>, Thrown>>())
                .map(drop);

            assert_eq!(parsed, expected, "{lines:?}");
        }
    }

    #[test]
    fn when_parse_with_each_inline_only_tag_before_a_block_tag_then_returns_the_block_tag_read() {
        let tags = [
            "code",
            "docRoot",
            "index",
            "inheritDoc",
            "link",
            "linkplain",
            "literal",
            "snippet",
            "summary",
            "systemProperty",
            "value",
        ];
        for tag in tags {
            let line = format!("@{tag}@foo -\ta");

            let parsed = parse(&[&line]).map(drop);

            assert_eq!(
                parsed,
                Err(Thrown::OutOfBounds {
                    begin: 4,
                    length: 3
                }),
                "{tag:?}"
            );
        }
    }

    #[test]
    fn when_parse_with_deeply_nested_braces_in_inline_content_then_returns_past_their_close() {
        let depth = 100_000;
        let first = format!("{{@summary {}{}", "{".repeat(depth), "}".repeat(depth));

        let parsed = parse(&[&first, "@summary}", "-\ta"]).map(drop);

        assert_eq!(
            parsed,
            Err(Thrown::OutOfBounds {
                begin: 4,
                length: 3
            })
        );
    }
}
