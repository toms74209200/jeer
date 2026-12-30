use super::super::builder::{Op, Unformatted};
use super::super::doc::{BreakMode, Indent};
use super::annotations::AnnotationKind;
use super::ends::annotation_end;
use super::operators::{Assignment, assignment_end};
use super::primaries::{Class, Ended, Innermost, Parameterized, Primary};
use super::selectors::{Called, Enclosed, Qualifying, Referenced};
use super::{
    BREAK, CLOSE, FILL, FILL_SPACE, FORCED, MINUS_TWO, OPEN_PLUS_FOUR, OPEN_PLUS_TWO, OPEN_ZERO,
    PLUS_FOUR, PLUS_TWO, SPACE_BREAK, Visitor, ZERO,
};
use crate::lexer::token::{Punct, Token, TokenKind};
use crate::parser::creators::{ArrayInitializer, Created, Creator, Elements, Inner, Instance};
use crate::parser::declarations::Initializer;
use crate::parser::grammar::Lexeme;
use crate::parser::lambdas::{Body, Lambda, Parameters};
use crate::parser::modifiers::{self, ElementValue};
use crate::parser::names::{BasicTerm, Read};
use crate::parser::operators::{Assigned, Conditioned, Operand, Operation};
use crate::parser::selectors::{
    self, Dotted, End, Head as Started, Qualident, Qualified, Rest, Select, SuperSuffix,
};
use crate::parser::syntax::NodeKind;
use crate::parser::types::{Base, CreatorArguments, Dimension};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Literal {
    Int,
    Long,
    Float,
    Double,
    Boolean,
    Char,
    String,
    Null,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExpressionKind {
    Literal(Literal),
    Identifier,
    MemberSelect,
    NewArray,
    Operator(NodeKind, TokenKind),
    Other(NodeKind),
}

#[derive(Clone, Copy)]
pub(super) enum Items {
    Short,
    Long,
}

pub(super) struct Braced<'a> {
    pub(super) open: &'a Token,
    pub(super) elements: Spread<'a>,
    pub(super) close: &'a Token,
}

pub(super) enum Spread<'a> {
    Empty,
    Comma(&'a Token),
    Listed {
        first: Arrayed<'a>,
        rest: Vec<(&'a Token, Arrayed<'a>)>,
        trailing: Option<&'a Token>,
    },
}

pub(super) enum Creation<'a> {
    Initialized {
        new: &'a Lexeme,
        base: &'a Base<CreatorArguments>,
        dimensions: (&'a Dimension, &'a [Dimension]),
        initializer: &'a ArrayInitializer,
    },
    Sized,
    Other,
}

#[derive(Clone, Copy)]
pub(super) enum Parent {
    Annotation(AnnotationKind),
    Other,
}

#[derive(Clone, Copy)]
pub(super) enum Arrayed<'a> {
    Nested(&'a ArrayInitializer),
    Expression(&'a Assigned),
    Value(&'a ElementValue),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Counted {
    NewArray(usize),
    Other,
}

impl<'a> From<&'a Initializer> for Arrayed<'a> {
    fn from(initializer: &'a Initializer) -> Self {
        match initializer {
            Initializer::Array(nested) => Arrayed::Nested(nested),
            Initializer::Expression(expression) => Arrayed::Expression(expression),
        }
    }
}

pub(super) enum Table {
    Rows(usize),
    No,
}

struct Cell {
    column: usize,
    length: usize,
    kind: ExpressionKind,
}

pub(super) struct Link<'n> {
    pub(super) dot: Option<&'n Token>,
    pub(super) name: &'n Token,
    pub(super) call: Option<Called<'n>>,
    pub(super) indices: Vec<&'n selectors::Index>,
    pub(super) end: usize,
}

pub(super) enum Head<'n> {
    Declared(Innermost<'n>),
    Parameterized(Parameterized<'n>),
    Primary(Primary<'n>, Vec<&'n selectors::Index>),
    Reference(Referenced<'n>, Vec<&'n selectors::Index>),
    Enclosed(Enclosed<'n>, Vec<&'n selectors::Index>),
    Anonymous(Anonymous<'n>, &'n Token),
}

pub(super) enum Anonymous<'n> {
    Created(&'n Creator),
    Enclosed(Enclosed<'n>),
}

enum Bodied {
    Block,
    Expression,
}

enum Lone<'n> {
    Lambda(&'n Lambda, Bodied),
    Other,
}

fn lone(call: &selectors::Call) -> Lone<'_> {
    match call
        .listed
        .as_ref()
        .map(|(first, rest)| (first.as_ref(), rest.as_slice()))
    {
        Some((
            Assigned {
                target:
                    Conditioned {
                        condition: Operation::Operand(Operand::Lambda(lambda, rest)),
                        branches: None,
                    },
                value: None,
            },
            [],
        )) => match (&lambda.body, rest.as_slice()) {
            (Body::Block(_), []) => Lone::Lambda(lambda, Bodied::Block),
            (Body::Expression(_), []) => Lone::Lambda(lambda, Bodied::Expression),
            (Body::Block(_) | Body::Expression(_), [_, ..]) => Lone::Other,
        },
        _ => Lone::Other,
    }
}

enum Hugged<'n> {
    Lambda(&'n Lambda, Indent),
    Not,
}

enum Concatenation<'n> {
    Strings(Vec<&'n Token>),
    Other,
}

fn concatenation(expressed: &Assigned) -> Concatenation<'_> {
    match expressed {
        Assigned {
            target:
                Conditioned {
                    condition,
                    branches: None,
                },
            value: None,
        } => typed_concatenation(condition),
        Assigned { .. } => Concatenation::Other,
    }
}

fn joined<'n>(left: Concatenation<'n>, right: Concatenation<'n>) -> Concatenation<'n> {
    match (left, right) {
        (Concatenation::Strings(left), Concatenation::Strings(right)) => {
            Concatenation::Strings(left.into_iter().chain(right).collect())
        }
        (Concatenation::Other, _) | (_, Concatenation::Other) => Concatenation::Other,
    }
}

fn typed_concatenation(operation: &Operation) -> Concatenation<'_> {
    match operation {
        Operation::Binary(left, operator, .., right)
            if operator.token.kind == TokenKind::Punct(Punct::Plus) =>
        {
            joined(typed_concatenation(left), typed_concatenation(right))
        }
        Operation::Operand(Operand::Headed(head, rest)) => match (head.as_ref(), rest.as_slice()) {
            (Started::Literal(literal), [])
                if matches!(
                    literal.token.kind,
                    TokenKind::StringLiteral | TokenKind::TextBlock
                ) =>
            {
                Concatenation::Strings(vec![&literal.token])
            }
            (
                Started::Literal(_)
                | Started::Negative(..)
                | Started::This(..)
                | Started::Super(..)
                | Started::Created(_)
                | Started::Invocation { .. }
                | Started::Switch(_),
                _,
            ) => Concatenation::Other,
        },
        Operation::Operand(_) | Operation::Binary(..) | Operation::TypeTest(..) => {
            Concatenation::Other
        }
    }
}

pub(super) fn operation_start(operation: &Operation) -> &Token {
    match operation {
        Operation::Operand(operand) => operand_start(operand),
        Operation::Binary(left, ..) | Operation::TypeTest(left, ..) => operation_start(left),
    }
}

pub(super) fn lambda_start(lambda: &Lambda) -> &Token {
    match &lambda.parameters {
        Parameters::Single(name) => &name.token,
        Parameters::Implicit(enclosed) => &enclosed.open.token,
        Parameters::Explicit(enclosed) => &enclosed.open.token,
    }
}

pub(super) fn operand_start(operand: &Operand) -> &Token {
    match operand {
        Operand::Lambda(lambda, _) => lambda_start(lambda),
        Operand::Cast(cast) => &cast.open.token,
        Operand::Named(named) => &named.name.token,
        Operand::Basic(term) => match term.as_ref() {
            BasicTerm::Primitive { keyword, .. } | BasicTerm::Void { keyword, .. } => {
                &keyword.token
            }
        },
        Operand::Parenthesized(parenthesized, _) => &parenthesized.open.token,
        Operand::Headed(head, _) => match head.as_ref() {
            Started::Literal(literal) => &literal.token,
            Started::Negative(first, _) | Started::This(first, _) | Started::Super(first, _) => {
                &first.token
            }
            Started::Created(creator) => &creator.new.token,
            Started::Invocation { arguments, .. } => &arguments.open.token,
            Started::Switch(switch) => &switch.keyword.token,
        },
        Operand::Annotated(split) => Qualifying::from(&split.qualifier).start(),
        Operand::AnnotatedName(name) => &name.name.token,
        Operand::Prefix(operator, _) => &operator.token,
        Operand::Postfix(operand, _) => operand_start(operand),
    }
}

fn element_bounds(element: Arrayed<'_>) -> (&Token, &Token) {
    match element {
        Arrayed::Nested(initializer) => (&initializer.open.token, &initializer.close.token),
        Arrayed::Expression(assigned) => (
            operation_start(&assigned.target.condition),
            assignment_end(Assignment::from(assigned)),
        ),
        Arrayed::Value(ElementValue::Array { open, close, .. }) => (&open.token, &close.token),
        Arrayed::Value(ElementValue::Annotation(annotation)) => {
            (&annotation.at.token, annotation_end(annotation))
        }
        Arrayed::Value(ElementValue::Expression(conditioned)) => (
            operation_start(&conditioned.condition),
            assignment_end(Assignment::from(conditioned.as_ref())),
        ),
    }
}

fn counted(element: Arrayed<'_>) -> Counted {
    match element {
        Arrayed::Nested(initializer) => Counted::NewArray(match &initializer.elements {
            Elements::Empty | Elements::Comma(_) => 0,
            Elements::Listed { first, rest, .. } => std::iter::once(first.as_ref())
                .chain(rest.iter().map(|(_, element)| element))
                .map(|element| match counted(Arrayed::from(element)) {
                    Counted::NewArray(length) => length,
                    Counted::Other => 1,
                })
                .sum(),
        }),
        Arrayed::Expression(Assigned {
            target,
            value: None,
        }) => created(target),
        Arrayed::Expression(Assigned { value: Some(_), .. })
        | Arrayed::Value(ElementValue::Annotation(_)) => Counted::Other,
        Arrayed::Value(ElementValue::Array { elements, .. }) => Counted::NewArray(match elements {
            modifiers::Elements::Empty | modifiers::Elements::Comma(_) => 0,
            modifiers::Elements::Values { first, rest, .. } => std::iter::once(first.as_ref())
                .chain(rest.iter().map(|(_, value)| value))
                .map(|value| match counted(Arrayed::Value(value)) {
                    Counted::NewArray(length) => length,
                    Counted::Other => 1,
                })
                .sum(),
        }),
        Arrayed::Value(ElementValue::Expression(conditioned)) => created(conditioned),
    }
}

fn created(conditioned: &Conditioned) -> Counted {
    match creation(conditioned) {
        Creation::Initialized { initializer, .. } => counted(Arrayed::Nested(initializer)),
        Creation::Sized => Counted::NewArray(1),
        Creation::Other => Counted::Other,
    }
}

pub(super) fn creation(conditioned: &Conditioned) -> Creation<'_> {
    match conditioned {
        Conditioned {
            condition: Operation::Operand(Operand::Headed(head, rest)),
            branches: None,
        } => match (head.as_ref(), rest.as_slice()) {
            (Started::Created(creator), []) => match &creator.created {
                Created::Initialized {
                    base,
                    first,
                    more,
                    initializer,
                } => Creation::Initialized {
                    new: &creator.new,
                    base,
                    dimensions: (first, more),
                    initializer,
                },
                Created::Sized { .. } => Creation::Sized,
                Created::Class(_) => Creation::Other,
            },
            (_, _) => Creation::Other,
        },
        _ => Creation::Other,
    }
}

fn element_kind(source: &str, element: Arrayed<'_>) -> ExpressionKind {
    match element {
        Arrayed::Nested(_) | Arrayed::Value(ElementValue::Array { .. }) => ExpressionKind::NewArray,
        Arrayed::Expression(Assigned {
            value: Some((operator, _)),
            ..
        }) => ExpressionKind::Operator(NodeKind::Assignment, operator.token.kind),
        Arrayed::Expression(Assigned {
            target,
            value: None,
        }) => conditioned_kind(source, target),
        Arrayed::Value(ElementValue::Annotation(_)) => ExpressionKind::Other(NodeKind::Annotation),
        Arrayed::Value(ElementValue::Expression(conditioned)) => {
            conditioned_kind(source, conditioned)
        }
    }
}

fn conditioned_kind(source: &str, conditioned: &Conditioned) -> ExpressionKind {
    match conditioned {
        Conditioned {
            branches: Some(_), ..
        } => ExpressionKind::Other(NodeKind::Conditional),
        Conditioned {
            condition: Operation::Operand(operand),
            branches: None,
        } => operand_kind(
            source,
            match operand {
                Operand::Prefix(_, unary) | Operand::Postfix(unary, _) => unary,
                operand => operand,
            },
        ),
        Conditioned {
            condition: Operation::Binary(_, operator, ..),
            branches: None,
        } => ExpressionKind::Operator(NodeKind::Binary, operator.token.kind),
        Conditioned {
            condition: Operation::TypeTest(..),
            branches: None,
        } => ExpressionKind::Other(NodeKind::InstanceOf),
    }
}

fn operand_kind(source: &str, operand: &Operand) -> ExpressionKind {
    let (rest, base): (&[Rest], ExpressionKind) = match operand {
        Operand::Lambda(_, rest) => (rest, ExpressionKind::Other(NodeKind::Lambda)),
        Operand::Cast(_) => (&[], ExpressionKind::Other(NodeKind::Cast)),
        Operand::Named(named) => (
            &named.rest,
            match &named.read {
                Read::Qualified(qualident) => qualident_kind(qualident),
                Read::ClassLiteral { .. } | Read::Typed { .. } | Read::Referenced { .. } => {
                    ExpressionKind::MemberSelect
                }
            },
        ),
        Operand::Basic(term) => match term.as_ref() {
            BasicTerm::Primitive { rest, .. } | BasicTerm::Void { rest, .. } => {
                (rest, ExpressionKind::MemberSelect)
            }
        },
        Operand::Parenthesized(_, rest) => (rest, ExpressionKind::Other(NodeKind::Parenthesized)),
        Operand::Headed(head, rest) => (rest, head_kind(source, head)),
        Operand::Annotated(..) => (&[], ExpressionKind::Other(NodeKind::MethodReference)),
        Operand::AnnotatedName(name) => (&name.rest, qualident_kind(&name.qualident)),
        Operand::Prefix(operator, _) => (
            &[],
            ExpressionKind::Operator(NodeKind::Unary, operator.token.kind),
        ),
        Operand::Postfix(_, operator) => (
            &[],
            ExpressionKind::Operator(NodeKind::Postfix, operator.token.kind),
        ),
    };
    match rest.last() {
        Some(Rest::Index(_)) => ExpressionKind::Other(NodeKind::ArrayAccess),
        Some(Rest::Reference(_)) => ExpressionKind::Other(NodeKind::MethodReference),
        Some(Rest::Dotted(_, Dotted::Super(..))) => ExpressionKind::Other(NodeKind::MethodCall),
        Some(Rest::Dotted(_, Dotted::Created(_))) => ExpressionKind::Other(NodeKind::NewClass),
        Some(Rest::Dotted(_, Dotted::Select(select))) => select_kind(select),
        None => base,
    }
}

fn head_kind(source: &str, head: &Started) -> ExpressionKind {
    match head {
        Started::Literal(value) => ExpressionKind::Literal(literal(source, &value.token)),
        Started::Negative(_, value) => ExpressionKind::Literal(literal(source, &value.token)),
        Started::This(_, None) => ExpressionKind::Identifier,
        Started::This(_, Some(_)) | Started::Invocation { .. } => {
            ExpressionKind::Other(NodeKind::MethodCall)
        }
        Started::Super(_, suffix) => super_kind(suffix),
        Started::Created(creator) => match creator.created {
            Created::Class(_) => ExpressionKind::Other(NodeKind::NewClass),
            Created::Initialized { .. } | Created::Sized { .. } => ExpressionKind::NewArray,
        },
        Started::Switch(_) => ExpressionKind::Other(NodeKind::SwitchExpr),
    }
}

fn literal(source: &str, token: &Token) -> Literal {
    let last = source[token.start..token.end].chars().last();
    match (token.kind, last) {
        (TokenKind::IntegerLiteral, Some('l' | 'L')) => Literal::Long,
        (TokenKind::IntegerLiteral, _) => Literal::Int,
        (TokenKind::FloatingLiteral, Some('f' | 'F')) => Literal::Float,
        (TokenKind::FloatingLiteral, _) => Literal::Double,
        (TokenKind::True | TokenKind::False, _) => Literal::Boolean,
        (TokenKind::CharLiteral, _) => Literal::Char,
        (TokenKind::StringLiteral | TokenKind::TextBlock, _) => Literal::String,
        (
            TokenKind::Null
            | TokenKind::Whitespace
            | TokenKind::Newline
            | TokenKind::LineComment
            | TokenKind::BlockComment
            | TokenKind::JavadocComment
            | TokenKind::Identifier
            | TokenKind::Keyword(_)
            | TokenKind::Punct(_)
            | TokenKind::Eof,
            _,
        ) => Literal::Null,
    }
}

fn qualident_kind(qualident: &Qualident) -> ExpressionKind {
    match (&qualident.end, qualident.segments.as_slice()) {
        (None, []) => ExpressionKind::Identifier,
        (None, [_, ..]) => ExpressionKind::MemberSelect,
        (Some(End::Call(_)), _) => ExpressionKind::Other(NodeKind::MethodCall),
        (Some(End::Index(_)), _) => ExpressionKind::Other(NodeKind::ArrayAccess),
        (Some(End::Dotted(_, qualified)), _) => match qualified.as_ref() {
            Qualified::Class(_) | Qualified::This(_) => ExpressionKind::MemberSelect,
            Qualified::Super(_, suffix) => super_kind(suffix),
            Qualified::Created(_) => ExpressionKind::Other(NodeKind::NewClass),
            Qualified::Invoked(_) => ExpressionKind::Other(NodeKind::MethodCall),
        },
    }
}

fn super_kind(suffix: &SuperSuffix) -> ExpressionKind {
    match suffix {
        SuperSuffix::Call(_) => ExpressionKind::Other(NodeKind::MethodCall),
        SuperSuffix::Reference(_) => ExpressionKind::Other(NodeKind::MethodReference),
        SuperSuffix::Select(_, select) => select_kind(select),
    }
}

fn select_kind(select: &Select) -> ExpressionKind {
    match select {
        Select::Field(_) => ExpressionKind::MemberSelect,
        Select::Invoked(_) => ExpressionKind::Other(NodeKind::MethodCall),
    }
}

impl<'a> Visitor<'a> {
    pub(super) fn dotted(
        &mut self,
        head: Option<Head<'a>>,
        links: Vec<Link<'a>>,
        start: usize,
    ) -> Result<(), Unformatted> {
        let log_methods = [
            "at",
            "atConfig",
            "atDebug",
            "atFine",
            "atFiner",
            "atFinest",
            "atInfo",
            "atMostEvery",
            "atSevere",
            "atWarning",
            "every",
            "log",
            "logVarargs",
            "perUnique",
            "withCause",
            "withStackTrace",
        ];
        let name = |link: &Link| &self.source[link.name.start..link.name.end];
        let logging = match (head.is_none(), links.as_slice()) {
            (true, [receiver, calls @ .., last]) => {
                receiver.call.is_none()
                    && receiver.indices.is_empty()
                    && matches!(name(last), "log" | "logVarargs")
                    && calls.iter().chain([last]).all(|link| {
                        link.call.is_some()
                            && link.indices.is_empty()
                            && log_methods.contains(&name(link))
                    })
            }
            (_, _) => false,
        };
        match logging {
            true => self.prefixed_dot(&links, false, &[links.len() - 1], BreakMode::Fill),
            false => self.chain(head, links, start),
        }
    }

    pub(super) fn chain(
        &mut self,
        head: Option<Head<'a>>,
        links: Vec<Link<'a>>,
        start: usize,
    ) -> Result<(), Unformatted> {
        let has_head = head.is_some();
        let mut need_dot = false;
        if let Some(head) = head {
            #[derive(Clone, Copy)]
            enum Opening<'n> {
                Anonymous(&'n Token),
                Bodyless(&'n selectors::Call),
                Plain,
            }
            let opening = match &head {
                Head::Anonymous(_, dot) => Opening::Anonymous(dot),
                Head::Primary(
                    Primary::Created(Creator {
                        created:
                            Created::Class(Instance {
                                body: None, call, ..
                            }),
                        ..
                    }),
                    _,
                )
                | Head::Enclosed(
                    Enclosed {
                        inner:
                            Inner {
                                instance:
                                    Instance {
                                        body: None, call, ..
                                    },
                                ..
                            },
                        ..
                    },
                    _,
                ) => Opening::Bodyless(call),
                Head::Primary(
                    Primary::Created(Creator {
                        created:
                            Created::Class(Instance { body: Some(_), .. })
                            | Created::Initialized { .. }
                            | Created::Sized { .. },
                        ..
                    })
                    | Primary::Literal(_)
                    | Primary::Negative(..)
                    | Primary::Switch(_)
                    | Primary::SuperReference(..)
                    | Primary::Parenthesized(_)
                    | Primary::Lambda(_)
                    | Primary::Type(_)
                    | Primary::Annotated(_)
                    | Primary::Declared(_),
                    _,
                )
                | Head::Enclosed(
                    Enclosed {
                        inner:
                            Inner {
                                instance: Instance { body: Some(_), .. },
                                ..
                            },
                        ..
                    },
                    _,
                )
                | Head::Reference(..)
                | Head::Declared(..)
                | Head::Parameterized(_) => Opening::Plain,
            };
            match opening {
                Opening::Anonymous(_) => self.builder.add(OPEN_ZERO)?,
                Opening::Bodyless(call) => {
                    self.builder.add(OPEN_PLUS_FOUR)?;
                    if !links.is_empty() {
                        self.do_not_hug(call)?;
                    }
                }
                Opening::Plain => self.builder.add(OPEN_PLUS_FOUR)?,
            }
            let indices = match head {
                Head::Declared(innermost) => {
                    self.parameterized_type(Ended::Class(Class::Type(innermost)), start)?;
                    Vec::new()
                }
                Head::Parameterized(parameterized) => {
                    self.parameterized_type(Ended::Parameterized(parameterized), start)?;
                    Vec::new()
                }
                Head::Primary(primary, indices) => {
                    self.typed_head(&primary)?;
                    indices
                }
                Head::Reference(referenced, indices) => {
                    self.typed_reference(referenced.reference, &|visitor| {
                        visitor.typed_qualifier(&referenced.qualifier)
                    })?;
                    indices
                }
                Head::Enclosed(enclosed, indices) => {
                    self.typed_qualified_creation(&enclosed)?;
                    indices
                }
                Head::Anonymous(Anonymous::Created(creator), _) => {
                    self.typed_head(&Primary::Created(creator))?;
                    Vec::new()
                }
                Head::Anonymous(Anonymous::Enclosed(enclosed), _) => {
                    self.typed_qualified_creation(&enclosed)?;
                    Vec::new()
                }
            };
            match opening {
                Opening::Anonymous(dot) => self.token(dot, ZERO, None)?,
                Opening::Bodyless(..) | Opening::Plain => {
                    self.builder.add(BREAK)?;
                    need_dot = true;
                }
            }
            self.indices(&indices)?;
            if links.is_empty() {
                return self.builder.add(CLOSE);
            }
        }
        let mut names = Vec::new();
        for link in &links {
            names.push(&self.source[link.name.start..link.name.end]);
            if link.call.is_some() || !link.indices.is_empty() {
                break;
            }
        }
        let mut prefixes: Vec<usize> = Vec::new();
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Case {
            Uppercase,
            Lowercase,
            UpperCamel,
            LowerCamel,
        }
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum State {
            Start,
            Type,
            FirstStaticMember,
            Reject,
            Ambiguous,
        }
        let mut state = State::Start;
        let mut type_length = None;
        for (index, name) in names.iter().enumerate() {
            let (mut first_upper, mut upper, mut lower, mut first) = (false, false, false, true);
            for c in name
                .encode_utf16()
                .filter_map(|unit| char::from_u32(u32::from(unit)))
                .filter(|c| c.is_alphabetic())
            {
                if first {
                    first_upper = c.is_uppercase();
                    first = false;
                }
                upper |= c.is_uppercase();
                lower |= c.is_lowercase();
            }
            let case = match (
                first_upper,
                lower || name.encode_utf16().count() == 1,
                upper,
            ) {
                (true, true, _) => Case::UpperCamel,
                (true, false, _) => Case::Uppercase,
                (false, _, true) => Case::LowerCamel,
                (false, _, false) => Case::Lowercase,
            };
            state = match (state, case) {
                (State::Start, Case::Uppercase) => State::Ambiguous,
                (State::Start, Case::LowerCamel) => State::Reject,
                (State::Start, Case::Lowercase) => State::Start,
                (State::Start | State::Type | State::Ambiguous, Case::UpperCamel) => State::Type,
                (State::Type, Case::Uppercase | Case::LowerCamel | Case::Lowercase) => {
                    State::FirstStaticMember
                }
                (State::Ambiguous, Case::Uppercase) => State::Ambiguous,
                (State::Ambiguous, Case::LowerCamel | Case::Lowercase)
                | (State::FirstStaticMember | State::Reject, _) => State::Reject,
            };
            match state {
                State::Reject => break,
                State::Type | State::FirstStaticMember => type_length = Some(index),
                State::Start | State::Ambiguous => {}
            }
        }
        if let Some(length) = type_length {
            prefixes.push(length);
        }
        let invocations: Vec<usize> = links
            .iter()
            .enumerate()
            .filter(|(_, link)| link.call.is_some() && link.indices.is_empty())
            .map(|(index, _)| index)
            .collect();
        let counted = invocations
            .iter()
            .filter(|&&index| index > 0 || has_head)
            .count();
        if let (1, Some(&first)) = (counted, invocations.first())
            && first > 0
            && !prefixes.contains(&first)
        {
            prefixes.push(first);
        }
        if let (true, Some(first)) = (prefixes.is_empty(), links.first())
            && first.dot.is_none()
            && first.call.is_none()
            && first.indices.is_empty()
            && matches!(
                &self.source[first.name.start..first.name.end],
                "this" | "super"
            )
        {
            prefixes.push(1);
        }
        let streams: Vec<usize> = invocations
            .iter()
            .copied()
            .filter(|&index| {
                let name = links[index].name;
                matches!(
                    &self.source[name.start..name.end],
                    "stream" | "parallelStream" | "toBuilder"
                )
            })
            .collect();
        for &stream in &streams {
            if !prefixes.contains(&stream) {
                prefixes.push(stream);
            }
        }
        match prefixes.is_empty() {
            true => self.regular_dot(&links, need_dot, start)?,
            false => {
                let fill = match streams.is_empty() {
                    true => BreakMode::Fill,
                    false => BreakMode::Unified,
                };
                self.prefixed_dot(&links, need_dot, &prefixes, fill)?;
            }
        }
        if has_head {
            self.builder.add(CLOSE)?;
        }
        Ok(())
    }

    fn regular_dot(
        &mut self,
        links: &[Link<'a>],
        need_dot: bool,
        start: usize,
    ) -> Result<(), Unformatted> {
        let trailing = links.len() > 1;
        if !need_dot {
            self.builder.add(OPEN_PLUS_FOUR)?;
        }
        let minimum = 4;
        let mut length = match need_dot {
            true => minimum,
            false => 0,
        };
        let mut dotted = need_dot;
        for (index, link) in links.iter().enumerate() {
            let broken = need_dot || (dotted && link.dot.is_some() && length > minimum);
            if let (true, Some(dot)) = (dotted, link.dot) {
                if length > minimum {
                    self.builder.add(BREAK)?;
                }
                self.token(dot, ZERO, None)?;
                length += 1;
            }
            let first_line = !broken && index + 1 < links.len();
            if let (true, Some((_, call))) = (first_line, link.call) {
                self.do_not_hug(call)?;
            }
            let filled = match (
                link.call,
                link.dot,
                links.len() >= 2,
                link.indices.is_empty(),
            ) {
                (Some((None, arguments)), None, true, true)
                    if self.source[link.name.start..link.name.end]
                        .encode_utf16()
                        .count()
                        <= 4 =>
                {
                    match (&arguments.listed, lone(arguments)) {
                        (Some((argument, rest)), Lone::Other) if rest.is_empty() => Some((
                            &arguments.open.token,
                            argument.as_ref(),
                            &arguments.close.token,
                        )),
                        _ => None,
                    }
                }
                _ => None,
            };
            match filled {
                Some((open, argument, close)) => {
                    self.builder.add(OPEN_ZERO)?;
                    self.builder.add(OPEN_ZERO)?;
                    self.token(link.name, ZERO, None)?;
                    self.token(open, ZERO, None)?;
                    self.typed_expression(argument)?;
                    self.builder.add(CLOSE)?;
                    self.token(close, ZERO, None)?;
                    self.builder.add(CLOSE)?;
                }
                None => {
                    let type_tag = self.builder.tag();
                    self.up_to_arguments(link, type_tag)?;
                    let indent = match trailing || dotted {
                        true => PLUS_FOUR,
                        false => ZERO,
                    };
                    let hugged = match first_line {
                        true => PLUS_FOUR,
                        false => ZERO,
                    };
                    self.arguments_and_indices(
                        link,
                        Indent::If(type_tag, Box::new(PLUS_FOUR), Box::new(ZERO)),
                        indent,
                        hugged,
                    )?;
                }
            }
            length += self.source[start..link.end]
                .encode_utf16()
                .take(minimum + 1)
                .count();
            dotted = true;
        }
        if !need_dot {
            self.builder.add(CLOSE)?;
        }
        Ok(())
    }

    fn prefixed_dot(
        &mut self,
        links: &[Link<'a>],
        need_dot: bool,
        prefixes: &[usize],
        fill: BreakMode,
    ) -> Result<(), Unformatted> {
        let trailing = prefixes.last().is_some_and(|&last| last + 1 < links.len());
        self.builder.add(OPEN_PLUS_FOUR)?;
        for _ in prefixes {
            self.builder.add(OPEN_ZERO)?;
        }
        let mut unconsumed = prefixes.to_vec();
        unconsumed.sort_unstable();
        unconsumed.reverse();
        let name_tag = self.builder.tag();
        let mut dotted = need_dot;
        for (index, link) in links.iter().enumerate() {
            if let (false, true, Some((_, call))) = (
                need_dot,
                (index == 0 || prefixes.contains(&index)) && index + 1 < links.len(),
                link.call,
            ) {
                self.do_not_hug(call)?;
            }
            if let (true, Some(dot)) = (dotted, link.dot) {
                let mode = match unconsumed.last() {
                    Some(&prefix) if index <= prefix => fill,
                    Some(_) | None => BreakMode::Unified,
                };
                self.builder.add(Op::Break {
                    mode,
                    flat: "",
                    plus_indent: ZERO,
                    tag: Some(name_tag),
                })?;
                self.token(dot, ZERO, None)?;
            }
            let type_tag = self.builder.tag();
            self.up_to_arguments(link, type_tag)?;
            if unconsumed.last() == Some(&index) {
                self.builder.add(CLOSE)?;
                unconsumed.pop();
            }
            let otherwise = match trailing {
                true => PLUS_FOUR,
                false => ZERO,
            };
            self.arguments_and_indices(
                link,
                Indent::If(type_tag, Box::new(PLUS_FOUR), Box::new(ZERO)),
                Indent::If(name_tag, Box::new(PLUS_FOUR), Box::new(otherwise.clone())),
                Indent::If(name_tag, Box::new(ZERO), Box::new(otherwise)),
            )?;
            dotted = true;
        }
        self.builder.add(CLOSE)
    }

    fn up_to_arguments(
        &mut self,
        link: &Link<'a>,
        type_tag: super::super::doc::BreakTag,
    ) -> Result<(), Unformatted> {
        if let Some((Some(type_arguments), _)) = link.call {
            self.builder.add(OPEN_PLUS_FOUR)?;
            self.typed_type_argument_list(type_arguments, OPEN_ZERO)?;
            self.builder.add(Op::Break {
                mode: BreakMode::Unified,
                flat: "",
                plus_indent: ZERO,
                tag: Some(type_tag),
            })?;
            self.builder.add(CLOSE)?;
        }
        self.token(link.name, ZERO, None)
    }

    fn arguments_and_indices(
        &mut self,
        link: &Link<'a>,
        type_indent: Indent,
        indent: Indent,
        hugged_indent: Indent,
    ) -> Result<(), Unformatted> {
        if let Some((_, call)) = link.call {
            self.builder.add(Op::Open(type_indent))?;
            self.arguments(call, indent, hugged_indent)?;
            self.builder.add(CLOSE)?;
        }
        self.indices(&link.indices)
    }

    pub(super) fn indices(&mut self, indices: &[&'a selectors::Index]) -> Result<(), Unformatted> {
        if indices.is_empty() {
            return Ok(());
        }
        self.builder.add(OPEN_ZERO)?;
        for index in indices {
            self.token(&index.open.token, ZERO, None)?;
            self.builder.add(FILL)?;
            self.typed_expression(&index.index)?;
            self.token(&index.close.token, ZERO, None)?;
        }
        self.builder.add(CLOSE)
    }

    pub(super) fn do_not_hug(&mut self, arguments: &'a selectors::Call) -> Result<(), Unformatted> {
        match lone(arguments) {
            Lone::Lambda(only, Bodied::Block) => {
                self.not_huggable.insert(std::ptr::from_ref(only).addr());
            }
            Lone::Lambda(_, Bodied::Expression) | Lone::Other => {}
        }
        Ok(())
    }

    pub(super) fn arguments(
        &mut self,
        arguments: &'a selectors::Call,
        plus_indent: Indent,
        hugged_plus_indent: Indent,
    ) -> Result<(), Unformatted> {
        let items = arguments
            .listed
            .as_ref()
            .map(|(first, rest)| (first.as_ref(), rest.as_slice()));
        let rows = match items {
            Some((first, [pair, tail @ ..])) => match tail.as_chunks::<2>() {
                (rows, []) => match self.tabular(
                    Arrayed::Expression(first),
                    &std::iter::once(pair)
                        .chain(tail)
                        .map(|(_, item)| Arrayed::Expression(item))
                        .collect::<Vec<Arrayed<'a>>>(),
                ) {
                    Table::Rows(2) => Some((first, pair, rows)),
                    Table::Rows(_) | Table::No => None,
                },
                (_, [_, ..]) => None,
            },
            Some((_, [])) | None => None,
        };
        let format = match items.map_or(Concatenation::Other, |(first, _)| concatenation(first)) {
            Concatenation::Strings(strings) => strings.iter().any(|token| {
                let decoded: Vec<char> = self
                    .decoded
                    .decoded(token.start, token.end)
                    .chars()
                    .collect();
                let value = crate::lexer::literal::string_value(&decoded);
                let chars: Vec<char> = value.chars().collect();
                value.contains('%')
                    || chars.windows(3).any(|window| {
                        window[0] == '{' && window[1].is_ascii_digit() && window[2] == '}'
                    })
            }),
            Concatenation::Other => false,
        };
        let huggable = match lone(arguments) {
            Lone::Lambda(only, bodied)
                if !self.not_huggable.contains(&std::ptr::from_ref(only).addr()) =>
            {
                Hugged::Lambda(
                    only,
                    match bodied {
                        Bodied::Block => ZERO,
                        Bodied::Expression => hugged_plus_indent,
                    },
                )
            }
            Lone::Lambda(..) | Lone::Other => Hugged::Not,
        };
        let opener = match huggable {
            Hugged::Lambda(only, hugged_plus_indent) => {
                let point = self.builder.hug_point();
                self.hug_points
                    .insert(std::ptr::from_ref(only).addr(), point);
                self.builder.add(Op::OpenHuggable {
                    plus_indent,
                    hugged_plus_indent,
                    point,
                })?;
                Op::OpenHuggedArguments
            }
            Hugged::Not => {
                self.builder.add(Op::Open(plus_indent))?;
                OPEN_ZERO
            }
        };
        self.token(&arguments.open.token, ZERO, None)?;
        match (rows, items, format) {
            (Some((first, (comma, second), rows)), _, _) => {
                self.builder.add(FORCED)?;
                self.builder.add(OPEN_ZERO)?;
                for (separator, left, comma, right) in std::iter::once((None, first, comma, second))
                    .chain(rows.iter().map(|[(separator, left), (comma, right)]| {
                        (Some(separator), left, comma, right)
                    }))
                {
                    if let Some(separator) = separator {
                        self.token(&separator.token, ZERO, None)?;
                        self.builder.add(FORCED)?;
                    }
                    self.builder.add(OPEN_PLUS_FOUR)?;
                    self.typed_expression(left)?;
                    self.token(&comma.token, ZERO, None)?;
                    self.builder.add(SPACE_BREAK)?;
                    self.typed_expression(right)?;
                    self.builder.add(CLOSE)?;
                }
                self.builder.add(CLOSE)?;
            }
            (None, None, _) => {}
            (None, Some((first, [(comma, second), tail @ ..])), true) => {
                self.builder.add(BREAK)?;
                self.builder.add(OPEN_ZERO)?;
                self.typed_expression(first)?;
                self.token(&comma.token, ZERO, None)?;
                self.builder.add(SPACE_BREAK)?;
                self.builder.add(OPEN_ZERO)?;
                self.argument_list(second, tail, OPEN_ZERO)?;
                self.builder.add(CLOSE)?;
                self.builder.add(CLOSE)?;
            }
            (None, Some((first, rest)), _) => {
                self.builder.add(BREAK)?;
                self.argument_list(first, rest, opener)?;
            }
        }
        self.token(&arguments.close.token, ZERO, None)?;
        self.builder.add(CLOSE)
    }

    fn argument_list(
        &mut self,
        first: &'a Assigned,
        rest: &'a [(Lexeme, Assigned)],
        opener: Op<'static>,
    ) -> Result<(), Unformatted> {
        self.builder.add(opener)?;
        let bounds: Vec<(&Token, &Token)> = std::iter::once(first)
            .chain(rest.iter().map(|(_, item)| item))
            .map(|assigned| {
                (
                    operation_start(&assigned.target.condition),
                    assignment_end(Assignment::from(assigned)),
                )
            })
            .collect();
        let mode = match self.short_items(&bounds) {
            Items::Short => BreakMode::Fill,
            Items::Long => BreakMode::Unified,
        };
        self.typed_expression(first)?;
        for (comma, item) in rest {
            self.token(&comma.token, ZERO, None)?;
            self.builder.add(Op::Break {
                mode,
                flat: " ",
                plus_indent: ZERO,
                tag: None,
            })?;
            self.typed_expression(item)?;
        }
        self.builder.add(CLOSE)
    }

    pub(super) fn short_items(&self, bounds: &[(&Token, &Token)]) -> Items {
        match bounds
            .iter()
            .any(|bound| self.actual_units(*bound).take(10).count() >= 10)
        {
            true => Items::Long,
            false => Items::Short,
        }
    }

    pub(super) fn array_layout(
        &mut self,
        braced: Braced<'a>,
        parent: Parent,
    ) -> Result<(), Unformatted> {
        let Braced {
            open,
            elements,
            close,
        } = braced;
        let (first, rest, trailing) = match elements {
            Spread::Listed {
                first,
                rest,
                trailing,
            } => (first, rest, trailing),
            Spread::Empty => {
                self.token(open, ZERO, Some(PLUS_TWO))?;
                return self.token(close, PLUS_TWO, None);
            }
            Spread::Comma(comma) => {
                self.token(open, ZERO, Some(PLUS_TWO))?;
                self.token(comma, ZERO, None)?;
                return self.token(close, PLUS_TWO, None);
            }
        };
        let visit = |visitor: &mut Self, element: Arrayed<'a>| match element {
            Arrayed::Nested(array) => visitor.typed_array_initializer(array, Parent::Other),
            Arrayed::Expression(expression) => visitor.typed_expression(expression),
            Arrayed::Value(value) => visitor.typed_element_value(value, Parent::Other),
        };
        let elements: Vec<Arrayed<'a>> = rest.iter().map(|(_, element)| *element).collect();
        let expressions: Vec<Arrayed<'a>> = std::iter::once(first)
            .chain(elements.iter().copied())
            .collect();
        let followed: Vec<(Arrayed<'a>, Option<&'a Token>)> = expressions
            .iter()
            .copied()
            .zip(
                rest.iter()
                    .map(|(comma, _)| Some(*comma))
                    .chain(std::iter::once(trailing)),
            )
            .collect();
        match self.tabular(first, &elements) {
            Table::Rows(columns) => {
                self.builder.add(OPEN_PLUS_TWO)?;
                self.token(open, ZERO, None)?;
                self.builder.add(FORCED)?;
                for (row, items) in followed.chunks(columns).enumerate() {
                    if row > 0 {
                        self.builder.add(FORCED)?;
                    }
                    match (counted(items[0].0), columns) {
                        (Counted::NewArray(_), _) | (Counted::Other, 1) => {
                            self.builder.add(OPEN_ZERO)?;
                        }
                        (Counted::Other, _) => self.builder.add(OPEN_PLUS_FOUR)?,
                    }
                    for (column, (element, comma)) in items.iter().enumerate() {
                        visit(self, *element)?;
                        if let Some(comma) = comma {
                            self.token(comma, ZERO, None)?;
                        }
                        if column + 1 < items.len() {
                            self.builder.add(FILL_SPACE)?;
                        }
                    }
                    self.builder.add(CLOSE)?;
                }
                self.builder.add(Op::Break {
                    mode: BreakMode::Unified,
                    flat: "",
                    plus_indent: MINUS_TWO,
                    tag: None,
                })?;
                self.builder.add(CLOSE)?;
                self.token(close, PLUS_TWO, None)
            }
            Table::No => {
                let bounds: Vec<(&Token, &Token)> = expressions
                    .iter()
                    .map(|element| element_bounds(*element))
                    .collect();
                let items = self.short_items(&bounds);
                let mode = match items {
                    Items::Short => BreakMode::Fill,
                    Items::Long => BreakMode::Unified,
                };
                let own_line = match (items, parent) {
                    (Items::Short, _)
                    | (Items::Long, Parent::Annotation(AnnotationKind::Type) | Parent::Other) => {
                        true
                    }
                    (Items::Long, Parent::Annotation(AnnotationKind::Declaration)) => false,
                };
                self.builder.add(OPEN_PLUS_TWO)?;
                self.token(open, ZERO, Some(PLUS_TWO))?;
                let next = bounds
                    .last()
                    .and_then(|(_, end)| self.builder.input.covering(end.end));
                let opening = match next.map(|token| token.tok.text) {
                    Some(",") => BreakMode::Forced,
                    Some(_) | None => BreakMode::Unified,
                };
                self.builder.add(Op::Break {
                    mode: opening,
                    flat: "",
                    plus_indent: ZERO,
                    tag: None,
                })?;
                if own_line {
                    self.builder.add(OPEN_ZERO)?;
                }
                for (index, (element, comma)) in followed.iter().enumerate() {
                    visit(self, *element)?;
                    if let Some(comma) = comma {
                        self.token(comma, ZERO, None)?;
                    }
                    if index + 1 < followed.len() {
                        self.builder.add(Op::Break {
                            mode,
                            flat: " ",
                            plus_indent: ZERO,
                            tag: None,
                        })?;
                    }
                }
                if own_line {
                    self.builder.add(CLOSE)?;
                }
                self.builder.add(Op::Break {
                    mode: BreakMode::Unified,
                    flat: "",
                    plus_indent: MINUS_TWO,
                    tag: None,
                })?;
                self.builder.add(CLOSE)?;
                self.token(close, PLUS_TWO, None)
            }
        }
    }

    fn actual_column(&self, start: &Token) -> usize {
        let (token, _) = self.builder.input.pieces(start);
        token
            .before
            .iter()
            .take_while(|tok| !self.source[tok.position..token.tok.position].contains('\n'))
            .filter(|tok| {
                matches!(tok.kind, super::super::input::TokKind::Comment(..))
                    && tok.position < token.tok.position
            })
            .min_by_key(|tok| tok.position)
            .map_or(token.tok.column, |tok| tok.column)
    }

    fn tabular(&self, first: Arrayed<'_>, rest: &[Arrayed<'_>]) -> Table {
        let start = self.actual_column(element_bounds(first).0);
        let collected: Vec<Cell> = std::iter::once(&first)
            .chain(rest)
            .map(|element| Cell {
                column: self.actual_column(element_bounds(*element).0),
                length: match counted(*element) {
                    Counted::NewArray(length) => length,
                    Counted::Other => 1,
                },
                kind: element_kind(self.source, *element),
            })
            .collect();
        let cells = &collected[..];
        let mut rows: Vec<&[Cell]> = Vec::new();
        let mut index = 0;
        while index < cells.len() {
            if cells[index].column != start {
                return Table::No;
            }
            let from = index;
            index += 1;
            while index < cells.len() && cells[index].column > start {
                index += 1;
            }
            let row = &cells[from..index];
            if rows.is_empty()
                && (index == cells.len() || row.iter().map(|cell| cell.length).sum::<usize>() <= 1)
            {
                return Table::No;
            }
            rows.push(row);
        }
        let parallel = |column: usize, at_least: usize| {
            let mut counts: Vec<(ExpressionKind, usize)> = Vec::new();
            for row in &rows {
                let Some(item) = row.get(column) else {
                    continue;
                };
                let key = item.kind;
                match counts.iter_mut().find(|(existing, _)| *existing == key) {
                    Some((_, count)) => *count += 1,
                    None => counts.push((key, 1)),
                }
            }
            counts.iter().any(|(_, count)| *count >= at_least)
        };
        let width = rows[0].len();
        if !parallel(0, rows.len()) {
            return Table::No;
        }
        for column in 1..width {
            if !parallel(column, rows.len() / 2 + 1) {
                return Table::No;
            }
        }
        if rows.len() == 2 {
            return match width == rows[1].len() {
                true => Table::Rows(width),
                false => Table::No,
            };
        }
        if rows[1..rows.len() - 1].iter().any(|row| row.len() != width)
            || width < rows[rows.len() - 1].len()
        {
            return Table::No;
        }
        Table::Rows(width)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Arrayed, Bodied, Counted, Creation, ExpressionKind, Literal, Lone, counted, creation,
        element_bounds, element_kind, lone, operation_start,
    };
    use crate::lexer::token::{Punct, TokenKind};
    use crate::parser::blocks::{BlockStatement, Executable, Statement};
    use crate::parser::compilation_unit::Item;
    use crate::parser::creators::Created;
    use crate::parser::creators::Elements;
    use crate::parser::declarations::{Body, Initializer, Member};
    use crate::parser::modifiers::{self, AnnotationArguments, Argument, ElementValue, Modifier};
    use crate::parser::operators::{Operand, Operation};
    use crate::parser::selectors::Head;
    use crate::parser::syntax::NodeKind;

    #[test]
    fn when_counted_with_each_initializer_element_then_returns_its_bounds_count_and_kind() {
        let cases = [
            ("{1, 2}", Counted::NewArray(2), ExpressionKind::NewArray),
            (
                "{{1}, {}, {,}}",
                Counted::NewArray(1),
                ExpressionKind::NewArray,
            ),
            (
                "x = y",
                Counted::Other,
                ExpressionKind::Operator(NodeKind::Assignment, TokenKind::Punct(Punct::Assign)),
            ),
            ("-1", Counted::Other, ExpressionKind::Literal(Literal::Int)),
            (
                "new int[] {3}",
                Counted::NewArray(1),
                ExpressionKind::NewArray,
            ),
        ];
        for (element, count, kind) in cases {
            let source = format!("int[][] a = {{{element}}};");
            let unit = crate::parser::parse(&source).unwrap();
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{element}");
            };
            let Member::Field(field) = member.as_ref() else {
                panic!("{element}");
            };
            let Some((_, Initializer::Array(initializer))) = &field.declarators.first.initializer
            else {
                panic!("{element}");
            };
            let Elements::Listed { first, .. } = &initializer.elements else {
                panic!("{element}");
            };
            let arrayed = Arrayed::from(first.as_ref());

            let (start, end) = element_bounds(arrayed);

            assert_eq!(&source[start.start..end.end], element);
            assert!(counted(arrayed) == count, "{element}");
            assert!(element_kind(&source, arrayed) == kind, "{element}");
        }
    }

    #[test]
    fn when_counted_with_each_element_value_then_returns_its_bounds_count_and_kind() {
        let other = ExpressionKind::Other;
        let cases = [
            ("@B", Counted::Other, other(NodeKind::Annotation)),
            ("@B.C(1)", Counted::Other, other(NodeKind::Annotation)),
            (
                "{1, {2, 3}}",
                Counted::NewArray(3),
                ExpressionKind::NewArray,
            ),
            ("{}", Counted::NewArray(0), ExpressionKind::NewArray),
            ("{,}", Counted::NewArray(0), ExpressionKind::NewArray),
            ("a ? b : c", Counted::Other, other(NodeKind::Conditional)),
            ("a", Counted::Other, ExpressionKind::Identifier),
            ("new B()", Counted::Other, other(NodeKind::NewClass)),
            ("new int[2]", Counted::NewArray(1), ExpressionKind::NewArray),
            (
                "new int[2].length",
                Counted::Other,
                ExpressionKind::MemberSelect,
            ),
        ];
        for (element, count, kind) in cases {
            let source = format!("@A({{{element}}}) int a;");
            let unit = crate::parser::parse(&source).unwrap();
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{element}");
            };
            let Member::Field(field) = member.as_ref() else {
                panic!("{element}");
            };
            let [Modifier::Annotation(annotation)] = field.modifiers.modifiers.as_slice() else {
                panic!("{element}");
            };
            let AnnotationArguments::Closed(arguments) = &annotation.arguments else {
                panic!("{element}");
            };
            let Some((Argument::Value(ElementValue::Array { elements, .. }), _)) =
                &arguments.listed
            else {
                panic!("{element}");
            };
            let modifiers::Elements::Values { first, .. } = elements else {
                panic!("{element}");
            };
            let arrayed = Arrayed::Value(first);

            let (start, end) = element_bounds(arrayed);

            assert_eq!(&source[start.start..end.end], element);
            assert!(counted(arrayed) == count, "{element}");
            assert!(element_kind(&source, arrayed) == kind, "{element}");
        }
    }

    #[test]
    fn when_creation_with_each_annotation_value_then_returns_the_array_created_by_the_whole_value()
    {
        let cases = [
            ("new int[] {1, 2}", Ok(("new", 1, "{1, 2}"))),
            ("new B[][] {{}, {1}}", Ok(("new", 2, "{{}, {1}}"))),
            ("new int[2]", Err("sized")),
            ("new B()", Err("other")),
            ("new int[] {1}.length", Err("other")),
            ("new int[] {1}[0]", Err("other")),
            ("(new int[] {1})", Err("other")),
            ("(int[]) new int[] {1}", Err("other")),
            ("new int[] {1} ? a : b", Err("other")),
            ("new int[] {1} + a", Err("other")),
            ("1", Err("other")),
            ("a", Err("other")),
        ];
        for (value, expected) in cases {
            let source = format!("@A({value}) int a;");
            let unit = crate::parser::parse(&source).unwrap();
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{value}");
            };
            let Member::Field(field) = member.as_ref() else {
                panic!("{value}");
            };
            let [Modifier::Annotation(annotation)] = field.modifiers.modifiers.as_slice() else {
                panic!("{value}");
            };
            let AnnotationArguments::Closed(arguments) = &annotation.arguments else {
                panic!("{value}");
            };
            let Some((Argument::Value(ElementValue::Expression(conditioned)), _)) =
                &arguments.listed
            else {
                panic!("{value}");
            };

            let created = match creation(conditioned) {
                Creation::Initialized {
                    new,
                    base: _,
                    dimensions: (_, more),
                    initializer,
                } => Ok((
                    &source[new.token.start..new.token.end],
                    1 + more.len(),
                    &source[initializer.open.token.start..initializer.close.token.end],
                )),
                Creation::Sized => Err("sized"),
                Creation::Other => Err("other"),
            };

            assert_eq!(created, expected, "{value}");
        }
    }

    #[test]
    fn when_lone_with_each_argument_list_then_returns_its_only_lambda_and_body() {
        let cases = [
            ("Object o = new B(x);", "other"),
            ("Object o = new B(() -> {}.f());", "other"),
            ("Object o = new B(() -> {});", "block"),
            ("Object o = new B(x -> x);", "expression"),
        ];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).unwrap();
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{source}");
            };
            let Member::Field(field) = member.as_ref() else {
                panic!("{source}");
            };
            let Some((_, Initializer::Expression(assigned))) = &field.declarators.first.initializer
            else {
                panic!("{source}");
            };
            let Operation::Operand(Operand::Headed(head, _)) = &assigned.target.condition else {
                panic!("{source}");
            };
            let Head::Created(creator) = head.as_ref() else {
                panic!("{source}");
            };
            let Created::Class(instance) = &creator.created else {
                panic!("{source}");
            };
            let read = match lone(&instance.call) {
                Lone::Lambda(_, Bodied::Block) => "block",
                Lone::Lambda(_, Bodied::Expression) => "expression",
                Lone::Other => "other",
            };

            assert_eq!(read, expected, "{source}");
        }
    }

    #[test]
    fn when_element_kind_with_each_argument_then_returns_its_start_kind_and_count() {
        let other = ExpressionKind::Other;
        let cases = [
            (
                "x = @A a::m;",
                "a::m",
                other(NodeKind::MethodReference),
                Counted::Other,
            ),
            (
                "a.@A b.c();",
                "a.@A",
                other(NodeKind::MethodCall),
                Counted::Other,
            ),
            (
                "x = (int) a;",
                "(int)",
                other(NodeKind::Cast),
                Counted::Other,
            ),
            (
                "x = y -> y;",
                "y ->",
                other(NodeKind::Lambda),
                Counted::Other,
            ),
            (
                "x = (y) -> y;",
                "(y)",
                other(NodeKind::Lambda),
                Counted::Other,
            ),
            (
                "x = (int y) -> y;",
                "(int y)",
                other(NodeKind::Lambda),
                Counted::Other,
            ),
            (
                "x = int.class;",
                "int.",
                ExpressionKind::MemberSelect,
                Counted::Other,
            ),
            (
                "x = void.class;",
                "void.",
                ExpressionKind::MemberSelect,
                Counted::Other,
            ),
            (
                "x = A[].class;",
                "A[]",
                ExpressionKind::MemberSelect,
                Counted::Other,
            ),
            (
                "x = A.class;",
                "A.",
                ExpressionKind::MemberSelect,
                Counted::Other,
            ),
            ("x = a;", "a;", ExpressionKind::Identifier, Counted::Other),
            (
                "x = a.b;",
                "a.b",
                ExpressionKind::MemberSelect,
                Counted::Other,
            ),
            (
                "x = a.b();",
                "a.b",
                other(NodeKind::MethodCall),
                Counted::Other,
            ),
            (
                "x = a.<T>f();",
                "a.",
                other(NodeKind::MethodCall),
                Counted::Other,
            ),
            (
                "x = a[0];",
                "a[",
                other(NodeKind::ArrayAccess),
                Counted::Other,
            ),
            (
                "x = a.B.this;",
                "a.B",
                ExpressionKind::MemberSelect,
                Counted::Other,
            ),
            (
                "x = a.B.super.f();",
                "a.B",
                other(NodeKind::MethodCall),
                Counted::Other,
            ),
            (
                "x = a.B.super::f;",
                "a.B",
                other(NodeKind::MethodReference),
                Counted::Other,
            ),
            (
                "x = a.new B();",
                "a.new",
                other(NodeKind::NewClass),
                Counted::Other,
            ),
            (
                "x = a.b::c;",
                "a.b",
                other(NodeKind::MethodReference),
                Counted::Other,
            ),
            (
                "x = A<B>::m;",
                "A<B>",
                other(NodeKind::MethodReference),
                Counted::Other,
            ),
            (
                "x = A[]::new;",
                "A[]",
                other(NodeKind::MethodReference),
                Counted::Other,
            ),
            (
                "x = int[]::new;",
                "int[]",
                other(NodeKind::MethodReference),
                Counted::Other,
            ),
            (
                "x = (a);",
                "(a)",
                other(NodeKind::Parenthesized),
                Counted::Other,
            ),
            (
                "x = (a).b;",
                "(a).b",
                ExpressionKind::MemberSelect,
                Counted::Other,
            ),
            (
                "x = 1;",
                "1;",
                ExpressionKind::Literal(Literal::Int),
                Counted::Other,
            ),
            (
                "x = 1L;",
                "1L",
                ExpressionKind::Literal(Literal::Long),
                Counted::Other,
            ),
            (
                "x = -1;",
                "-1",
                ExpressionKind::Literal(Literal::Int),
                Counted::Other,
            ),
            (
                "x = 1.0f;",
                "1.0f",
                ExpressionKind::Literal(Literal::Float),
                Counted::Other,
            ),
            (
                "x = 1.0;",
                "1.0",
                ExpressionKind::Literal(Literal::Double),
                Counted::Other,
            ),
            (
                "x = true;",
                "true",
                ExpressionKind::Literal(Literal::Boolean),
                Counted::Other,
            ),
            (
                "x = 'c';",
                "'c'",
                ExpressionKind::Literal(Literal::Char),
                Counted::Other,
            ),
            (
                "x = \"s\";",
                "\"s\"",
                ExpressionKind::Literal(Literal::String),
                Counted::Other,
            ),
            (
                "x = null;",
                "null",
                ExpressionKind::Literal(Literal::Null),
                Counted::Other,
            ),
            (
                "x = this;",
                "this",
                ExpressionKind::Identifier,
                Counted::Other,
            ),
            (
                "this(y);",
                "this(",
                other(NodeKind::MethodCall),
                Counted::Other,
            ),
            (
                "<T>this(y);",
                "<T>",
                other(NodeKind::MethodCall),
                Counted::Other,
            ),
            (
                "super(y);",
                "super(",
                other(NodeKind::MethodCall),
                Counted::Other,
            ),
            (
                "x = super.f;",
                "super.f",
                ExpressionKind::MemberSelect,
                Counted::Other,
            ),
            (
                "x = super.f();",
                "super.f",
                other(NodeKind::MethodCall),
                Counted::Other,
            ),
            (
                "x = super::f;",
                "super::",
                other(NodeKind::MethodReference),
                Counted::Other,
            ),
            (
                "x = new B();",
                "new B",
                other(NodeKind::NewClass),
                Counted::Other,
            ),
            (
                "x = new int[1];",
                "new int",
                ExpressionKind::NewArray,
                Counted::NewArray(1),
            ),
            (
                "x = new int[] {1, 2};",
                "new int",
                ExpressionKind::NewArray,
                Counted::NewArray(2),
            ),
            (
                "x = new int[][] {{1, 2}, {}, {3}};",
                "new int",
                ExpressionKind::NewArray,
                Counted::NewArray(3),
            ),
            (
                "x = new int[] {};",
                "new int",
                ExpressionKind::NewArray,
                Counted::NewArray(0),
            ),
            (
                "x = new int[] {,};",
                "new int",
                ExpressionKind::NewArray,
                Counted::NewArray(0),
            ),
            (
                "x = new int[] {1, 2}.length;",
                "new int",
                ExpressionKind::MemberSelect,
                Counted::Other,
            ),
            (
                "x = switch (a) { default -> 1; };",
                "switch",
                other(NodeKind::SwitchExpr),
                Counted::Other,
            ),
            ("x = -a;", "-a", ExpressionKind::Identifier, Counted::Other),
            (
                "x = a++;",
                "a++",
                ExpressionKind::Identifier,
                Counted::Other,
            ),
            (
                "x = - -a;",
                "- -a",
                ExpressionKind::Operator(NodeKind::Unary, TokenKind::Punct(Punct::Minus)),
                Counted::Other,
            ),
            (
                "x = -a++;",
                "-a++",
                ExpressionKind::Operator(NodeKind::Postfix, TokenKind::Punct(Punct::PlusPlus)),
                Counted::Other,
            ),
            (
                "x = a + b;",
                "a + b",
                ExpressionKind::Operator(NodeKind::Binary, TokenKind::Punct(Punct::Plus)),
                Counted::Other,
            ),
            (
                "x = y += 1;",
                "y +=",
                ExpressionKind::Operator(NodeKind::Assignment, TokenKind::Punct(Punct::PlusEq)),
                Counted::Other,
            ),
            (
                "x = a instanceof B;",
                "a instanceof",
                other(NodeKind::InstanceOf),
                Counted::Other,
            ),
            (
                "x = a ? b : c;",
                "a ?",
                other(NodeKind::Conditional),
                Counted::Other,
            ),
            (
                "x = f()[0];",
                "f()",
                other(NodeKind::ArrayAccess),
                Counted::Other,
            ),
            (
                "x = f().super();",
                "f()",
                other(NodeKind::MethodCall),
                Counted::Other,
            ),
            (
                "x = f().new B();",
                "f()",
                other(NodeKind::NewClass),
                Counted::Other,
            ),
            (
                "x = f().g;",
                "f()",
                ExpressionKind::MemberSelect,
                Counted::Other,
            ),
            (
                "x = f().g();",
                "f()",
                other(NodeKind::MethodCall),
                Counted::Other,
            ),
        ];
        for (statement, start, kind, length) in cases {
            let source = format!("void m() {{ {statement} }}");
            let unit = crate::parser::parse(&source).unwrap();
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{statement}");
            };
            let Member::Method(method) = member.as_ref() else {
                panic!("{statement}");
            };
            let Body::Block(block) = &method.body else {
                panic!("{statement}");
            };
            let [
                BlockStatement::Read(Statement::Executable(Executable::Expression {
                    expression,
                    ..
                })),
            ] = block.statements.as_slice()
            else {
                panic!("{statement}");
            };
            let argument = match &expression.0.value {
                Some((_, value)) => value.as_ref(),
                None => expression.0.as_ref(),
            };

            let started = operation_start(&argument.target.condition);

            assert!(source[started.start..].starts_with(start), "{statement}");
            assert!(
                element_kind(&source, Arrayed::Expression(argument)) == kind,
                "{statement}"
            );
            assert!(
                counted(Arrayed::Expression(argument)) == length,
                "{statement}"
            );
        }
    }
}
