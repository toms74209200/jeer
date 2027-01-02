use crate::lexer::token::{Keyword, Punct, TokenKind};
use crate::lexer::unicode_escapes::Translated;
use crate::parser::annotated::{
    AnnotatedName, AnnotatedReference, Qualifier, Selected as Qualifying, Unreferenced,
};
use crate::parser::continued::{
    self, Conditioning, Continued, Enclosing, Infix, Operated, Term, Ternary,
};
use crate::parser::creators::{
    ArrayInitializer, Created, Creator, Elements as ArrayElements, Inner, Instance,
};
use crate::parser::declarations::{DimensionsOrQualifier, Initializer};
use crate::parser::grammar::Lexeme;
use crate::parser::instanceof::{Bracketed, Referenced, Selected, Target, TestedType, TypeRest};
use crate::parser::lambdas::{Body, Enclosed, Explicit, Implicit, Kind, Lambda, Parameters};
use crate::parser::literals::{Constant, Integral, Negated, Value};
use crate::parser::modifiers::{
    Annotation, Argued, Argument, Arguments, ElementValue, Elements, Modifier, Modifiers,
};
use crate::parser::names::{self, Arrayed, BasicTerm, Generic, Read, Typed};
use crate::parser::operators::{
    Assigned, Branches, Conditioned, INSTANCEOF_PRECEDENCE, Operand, Operating, Operation, Stepped,
    resolve,
};
use crate::parser::patterns::{Components, Pattern};
use crate::parser::recovered::{Applied, Looped, Named, Recovered, Selector, Supered, Tail};
use crate::parser::selectors::{
    Call, Dotted, End, Head, Index, Invoked, Qualident, Qualified, Reference, Rest, Segment,
    Select, SuperSuffix,
};
use crate::parser::spelling;
use crate::parser::types::{
    Argument as TypeArgument, ArgumentType, Base, BaseKind, ClassType, CreatorArguments, Dimension,
    Member, NameKind, Type, TypeArguments, TypeName, TypeOrVoid,
};

mod floating;

const NO_PREC: u8 = 0;
const ASSIGN_PREC: u8 = 1;
const ASSIGNOP_PREC: u8 = 2;

pub(crate) struct Printing<'a>(pub(crate) &'a Annotation, pub(crate) &'a Translated);

impl std::fmt::Display for Printing<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Printing(annotation, decoded) = self;
        f.write_str(&self::annotation(annotation, decoded))
    }
}

pub(crate) struct Tree<'a>(pub(crate) &'a TestedType, pub(crate) &'a Translated);

impl From<Tree<'_>> for String {
    fn from(Tree(ty, decoded): Tree<'_>) -> Self {
        tested_type(ty, decoded)
    }
}

pub(super) struct Tailed<'a>(
    pub(super) String,
    pub(super) &'a Tail,
    pub(super) &'a Translated,
);

impl From<Tailed<'_>> for String {
    fn from(Tailed(printed, tail, decoded): Tailed<'_>) -> Self {
        let printed = tail
            .selectors
            .iter()
            .fold(printed, |printed, selector| match selector {
                Selector::Parsed(rest) => selected(printed, std::slice::from_ref(rest), decoded),
                Selector::Recovered(Recovered::Select(named, called)) => {
                    let name = self::named(named, decoded);
                    match called {
                        Applied::Field => format!("{printed}.{name}"),
                        Applied::Called(arguments, call) => applied(
                            format!("{printed}.{}{name}", explicit(arguments.as_ref(), decoded)),
                            call,
                            recovered,
                            decoded,
                        ),
                        Applied::Uncalled(arguments) => {
                            format!("{printed}.{}{name}()", explicit(Some(arguments), decoded))
                        }
                    }
                }
                Selector::Recovered(Recovered::Super(arguments)) => {
                    format!("{printed}.{}super()", explicit(arguments.as_ref(), decoded))
                }
                Selector::Recovered(Recovered::Index(index)) => {
                    format!("{printed}[{}]", recovered(index, NO_PREC, decoded))
                }
            });
        tail.postfixes.iter().fold(printed, |printed, operator| {
            printed + &decoded.decoded(operator.token.start, operator.token.end)
        })
    }
}

pub(super) struct Continuing<'a>(
    pub(super) String,
    pub(super) &'a Continued,
    pub(super) &'a Translated,
);

impl From<Continuing<'_>> for String {
    fn from(Continuing(printed, continued, decoded): Continuing<'_>) -> Self {
        valued(
            infix(printed, &continued.infix, decoded),
            continued.value.as_ref(),
            NO_PREC,
            decoded,
        )
    }
}

fn term(term: &Term, decoded: &Translated) -> String {
    match term {
        Term::Read(read) => operand(read, decoded),
        Term::Prefixed(operator, read) => format!(
            "{}{}",
            decoded.decoded(operator.token.start, operator.token.end),
            self::term(read, decoded)
        ),
        Term::Logged(tail) => String::from(Tailed("(ERROR)".to_owned(), tail, decoded)),
        Term::Qualified(qualified, tail) => {
            let name = spelling::name(
                qualified.name.token.start,
                qualified.name.token.end,
                decoded,
            );
            let printed = match qualified.segments.split_last() {
                None => name,
                Some((last, segments)) => format!(
                    "{}.{}{}",
                    segments.iter().fold(name, |printed, segment| format!(
                        "{printed}.{}",
                        named(segment, decoded)
                    )),
                    match &qualified.looped {
                        Looped::Called(arguments, _) => explicit(arguments.as_ref(), decoded),
                        Looped::Open | Looped::Super(_) => String::new(),
                    },
                    named(last, decoded)
                ),
            };
            let printed = match &qualified.looped {
                Looped::Open => printed,
                Looped::Called(_, call) => applied(printed, call, recovered, decoded),
                Looped::Super(Supered::Called(call)) => {
                    applied(format!("{printed}.super"), call, recovered, decoded)
                }
                Looped::Super(Supered::Selected(suffix, None)) => {
                    format!("{printed}.super.{}", named(suffix, decoded))
                }
                Looped::Super(Supered::Selected(suffix, Some(call))) => applied(
                    format!("{printed}.super.{}", named(suffix, decoded)),
                    call,
                    recovered,
                    decoded,
                ),
            };
            String::from(Tailed(printed, tail, decoded))
        }
        Term::Parenthesized(expression, tail) => String::from(Tailed(
            format!("({})", recovered(expression, NO_PREC, decoded)),
            tail,
            decoded,
        )),
        Term::Erroneous => "(ERROR)".to_owned(),
    }
}

fn named(named: &Named, decoded: &Translated) -> String {
    match named {
        Named::Erroneous => "<error>".to_owned(),
        Named::Spelled(name) => spelling::name(name.token.start, name.token.end, decoded),
    }
}

enum Ranked<'a> {
    Operand(String),
    Binary(Box<Ranked<'a>>, (Lexeme, u8), Box<Ranked<'a>>),
    TypeTest(Box<Ranked<'a>>, &'a Target),
}

impl<'a> Operating for Ranked<'a> {
    type Operand = String;
    type Target = &'a Target;
    fn operand(printed: String) -> Self {
        Ranked::Operand(printed)
    }
    fn binary(left: Self, operator: (Lexeme, u8), right: Self) -> Self {
        Ranked::Binary(Box::new(left), operator, Box::new(right))
    }
    fn tested(left: Self, _: Lexeme, tested: &'a Target) -> Self {
        Ranked::TypeTest(Box::new(left), tested)
    }
}

fn ranked(ranked: Ranked<'_>, context: u8, decoded: &Translated) -> String {
    let (printed, own) = match ranked {
        Ranked::Operand(printed) => return printed,
        Ranked::Binary(left, (operator, level), right) => (
            format!(
                "{} {} {}",
                self::ranked(*left, level, decoded),
                decoded.decoded(operator.token.start, operator.token.end),
                self::ranked(*right, level + 1, decoded)
            ),
            level,
        ),
        Ranked::TypeTest(left, tested) => (
            format!(
                "{} instanceof {}",
                self::ranked(*left, INSTANCEOF_PRECEDENCE, decoded),
                target(tested, decoded)
            ),
            INSTANCEOF_PRECEDENCE,
        ),
    };
    match own < context {
        true => format!("({printed})"),
        false => printed,
    }
}

fn infix(printed: String, infix: &Infix, decoded: &Translated) -> String {
    let steps = infix
        .steps
        .iter()
        .map(|step| match step {
            Stepped::Binary(operator, read) => Stepped::Binary(*operator, term(read, decoded)),
            Stepped::TypeTest(keyword, tested) => Stepped::TypeTest(*keyword, tested),
        })
        .collect::<Vec<_>>();
    let printed = ranked(resolve(Ranked::Operand(printed), steps), NO_PREC, decoded);
    match &infix.branches {
        None => printed,
        Some(continued::Branches { then, otherwise }) => format!(
            "{printed} ? {} : {}",
            recovered(then, NO_PREC, decoded),
            self::infix(term(&otherwise.head, decoded), &otherwise.infix, decoded)
        ),
    }
}

fn recovered(expression: &continued::Expression, context: u8, decoded: &Translated) -> String {
    let Ternary { head, infix } = &expression.target;
    valued(
        self::infix(term(head, decoded), infix, decoded),
        expression.value.as_ref(),
        context,
        decoded,
    )
}

fn valued(
    printed: String,
    value: Option<&(Lexeme, Box<continued::Expression>)>,
    context: u8,
    decoded: &Translated,
) -> String {
    match value {
        None => printed,
        Some((operator, value)) => {
            let own = match operator.token.kind {
                TokenKind::Punct(Punct::Assign) => ASSIGN_PREC,
                _ => ASSIGNOP_PREC,
            };
            let printed = format!(
                "{printed} {} {}",
                decoded.decoded(operator.token.start, operator.token.end),
                recovered(value, own, decoded)
            );
            match own < context {
                true => format!("({printed})"),
                false => printed,
            }
        }
    }
}

fn annotation(annotation: &Annotation, decoded: &Translated) -> String {
    let annotation_type = std::iter::once(&annotation.name.first)
        .chain(annotation.name.rest.iter().map(|(_, id)| id))
        .map(|id| spelling::name(id.token.start, id.token.end, decoded))
        .collect::<Vec<String>>()
        .join(".");
    match Argued::from(annotation) {
        Argued::Bare | Argued::Unclosed(_) | Argued::Closed(Arguments { listed: None, .. }) => {
            format!("@{annotation_type}")
        }
        Argued::Closed(Arguments {
            listed: Some((first, rest)),
            ..
        }) => format!(
            "@{annotation_type}({})",
            std::iter::once(first)
                .chain(rest.iter().map(|(_, argument)| argument))
                .map(|argument| match argument {
                    Argument::Pair { name, value, .. } => format!(
                        "{} = {}",
                        spelling::name(name.token.start, name.token.end, decoded),
                        element_value(value, decoded)
                    ),
                    Argument::Value(value) => element_value(value, decoded),
                })
                .collect::<Vec<String>>()
                .join(", ")
        ),
    }
}

fn element_value(value: &ElementValue, decoded: &Translated) -> String {
    match value {
        ElementValue::Annotation(nested) => annotation(nested, decoded),
        ElementValue::Array {
            elements: Elements::Empty | Elements::Comma(_),
            ..
        } => "{}".to_owned(),
        ElementValue::Array {
            elements: Elements::Values { first, rest, .. },
            ..
        } => format!(
            "{{{}}}",
            std::iter::once(first.as_ref())
                .chain(rest.iter().map(|(_, value)| value))
                .map(|value| element_value(value, decoded))
                .collect::<Vec<String>>()
                .join(", ")
        ),
        ElementValue::Expression(conditioned) => expression(conditioned, decoded),
    }
}

fn expression(conditioned: &Conditioned, decoded: &Translated) -> String {
    match conditioned {
        Conditioned {
            condition,
            branches: None,
        } => ranked(operation(condition, decoded), NO_PREC, decoded),
        Conditioned {
            condition,
            branches: Some(Branches {
                then, otherwise, ..
            }),
        } => format!(
            "{} ? {} : {}",
            ranked(operation(condition, decoded), NO_PREC, decoded),
            assigned(then, NO_PREC, decoded),
            expression(otherwise, decoded)
        ),
    }
}

fn assigned(assigned: &Assigned, context: u8, decoded: &Translated) -> String {
    match assigned {
        Assigned {
            target,
            value: None,
        } => expression(target, decoded),
        Assigned {
            target,
            value: Some((operator, value)),
        } => {
            let own = match operator.token.kind {
                TokenKind::Punct(Punct::Assign) => ASSIGN_PREC,
                _ => ASSIGNOP_PREC,
            };
            let printed = format!(
                "{} {} {}",
                expression(target, decoded),
                decoded.decoded(operator.token.start, operator.token.end),
                self::assigned(value, own, decoded)
            );
            match own < context {
                true => format!("({printed})"),
                false => printed,
            }
        }
    }
}

fn operation<'a>(operation: &'a Operation, decoded: &Translated) -> Ranked<'a> {
    match operation {
        Operation::Operand(read) => Ranked::Operand(operand(read, decoded)),
        Operation::Binary(left, operator, level, right) => Ranked::binary(
            self::operation(left, decoded),
            (*operator, *level),
            self::operation(right, decoded),
        ),
        Operation::TypeTest(operand, keyword, target) => {
            Ranked::tested(self::operation(operand, decoded), *keyword, target)
        }
    }
}

fn target(target: &Target, decoded: &Translated) -> String {
    match target {
        Target::Type(test) => match &test.ty {
            TestedType::Type {
                ty,
                arguments,
                rest,
                referenced: None,
            } if !test.modifiers.modifiers.is_empty()
                && (arguments.is_some() || !rest.selected.is_empty()) =>
            {
                let annotations = modified(&test.modifiers, " ", decoded);
                let Type { base, dimensions } = ty.as_ref();
                let annotated = match dimensions.as_slice() {
                    [first, others @ ..] if first.annotations.is_empty() => format!(
                        "{} {annotations}[]{}",
                        typed(
                            &Type {
                                base: base.clone(),
                                dimensions: Vec::new(),
                            },
                            decoded
                        ),
                        bracketed(others, decoded)
                    ),
                    _ => format!("{annotations}{}", typed(ty.as_ref(), decoded)),
                };
                type_rest(
                    argued(annotated, arguments.as_deref(), decoded),
                    rest,
                    decoded,
                )
            }
            ty => format!(
                "{}{}",
                modified(&test.modifiers, " ", decoded),
                tested_type(ty, decoded)
            ),
        },
        Target::Binding(test, name) => format!(
            "{}{} {}",
            modified(&test.modifiers, "\n", decoded),
            tested_type(&test.ty, decoded),
            spelling::name(name.token.start, name.token.end, decoded)
        ),
        Target::Record(test, components) => format!(
            "{}{}",
            tested_type(&test.ty, decoded),
            deconstructed(components, decoded)
        ),
    }
}

fn tested_type(ty: &TestedType, decoded: &Translated) -> String {
    match ty {
        TestedType::Void(void) => cast_type(void.as_ref(), decoded),
        TestedType::Type {
            ty,
            arguments,
            rest,
            referenced,
        } => {
            let printed = type_rest(
                argued(typed(ty.as_ref(), decoded), arguments.as_deref(), decoded),
                rest,
                decoded,
            );
            match referenced {
                None => printed,
                Some(Referenced {
                    rest,
                    postfixes,
                    continued,
                }) => {
                    let printed = postfixes.iter().fold(
                        selected(printed, rest, decoded),
                        |printed, operator| {
                            printed + &decoded.decoded(operator.token.start, operator.token.end)
                        },
                    );
                    match continued.as_deref() {
                        None => printed,
                        Some(operated) => {
                            let (enclosings, branches, value): (Vec<&Enclosing>, _, _) =
                                match operated {
                                    Operated::Conditioned(
                                        Conditioning::Stepped(innermost, enclosings, forks),
                                        value,
                                    ) => (
                                        std::iter::once(innermost).chain(enclosings).collect(),
                                        forks.as_ref(),
                                        value.as_ref(),
                                    ),
                                    Operated::Conditioned(Conditioning::Branched(forks), value) => {
                                        (Vec::new(), Some(forks), value.as_ref())
                                    }
                                    Operated::Assigned(value) => (Vec::new(), None, Some(value)),
                                };
                            let printed =
                                enclosings.iter().fold(
                                    printed,
                                    |printed, enclosing| match enclosing {
                                        Enclosing::Binary(operator, right) => format!(
                                            "{printed} {} {}",
                                            decoded
                                                .decoded(operator.token.start, operator.token.end),
                                            ranked(operation(right, decoded), NO_PREC, decoded)
                                        ),
                                        Enclosing::TypeTest(_, tested) => format!(
                                            "{printed} instanceof {}",
                                            target(tested, decoded)
                                        ),
                                    },
                                );
                            let printed = match branches {
                                None => printed,
                                Some(Branches {
                                    then, otherwise, ..
                                }) => format!(
                                    "{printed} ? {} : {}",
                                    assigned(then, NO_PREC, decoded),
                                    expression(otherwise, decoded)
                                ),
                            };
                            match value {
                                None => printed,
                                Some((operator, value)) => format!(
                                    "{printed} {} {}",
                                    decoded.decoded(operator.token.start, operator.token.end),
                                    assigned(
                                        value,
                                        match operator.token.kind {
                                            TokenKind::Punct(Punct::Assign) => ASSIGN_PREC,
                                            _ => ASSIGNOP_PREC,
                                        },
                                        decoded
                                    )
                                ),
                            }
                        }
                    }
                }
            }
        }
    }
}

fn modified(modifiers: &Modifiers, separator: &str, decoded: &Translated) -> String {
    let (annotations, flags) = modifiers.modifiers.iter().fold(
        (String::new(), String::new()),
        |(annotations, flags), modifier| match modifier {
            Modifier::Annotation(annotation) => (
                format!(
                    "{annotations}{}{separator}",
                    self::annotation(annotation, decoded)
                ),
                flags,
            ),
            Modifier::Keyword(keyword) => (
                annotations,
                format!(
                    "{flags}{} ",
                    spelling::name(keyword.token.start, keyword.token.end, decoded)
                ),
            ),
        },
    );
    annotations + &flags
}

fn deconstructed(components: &Components, decoded: &Translated) -> String {
    match &components.listed {
        None => "()".to_owned(),
        Some((first, rest)) => format!(
            "({})",
            std::iter::once(first)
                .chain(rest.iter().map(|(_, pattern)| pattern))
                .map(|pattern| self::pattern(pattern, decoded))
                .collect::<Vec<String>>()
                .join(", ")
        ),
    }
}

fn pattern(pattern: &Pattern, decoded: &Translated) -> String {
    let declared = |ty: &TypeOrVoid| match ty {
        TypeOrVoid::Type(Type {
            base:
                Base {
                    kind:
                        BaseKind::Class(ClassType {
                            name:
                                TypeName {
                                    kind: NameKind::Var,
                                    ..
                                },
                            ..
                        }),
                    ..
                },
            ..
        }) => "/*missing*/".to_owned(),
        ty => cast_type(ty, decoded),
    };
    match pattern {
        Pattern::Any { underscore } => {
            spelling::name(underscore.token.start, underscore.token.end, decoded)
        }
        Pattern::Binding {
            modifiers,
            ty,
            rest,
            name,
        } => format!(
            "{}{} {}",
            modified(modifiers, "\n", decoded),
            type_rest(declared(ty), rest, decoded),
            spelling::name(name.token.start, name.token.end, decoded)
        ),
        Pattern::Record {
            modifiers: _,
            ty,
            rest,
            components,
        } => format!(
            "{}{}",
            type_rest(declared(ty), rest, decoded),
            deconstructed(components, decoded)
        ),
    }
}

fn fielded(name: &Lexeme, fields: &[(Lexeme, Lexeme)], decoded: &Translated) -> String {
    let name = spelling::name(name.token.start, name.token.end, decoded);
    fields.iter().fold(name, |printed, (_, field)| {
        format!(
            "{printed}.{}",
            spelling::name(field.token.start, field.token.end, decoded)
        )
    })
}

fn membered(
    printed: String,
    members: &[(Lexeme, (Lexeme, Option<TypeArguments>))],
    decoded: &Translated,
) -> String {
    match members {
        [] => printed,
        [(_, (name, arguments)), rest @ ..] => membered(
            argued(
                format!(
                    "{printed}.{}",
                    spelling::name(name.token.start, name.token.end, decoded)
                ),
                arguments.as_ref(),
                decoded,
            ),
            rest,
            decoded,
        ),
    }
}

fn qualident(
    printed: String,
    segments: &[(Lexeme, Segment)],
    end: Option<&End>,
    decoded: &Translated,
) -> String {
    let selected = segments
        .iter()
        .fold(printed, |printed, (_, segment)| match segment {
            Segment::Field(field) | Segment::Typed(_, field) => {
                format!(
                    "{printed}.{}",
                    spelling::name(field.token.start, field.token.end, decoded)
                )
            }
        });
    match end {
        None => selected,
        Some(End::Call(call)) => applied(selected, call, assigned, decoded),
        Some(End::Dotted(_, qualified)) => match qualified.as_ref() {
            Qualified::Invoked(Invoked {
                arguments,
                name,
                call,
            }) => applied(
                format!(
                    "{selected}.{}{}",
                    explicit(arguments.as_ref(), decoded),
                    spelling::name(name.token.start, name.token.end, decoded)
                ),
                call,
                assigned,
                decoded,
            ),
            Qualified::This(this) | Qualified::Class(this) => {
                format!(
                    "{selected}.{}",
                    spelling::name(this.token.start, this.token.end, decoded)
                )
            }
            Qualified::Created(inner) => created(selected, inner, decoded),
            Qualified::Super(keyword, suffix) => supered(
                format!(
                    "{selected}.{}",
                    spelling::name(keyword.token.start, keyword.token.end, decoded)
                ),
                suffix,
                decoded,
            ),
        },
        Some(End::Index(Index { index, .. })) => {
            format!("{selected}[{}]", assigned(index, NO_PREC, decoded))
        }
    }
}

fn head(head: &Head, decoded: &Translated) -> String {
    match head {
        Head::Literal(Constant {
            value: Value::Logged,
            ..
        }) => "(ERROR)".to_owned(),
        Head::Literal(Constant {
            value: Value::Floating(value),
            ..
        }) => floating::printed(*value),
        Head::Literal(Constant {
            value: Value::Integral(value),
            ..
        })
        | Head::Negative(_, Negated(_, value)) => match value {
            Integral::Int(value) => value.to_string(),
            Integral::Long(value) => format!("{value}L"),
        },
        Head::Literal(Constant {
            value: Value::Other(literal),
            ..
        }) => match literal.token.kind {
            TokenKind::True => "true".to_owned(),
            TokenKind::False => "false".to_owned(),
            TokenKind::Null => "null".to_owned(),
            TokenKind::CharLiteral => format!("'{}'", quoted(literal, decoded)),
            _ => format!("\"{}\"", quoted(literal, decoded)),
        },
        Head::This(this, None) => spelling::name(this.token.start, this.token.end, decoded),
        Head::This(this, Some(call)) => applied(
            spelling::name(this.token.start, this.token.end, decoded),
            call,
            assigned,
            decoded,
        ),
        Head::Super(keyword, suffix) => supered(
            spelling::name(keyword.token.start, keyword.token.end, decoded),
            suffix,
            decoded,
        ),
        Head::Created(creator) => creation(creator, decoded),
        Head::Switch(switch) => format!(
            "switch ({}) {{\n",
            assigned(&switch.selector.expression, NO_PREC, decoded)
        ),
        Head::Invocation {
            arguments,
            keyword,
            call,
        } => applied(
            format!(
                "{}{}",
                explicit(Some(arguments), decoded),
                spelling::name(keyword.token.start, keyword.token.end, decoded)
            ),
            call,
            assigned,
            decoded,
        ),
    }
}

fn lambda(lambda: &Lambda, decoded: &Translated) -> String {
    let Lambda {
        parameters, body, ..
    } = lambda;
    let named = |name: &Option<Lexeme>| match name {
        None => "<error>".to_owned(),
        Some(name) => match name.token.kind {
            TokenKind::Keyword(Keyword::Underscore) => String::new(),
            _ => spelling::name(name.token.start, name.token.end, decoded),
        },
    };
    let parameters = match parameters {
        Parameters::Single(name) => named(&Some(*name)),
        Parameters::Implicit(Enclosed {
            listed: (first, others),
            ..
        }) => std::iter::once(first)
            .chain(others.iter().map(|(_, parameter)| parameter))
            .map(|Implicit { name, .. }| named(name))
            .collect::<Vec<String>>()
            .join(","),
        Parameters::Explicit(declarations) => match Option::from(declarations.as_ref()) {
            None => String::new(),
            Some((Kind::Var, (first, others))) => std::iter::once(first)
                .chain(others.iter().map(|(_, parameter)| parameter))
                .map(|Explicit { name, .. }| named(name))
                .collect::<Vec<String>>()
                .join(","),
            Some((Kind::Explicit | Kind::Implicit, (first, others))) => std::iter::once(first)
                .chain(others.iter().map(|(_, parameter)| parameter))
                .map(|parameter| declaration(parameter, decoded))
                .collect::<Vec<String>>()
                .join(", "),
        },
    };
    let body = match body {
        Body::Block(_) => "{\n".to_owned(),
        Body::Expression(expression) => assigned(expression, NO_PREC, decoded),
    };
    format!("({parameters})->{body}")
}

enum Placed<'a> {
    Select(String, String),
    Array(String, &'a Dimension, &'a [Dimension]),
    Other(String),
}

fn qualifier<'a>(qualifier: &'a Qualifier, decoded: &Translated) -> Placed<'a> {
    let spelled = |lexeme: &Lexeme| spelling::name(lexeme.token.start, lexeme.token.end, decoded);
    match qualifier {
        Qualifier::Names { name, fields } => match fields.split_last() {
            None => Placed::Other(spelled(name)),
            Some(((_, last), before)) => {
                Placed::Select(fielded(name, before, decoded), spelled(last))
            }
        },
        Qualifier::Super(keyword) => Placed::Other(spelled(keyword)),
        Qualifier::QualifiedSuper {
            name,
            segments,
            keyword,
            ..
        } => Placed::Select(
            qualident(spelled(name), segments, None, decoded),
            spelled(keyword),
        ),
        Qualifier::Selected(Qualifying::Lambda(lambda, rest)) => {
            rested(Placed::Other(self::lambda(lambda, decoded)), rest, decoded)
        }
        Qualifier::Selected(Qualifying::Parenthesized(parenthesized, rest)) => rested(
            Placed::Other(format!(
                "({})",
                assigned(&parenthesized.expression, NO_PREC, decoded)
            )),
            rest,
            decoded,
        ),
        Qualifier::Selected(Qualifying::Headed(head, rest)) => rested(
            match head.as_ref() {
                Head::Super(keyword, SuperSuffix::Select(_, Select::Field(name))) => {
                    Placed::Select(spelled(keyword), spelled(name))
                }
                head => Placed::Other(self::head(head, decoded)),
            },
            rest,
            decoded,
        ),
        Qualifier::Selected(Qualifying::Referenced {
            name,
            fields,
            reference,
            rest,
        }) => rested(
            Placed::Other(referenced(
                fielded(name, fields, decoded),
                reference,
                decoded,
            )),
            rest,
            decoded,
        ),
        Qualifier::Selected(Qualifying::Basic(basic)) => match basic.as_ref() {
            BasicTerm::Primitive {
                keyword,
                dimensions,
                suffix: Some(_),
                rest,
            } => rested(
                Placed::Select(
                    format!("{}{}", spelled(keyword), "[]".repeat(dimensions.len())),
                    "class".to_owned(),
                ),
                rest,
                decoded,
            ),
            BasicTerm::Primitive {
                keyword,
                dimensions,
                suffix: None,
                rest,
            } => rested(
                match dimensions.split_first() {
                    None => Placed::Other(spelled(keyword)),
                    Some((outer, inner)) => Placed::Array(spelled(keyword), outer, inner),
                },
                rest,
                decoded,
            ),
            BasicTerm::Void { keyword, rest, .. } => rested(
                Placed::Select(spelled(keyword), "class".to_owned()),
                rest,
                decoded,
            ),
        },
        Qualifier::Selected(Qualifying::Named { name, read, rest }) => rested(
            match read.as_ref() {
                Unreferenced::Typed {
                    fields,
                    typed:
                        Typed::Array(Arrayed {
                            first,
                            dimensions,
                            suffix: None,
                        }),
                } => Placed::Array(fielded(name, fields, decoded), first, dimensions),
                Unreferenced::Typed {
                    fields,
                    typed:
                        Typed::Array(Arrayed {
                            dimensions,
                            suffix: Some(_),
                            ..
                        }),
                } => Placed::Select(
                    format!(
                        "{}{}",
                        fielded(name, fields, decoded),
                        "[]".repeat(dimensions.len() + 1)
                    ),
                    "class".to_owned(),
                ),
                Unreferenced::Typed {
                    fields,
                    typed:
                        Typed::Generic(Generic {
                            arguments,
                            members,
                            dimensions,
                        }),
                } => {
                    let argued = argued(fielded(name, fields, decoded), Some(arguments), decoded);
                    match (dimensions.split_first(), members.split_last()) {
                        (Some((outer, inner)), _) => {
                            Placed::Array(membered(argued, members, decoded), outer, inner)
                        }
                        (None, Some(((_, (last, None)), before))) => {
                            Placed::Select(membered(argued, before, decoded), spelled(last))
                        }
                        (None, _) => Placed::Other(membered(argued, members, decoded)),
                    }
                }
                Unreferenced::ClassLiteral { fields, .. } => {
                    Placed::Select(fielded(name, fields, decoded), "class".to_owned())
                }
                Unreferenced::Qualified(Qualident { segments, end }) => match end {
                    Some(End::Dotted(_, qualified)) => match qualified.as_ref() {
                        Qualified::This(keyword) | Qualified::Class(keyword) => Placed::Select(
                            qualident(spelled(name), segments, None, decoded),
                            spelled(keyword),
                        ),
                        Qualified::Super(keyword, SuperSuffix::Select(_, Select::Field(field))) => {
                            Placed::Select(
                                format!(
                                    "{}.{}",
                                    qualident(spelled(name), segments, None, decoded),
                                    spelled(keyword)
                                ),
                                spelled(field),
                            )
                        }
                        _ => {
                            Placed::Other(qualident(spelled(name), segments, end.as_ref(), decoded))
                        }
                    },
                    end => Placed::Other(qualident(spelled(name), segments, end.as_ref(), decoded)),
                },
            },
            rest,
            decoded,
        ),
    }
}

fn rested<'a>(head: Placed<'a>, rest: &[Rest], decoded: &Translated) -> Placed<'a> {
    match rest.split_last() {
        None => head,
        Some((last, before)) => {
            let printed = match head {
                Placed::Select(selected, name) => format!("{selected}.{name}"),
                Placed::Array(element, outer, inner) => format!(
                    "{element}{}{}",
                    bracketed(std::slice::from_ref(outer), decoded),
                    bracketed(inner, decoded)
                ),
                Placed::Other(printed) => printed,
            };
            match last {
                Rest::Dotted(_, Dotted::Select(Select::Field(name))) => Placed::Select(
                    selected(printed, before, decoded),
                    spelling::name(name.token.start, name.token.end, decoded),
                ),
                _ => Placed::Other(selected(printed, rest, decoded)),
            }
        }
    }
}

fn operand(operand: &Operand, decoded: &Translated) -> String {
    match operand {
        Operand::Annotated(split) => {
            let AnnotatedReference {
                annotations: (first, more),
                qualifier,
                reference,
            } = split.as_ref();
            let annotations = format!(
                "{} {}",
                annotation(first, decoded),
                annotated(more, decoded)
            );
            let qualified = match self::qualifier(qualifier, decoded) {
                Placed::Select(selected, name) => format!("{selected}.{annotations}{name}"),
                Placed::Array(element, outer, inner) => match outer.annotations.as_slice() {
                    [] => format!("{element} {annotations}[]{}", bracketed(inner, decoded)),
                    _ => format!(
                        "{annotations}{element}{}{}",
                        bracketed(std::slice::from_ref(outer), decoded),
                        bracketed(inner, decoded)
                    ),
                },
                Placed::Other(printed) => annotations + &printed,
            };
            referenced(qualified, reference, decoded)
        }
        Operand::AnnotatedName(annotated) => {
            let AnnotatedName {
                name,
                class,
                qualident: Qualident { segments, end },
                rest,
            } = annotated.as_ref();
            let classed = class.iter().fold(
                spelling::name(name.token.start, name.token.end, decoded),
                |printed, (_, (annotations, name))| {
                    format!(
                        "{printed}.{}{}",
                        self::annotated(annotations, decoded),
                        spelling::name(name.token.start, name.token.end, decoded)
                    )
                },
            );
            selected(
                qualident(classed, segments, end.as_ref(), decoded),
                rest,
                decoded,
            )
        }
        Operand::Prefix(operator, read) => format!(
            "{}{}",
            decoded.decoded(operator.token.start, operator.token.end),
            self::operand(read, decoded)
        ),
        Operand::Postfix(read, operator) => format!(
            "{}{}",
            self::operand(read, decoded),
            decoded.decoded(operator.token.start, operator.token.end)
        ),
        Operand::Cast(cast) => format!(
            "({}){}",
            std::iter::once(&cast.ty)
                .chain(cast.bounds.iter().map(|(_, bound)| bound))
                .map(|ty| argument_type(ty.as_ref(), decoded))
                .collect::<Vec<String>>()
                .join(" & "),
            self::operand(&cast.operand, decoded)
        ),
        Operand::Parenthesized(parenthesized, rest) => selected(
            format!(
                "({})",
                assigned(&parenthesized.expression, NO_PREC, decoded)
            ),
            rest,
            decoded,
        ),
        Operand::Basic(basic) => match basic.as_ref() {
            BasicTerm::Primitive {
                keyword,
                dimensions,
                suffix: Some(_),
                rest,
            } => selected(
                format!(
                    "{}{}.class",
                    spelling::name(keyword.token.start, keyword.token.end, decoded),
                    "[]".repeat(dimensions.len())
                ),
                rest,
                decoded,
            ),
            BasicTerm::Void { keyword, rest, .. } => selected(
                format!(
                    "{}.class",
                    spelling::name(keyword.token.start, keyword.token.end, decoded)
                ),
                rest,
                decoded,
            ),
            BasicTerm::Primitive {
                keyword,
                dimensions,
                suffix: None,
                rest,
            } => selected(
                format!(
                    "{}{}",
                    spelling::name(keyword.token.start, keyword.token.end, decoded),
                    bracketed(dimensions, decoded)
                ),
                rest,
                decoded,
            ),
        },
        Operand::Named(named) => {
            let names::Named { name, read, rest } = named.as_ref();
            let printed = match read {
                Read::Qualified(Qualident { segments, end }) => qualident(
                    spelling::name(name.token.start, name.token.end, decoded),
                    segments,
                    end.as_ref(),
                    decoded,
                ),
                Read::ClassLiteral { fields, .. } => {
                    format!("{}.class", fielded(name, fields, decoded))
                }
                Read::Referenced { fields } => fielded(name, fields, decoded),
                Read::Typed {
                    fields,
                    typed:
                        Typed::Array(Arrayed {
                            dimensions,
                            suffix: Some(_),
                            ..
                        }),
                } => format!(
                    "{}{}.class",
                    fielded(name, fields, decoded),
                    "[]".repeat(dimensions.len() + 1)
                ),
                Read::Typed {
                    fields,
                    typed:
                        Typed::Array(Arrayed {
                            first,
                            dimensions,
                            suffix: None,
                        }),
                } => format!(
                    "{}{}{}",
                    fielded(name, fields, decoded),
                    bracketed(std::slice::from_ref(first), decoded),
                    bracketed(dimensions, decoded)
                ),
                Read::Typed {
                    fields,
                    typed:
                        Typed::Generic(Generic {
                            arguments,
                            members,
                            dimensions,
                        }),
                } => format!(
                    "{}{}",
                    membered(
                        argued(fielded(name, fields, decoded), Some(arguments), decoded),
                        members,
                        decoded
                    ),
                    bracketed(dimensions, decoded)
                ),
            };
            selected(printed, rest, decoded)
        }
        Operand::Headed(head, rest) => selected(self::head(head, decoded), rest, decoded),
        Operand::Lambda(lambda, rest) => selected(self::lambda(lambda, decoded), rest, decoded),
    }
}

fn declaration(parameter: &Explicit, decoded: &Translated) -> String {
    let Explicit {
        modifiers,
        declared,
        rest,
        varargs,
        name,
        dimensions: trailing,
    } = parameter;
    let (base, own) = match (declared, &*rest.selected) {
        (TypeOrVoid::Type(Type { base, dimensions }), []) => (
            typed(
                &Type {
                    base: base.clone(),
                    dimensions: Vec::new(),
                },
                decoded,
            ),
            dimensions.iter().collect::<Vec<&Dimension>>(),
        ),
        (ty, selected) => (
            type_rest(
                cast_type(ty, decoded),
                &TypeRest {
                    selected: selected.into(),
                    bracketed: None,
                },
                decoded,
            ),
            rest.bracketed
                .as_deref()
                .into_iter()
                .flat_map(|Bracketed { first, dimensions }| {
                    std::iter::once(first).chain(dimensions)
                })
                .collect(),
        ),
    };
    let trailing = match trailing {
        DimensionsOrQualifier::Dimensions(dimensions) => dimensions.as_slice(),
        DimensionsOrQualifier::Qualifier(_) => &[],
    };
    let levels = trailing
        .iter()
        .chain(own)
        .map(|dimension| dimension.annotations.as_slice())
        .collect::<Vec<&[Annotation]>>();
    let brackets = |levels: &[&[Annotation]]| {
        levels
            .iter()
            .map(|annotations| match annotations {
                [] => "[]".to_owned(),
                annotations => format!(" {}[]", annotated(annotations, decoded)),
            })
            .collect::<String>()
    };
    let modifiers = modified(modifiers, "\n", decoded);
    let name = match (name, varargs) {
        (None, _) => "<error>".to_owned(),
        (Some(name), Some(_)) if name.token.kind == TokenKind::Keyword(Keyword::Underscore) => {
            String::new()
        }
        (Some(name), _) => spelling::name(name.token.start, name.token.end, decoded),
    };
    match varargs {
        Some((annotations, _)) => {
            let (outer, inner) = match levels.split_first() {
                Some((outer, inner)) => (*outer, [inner, &[annotations.as_slice()]].concat()),
                None => (annotations.as_slice(), Vec::new()),
            };
            format!(
                "{modifiers}{base}{}{}... {name}",
                brackets(&inner),
                match outer {
                    [] => String::new(),
                    outer => format!(" {}", annotated(outer, decoded)),
                },
            )
        }
        None => format!("{modifiers}{base}{} {name}", brackets(&levels)),
    }
}

fn cast_type(ty: &TypeOrVoid, decoded: &Translated) -> String {
    match ty {
        TypeOrVoid::Void {
            annotations,
            keyword,
        } => format!(
            "{}{}",
            annotated(annotations, decoded),
            spelling::name(keyword.token.start, keyword.token.end, decoded)
        ),
        TypeOrVoid::Type(ty) => typed(ty, decoded),
    }
}

fn typed(ty: &Type, decoded: &Translated) -> String {
    let Type {
        base: Base { annotations, kind },
        dimensions,
    } = ty;
    format!(
        "{}{}{}",
        annotated(annotations, decoded),
        match kind {
            BaseKind::Primitive(keyword) => {
                spelling::name(keyword.token.start, keyword.token.end, decoded)
            }
            BaseKind::Class(ClassType {
                name,
                arguments,
                members,
            }) => members.iter().fold(
                argued(
                    spelling::name(name.lexeme.token.start, name.lexeme.token.end, decoded),
                    arguments.as_ref(),
                    decoded,
                ),
                |printed,
                 Member {
                     annotations,
                     name,
                     arguments,
                     ..
                 }| {
                    argued(
                        format!(
                            "{printed}.{}{}",
                            annotated(annotations, decoded),
                            spelling::name(name.token.start, name.token.end, decoded)
                        ),
                        arguments.as_ref(),
                        decoded,
                    )
                },
            ),
        },
        bracketed(dimensions, decoded)
    )
}

fn argued(printed: String, arguments: Option<&TypeArguments>, decoded: &Translated) -> String {
    match arguments {
        None => printed,
        Some(TypeArguments { first, rest, .. }) => format!(
            "{printed}<{}>",
            std::iter::once(first.as_ref())
                .chain(rest.iter().map(|(_, argument)| argument))
                .map(|argument| match argument {
                    TypeArgument::Type(ty) => argument_type(ty, decoded),
                    TypeArgument::Wildcard {
                        annotations,
                        question,
                        bound,
                    } => format!(
                        "{}{}{}",
                        annotated(annotations, decoded),
                        decoded.decoded(question.token.start, question.token.end),
                        match bound {
                            None => String::new(),
                            Some((keyword, ty)) => format!(
                                " {} {}",
                                spelling::name(keyword.token.start, keyword.token.end, decoded),
                                argument_type(ty, decoded)
                            ),
                        }
                    ),
                })
                .collect::<Vec<String>>()
                .join(", ")
        ),
    }
}

fn argument_type(ty: &ArgumentType, decoded: &Translated) -> String {
    let ArgumentType { ty, rest } = ty;
    type_rest(cast_type(ty, decoded), rest, decoded)
}

fn type_rest(printed: String, rest: &TypeRest, decoded: &Translated) -> String {
    let TypeRest {
        selected,
        bracketed,
    } = rest;
    let printed = selected.iter().fold(
        printed,
        |printed,
         Selected {
             type_annotations,
             name,
             arguments,
             ..
         }| {
            argued(
                format!(
                    "{printed}.{}{}",
                    annotated(type_annotations, decoded),
                    spelling::name(name.token.start, name.token.end, decoded)
                ),
                arguments.as_ref(),
                decoded,
            )
        },
    );
    match bracketed.as_deref() {
        None => printed,
        Some(Bracketed { first, dimensions }) => format!(
            "{printed}{}{}",
            self::bracketed(std::slice::from_ref(first), decoded),
            self::bracketed(dimensions, decoded)
        ),
    }
}

fn bracketed(dimensions: &[Dimension], decoded: &Translated) -> String {
    match dimensions {
        [] => String::new(),
        [Dimension { annotations, .. }, rest @ ..] => format!(
            "{}{}",
            match annotations.as_slice() {
                [] => "[]".to_owned(),
                annotations => format!(" {}[]", annotated(annotations, decoded)),
            },
            bracketed(rest, decoded)
        ),
    }
}

fn annotated(annotations: &[Annotation], decoded: &Translated) -> String {
    match annotations {
        [] => String::new(),
        [first, rest @ ..] => format!(
            "{} {}",
            annotation(first, decoded),
            annotated(rest, decoded)
        ),
    }
}

fn selected(printed: String, rest: &[Rest], decoded: &Translated) -> String {
    match rest {
        [] => printed,
        [Rest::Dotted(_, Dotted::Select(select)), rest @ ..] => {
            selected(chosen(printed, select, decoded), rest, decoded)
        }
        [Rest::Index(Index { index, .. }), rest @ ..] => selected(
            format!("{printed}[{}]", assigned(index, NO_PREC, decoded)),
            rest,
            decoded,
        ),
        [Rest::Dotted(_, Dotted::Created(inner)), rest @ ..] => {
            selected(created(printed, inner, decoded), rest, decoded)
        }
        [Rest::Dotted(_, Dotted::Super(keyword, call)), rest @ ..] => selected(
            applied(
                format!(
                    "{printed}.{}",
                    spelling::name(keyword.token.start, keyword.token.end, decoded)
                ),
                call,
                assigned,
                decoded,
            ),
            rest,
            decoded,
        ),
        [Rest::Reference(reference), rest @ ..] => {
            selected(referenced(printed, reference, decoded), rest, decoded)
        }
    }
}

fn chosen(printed: String, select: &Select, decoded: &Translated) -> String {
    match select {
        Select::Field(name) => format!(
            "{printed}.{}",
            spelling::name(name.token.start, name.token.end, decoded)
        ),
        Select::Invoked(Invoked {
            arguments,
            name,
            call,
        }) => applied(
            format!(
                "{printed}.{}{}",
                explicit(arguments.as_ref(), decoded),
                spelling::name(name.token.start, name.token.end, decoded)
            ),
            call,
            assigned,
            decoded,
        ),
    }
}

fn supered(printed: String, suffix: &SuperSuffix, decoded: &Translated) -> String {
    match suffix {
        SuperSuffix::Reference(reference) => referenced(printed, reference, decoded),
        SuperSuffix::Select(_, select) => chosen(printed, select, decoded),
        SuperSuffix::Call(call) => applied(printed, call, assigned, decoded),
    }
}

fn referenced(printed: String, reference: &Reference, decoded: &Translated) -> String {
    let Reference {
        arguments, name, ..
    } = reference;
    format!(
        "{printed}::{}{}",
        explicit(arguments.as_ref(), decoded),
        spelling::name(name.token.start, name.token.end, decoded)
    )
}

fn explicit(arguments: Option<&TypeArguments<ArgumentType>>, decoded: &Translated) -> String {
    match arguments {
        None => String::new(),
        Some(TypeArguments { first, rest, .. }) => format!(
            "<{}>",
            std::iter::once(first.as_ref())
                .chain(rest.iter().map(|(_, argument)| argument))
                .map(|argument| argument_type(argument, decoded))
                .collect::<Vec<String>>()
                .join(", ")
        ),
    }
}

fn created(printed: String, inner: &Inner, decoded: &Translated) -> String {
    let Inner {
        new,
        arguments,
        instance:
            Instance {
                annotations,
                class:
                    ClassType {
                        name,
                        arguments: listed,
                        ..
                    },
                call,
                body,
            },
    } = inner;
    let created = applied(
        format!(
            "{printed}.{} {}{}{}{}",
            spelling::name(new.token.start, new.token.end, decoded),
            explicit(arguments.as_ref(), decoded),
            annotated(annotations, decoded),
            spelling::name(name.lexeme.token.start, name.lexeme.token.end, decoded),
            match listed {
                None => String::new(),
                Some(CreatorArguments::Diamond { .. }) => "<>".to_owned(),
                Some(CreatorArguments::Arguments(listed)) => explicit(Some(listed), decoded),
            }
        ),
        call,
        assigned,
        decoded,
    );
    match body {
        None => created,
        Some(_) => format!("{created}{{\n"),
    }
}

fn creation(creator: &Creator, decoded: &Translated) -> String {
    let Creator {
        arguments, created, ..
    } = creator;
    match created {
        Created::Class(Instance {
            annotations,
            class,
            call,
            body,
        }) => {
            let created = applied(
                format!(
                    "new {}{}{}",
                    explicit(arguments.as_ref(), decoded),
                    annotated(annotations, decoded),
                    class_created(class, decoded)
                ),
                call,
                assigned,
                decoded,
            );
            match body {
                None => created,
                Some(_) => format!("{created}{{\n"),
            }
        }
        Created::Initialized {
            base,
            first,
            more,
            initializer,
        } => format!(
            "new {}{}{}{}",
            based(base, decoded),
            bracketed(std::slice::from_ref(first), decoded),
            bracketed(more, decoded),
            initialized(initializer, decoded)
        ),
        Created::Sized {
            base,
            first,
            more,
            empty,
        } => format!(
            "new {}{}{}",
            based(base, decoded),
            std::iter::once(first)
                .chain(more)
                .map(|sized| {
                    format!(
                        "{}[{}]",
                        match sized.annotations.as_slice() {
                            [] => String::new(),
                            annotations => format!(" {}", annotated(annotations, decoded)),
                        },
                        assigned(&sized.size, NO_PREC, decoded)
                    )
                })
                .collect::<String>(),
            bracketed(empty, decoded)
        ),
    }
}

fn based(base: &Base<CreatorArguments>, decoded: &Translated) -> String {
    let Base { annotations, kind } = base;
    format!(
        "{}{}",
        annotated(annotations, decoded),
        match kind {
            BaseKind::Primitive(keyword) =>
                spelling::name(keyword.token.start, keyword.token.end, decoded),
            BaseKind::Class(class) => class_created(class, decoded),
        }
    )
}

fn initialized(initializer: &ArrayInitializer, decoded: &Translated) -> String {
    match &initializer.elements {
        ArrayElements::Empty | ArrayElements::Comma(_) => "{}".to_owned(),
        ArrayElements::Listed { first, rest, .. } => format!(
            "{{{}}}",
            std::iter::once(first.as_ref())
                .chain(rest.iter().map(|(_, element)| element))
                .map(|element| match element {
                    Initializer::Array(nested) => initialized(nested, decoded),
                    Initializer::Expression(expression) => assigned(expression, NO_PREC, decoded),
                })
                .collect::<Vec<String>>()
                .join(", ")
        ),
    }
}

fn class_created(class: &ClassType<CreatorArguments>, decoded: &Translated) -> String {
    let ClassType {
        name,
        arguments,
        members,
    } = class;
    let diamond = |printed: String, arguments: Option<&CreatorArguments>| match arguments {
        None => printed,
        Some(CreatorArguments::Diamond { .. }) => printed + "<>",
        Some(CreatorArguments::Arguments(listed)) => argued(printed, Some(listed), decoded),
    };
    members.iter().fold(
        diamond(
            spelling::name(name.lexeme.token.start, name.lexeme.token.end, decoded),
            arguments.as_ref(),
        ),
        |printed,
         Member {
             annotations,
             name,
             arguments,
             ..
         }| {
            diamond(
                format!(
                    "{printed}.{}{}",
                    annotated(annotations, decoded),
                    spelling::name(name.token.start, name.token.end, decoded)
                ),
                arguments.as_ref(),
            )
        },
    )
}

fn applied<A>(
    callee: String,
    call: &Call<A>,
    argument: fn(&A, u8, &Translated) -> String,
    decoded: &Translated,
) -> String {
    match &call.listed {
        None => format!("{callee}()"),
        Some((first, rest)) => format!(
            "{callee}({})",
            std::iter::once(first.as_ref())
                .chain(rest.iter().map(|(_, argument)| argument))
                .map(|listed| argument(listed, NO_PREC, decoded))
                .collect::<Vec<String>>()
                .join(", ")
        ),
    }
}

fn quoted(literal: &Lexeme, decoded: &Translated) -> String {
    let spelled: Vec<char> = decoded
        .decoded(literal.token.start, literal.token.end)
        .chars()
        .collect();
    crate::lexer::literal::string_value(&spelled)
        .encode_utf16()
        .map(|unit| match unit {
            0x08 => "\\b".to_owned(),
            0x0c => "\\f".to_owned(),
            0x0a => "\\n".to_owned(),
            0x0d => "\\r".to_owned(),
            0x09 => "\\t".to_owned(),
            0x27 => "\\'".to_owned(),
            0x22 => "\\\"".to_owned(),
            0x5c => "\\\\".to_owned(),
            0x20..=0x7e => char::from(unit as u8).to_string(),
            _ => format!("\\u{unit:04x}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::grammar::{Grammar, Input};
    use super::super::lambdas::Declarations;
    use super::super::literals::Overflow;
    use super::super::modifiers::AnnotationGrammar;
    use super::super::operators::{StartOperand, Unary};
    use super::super::selectors::Place;
    use super::super::{Parser, Scanned};
    use super::*;

    #[test]
    fn when_display_printing_with_each_annotation_then_returns_gjf_s_text_without_dropped_characters()
     {
        let cases: [(&str, &str); 78] = [
            (
                r#"@A({(int @B []) x, (int @B [] @C []) x, (int[] @B []) x, (String @B @C []) x, (@B int @C []) x})"#,
                r#"@A({(int @B [])x, (int @B [] @C [])x, (int[] @B [])x, (String @B @C [])x, (@B int @C [])x})"#,
            ),
            (
                r#"@A({x instanceof final T t, x instanceof final @B T t})"#,
                "@A({x instanceof final T t, x instanceof @B\nfinal T t})",
            ),
            (
                r#"@A({(@B A) x, (@B @C A) x, (@B(1) A) x, (@B int) x, (@B int[]) x, (@B x.Y) x, (@B List<T>) x})"#,
                r#"@A({(@B A)x, (@B @C A)x, (@B(1) A)x, (@B int)x, (@B int[])x, (@B x.Y)x, (@B List<T>)x})"#,
            ),
            (
                r#"@A({(x.@B Y) x, (x.@B @C Y.Z) x, (x.Y.@B Z) x, (x.@B Y<T>) x})"#,
                r#"@A({(x.@B Y)x, (x.@B @C Y.Z)x, (x.Y.@B Z)x, (x.@B Y<T>)x})"#,
            ),
            (
                r#"@A({String @B []::new, int @B [][]::new, x.y @B []::new})"#,
                r#"@A({String @B []::new, int @B [][]::new, x.y @B []::new})"#,
            ),
            (
                r#"@A({x instanceof @B B[].x, x instanceof @C(1) @D int[][].x<T>[], x instanceof @B B @C [].x, x instanceof @B B[] @C [].x, x instanceof @B int.x})"#,
                r#"@A({x instanceof B @B [].x, x instanceof int @C(1) @D [][].x<T>[], x instanceof @B B @C [].x, x instanceof B @B [] @C [].x, x instanceof @B int.x})"#,
            ),
            (
                r#"@A(x instanceof @B B[]<T>)"#,
                r#"@A(x instanceof B @B []<T>)"#,
            ),
            (
                r#"@A(x instanceof @B B[]<T>.x)"#,
                r#"@A(x instanceof B @B []<T>.x)"#,
            ),
            (
                r#"@A({(List<@B T>) x, (List<@B ?>) x, (List<? extends @B T>) x, (List<x.@B Y>) x})"#,
                r#"@A({(List<@B T>)x, (List<@B ?>)x, (List<? extends @B T>)x, (List<x.@B Y>)x})"#,
            ),
            (
                r#"@A({x instanceof @B T, x instanceof @B @C T, x instanceof @B(1) x.Y, x instanceof @B int[], x instanceof @B List<T>, x instanceof x.@B Y, x instanceof int @B []})"#,
                r#"@A({x instanceof @B T, x instanceof @B @C T, x instanceof @B(1) x.Y, x instanceof @B int[], x instanceof @B List<T>, x instanceof x.@B Y, x instanceof int @B []})"#,
            ),
            (
                r#"@A({x::<T>y, x::<T, U>y, String[]::<T>m, x::<int[]>y, x::<List<T>>y, x::<@B T>y})"#,
                r#"@A({x::<T>y, x::<T, U>y, String[]::<T>m, x::<int[]>y, x::<List<T>>y, x::<@B T>y})"#,
            ),
            (r#"@A({x, y.z})"#, r#"@A({x, y.z})"#),
            (
                r#"@A({x[0], x.y[1][2], x[0].y, x()[0], x()[0][1]})"#,
                r#"@A({x[0], x.y[1][2], x[0].y, x()[0], x()[0][1]})"#,
            ),
            (
                r#"@A({x(y = 1), x(y += 1), x(y = z = 1), x(y += z = 1), x(y = z += 1), x(y ? z = 1 : w), x(y >>>= 1), y[z = 1], (y = 1)})"#,
                r#"@A({x(y = 1), x(y += 1), x(y = z = 1), x(y += (z = 1)), x(y = z += 1), x(y ? z = 1 : w), x(y >>>= 1), y[z = 1], (y = 1)})"#,
            ),
            (
                r#"@A({1 + 2, x * y - z, x || y && z, x << 1 >>> 2 >> 3, x == y != z, x < y, x > y, x <= y, x >= y, x | y ^ z & w, x / y % z, "a" + "b" + x, 1 - -1, x - -y, 1 + 2 + 3 * 4})"#,
                r#"@A({1 + 2, x * y - z, x || y && z, x << 1 >>> 2 >> 3, x == y != z, x < y, x > y, x <= y, x >= y, x | y ^ z & w, x / y % z, "a" + "b" + x, 1 - -1, x - -y, 1 + 2 + 3 * 4})"#,
            ),
            (
                r#"@A({x instanceof T t, x instanceof final T t, x instanceof T _, x instanceof int[] t, x instanceof List<T> t, x instanceof x.@B Y t})"#,
                r#"@A({x instanceof T t, x instanceof final T t, x instanceof T _, x instanceof int[] t, x instanceof List<T> t, x instanceof x.@B Y t})"#,
            ),
            (
                r#"@A({x(), y.z(1, w), v(u(), "s")})"#,
                r#"@A({x(), y.z(1, w), v(u(), "s")})"#,
            ),
            (
                r#"@A({(int) x, (String) -x, (int[]) x, (java.lang.String) x, (Object) (int) 'a', (long) x + 1, (char) +1})"#,
                r#"@A({(int)x, (String) - x, (int[])x, (java.lang.String)x, (Object)(int)'a', (long)x + 1, (char)+1})"#,
            ),
            (
                r#"@A({String.class, int.class, int[].class, void.class, java.lang.String.class, String[][].class, x.y.class})"#,
                r#"@A({String.class, int.class, int[].class, void.class, java.lang.String.class, String[][].class, x.y.class})"#,
            ),
            (
                r#"@A({x ? y : z, x ? y ? 1 : 2 : z ? 3 : 4, x || y ? 1 + 2 : -3})"#,
                r#"@A({x ? y : z, x ? y ? 1 : 2 : z ? 3 : 4, x || y ? 1 + 2 : -3})"#,
            ),
            (
                r#"@A({1.0, 1., .5, 1_0.2_5, 0.001, 0.000999, 9999999.0, 10000000.0, 1e7, 1.5e-4, 123456789.0, 0.1D, 2d, 1e0, 0e5, 1e-323, 1.7976931348623157e308, 0.30000000000000004})"#,
                r#"@A({1.0, 1.0, 0.5, 10.25, 0.001, 9.99E-4, 9999999.0, 1.0E7, 1.0E7, 1.5E-4, 1.23456789E8, 0.1, 2.0, 1.0, 0.0, 9.9E-324, 1.7976931348623157E308, 0.30000000000000004})"#,
            ),
            (r#"@A({})"#, r#"@A({})"#),
            (
                r#"@A({y.<T>z(), y.w.<T, U>z(1), x().<T>y(), x().<T>y().<U>z()})"#,
                r#"@A({y.<T>z(), y.w.<T, U>z(1), x().<T>y(), x().<T>y().<U>z()})"#,
            ),
            (
                r#"@A({1.0f, 1F, .5f, 0.001f, 0.000999f, 9999999.0f, 1e7f, 1.5e-4f, 0.1f, 3.4028235e38f, 1e-45f, 16777217f, 0f})"#,
                r#"@A({1.0F, 1.0F, 0.5F, 0.001F, 9.99E-4F, 9999999.0F, 1.0E7F, 1.5E-4F, 0.1F, 3.4028235E38F, 1.4E-45F, 1.6777216E7F, 0.0F})"#,
            ),
            (
                r#"@A({List<T>::m, List<?>::m, A<T>.B::m, A<T>.B<U>[][]::new, Map<K, V>::m, List<@B T>::m})"#,
                r#"@A({List<T>::m, List<?>::m, A<T>.B::m, A<T>.B<U>[][]::new, Map<K, V>::m, List<@B T>::m})"#,
            ),
            (
                r#"@A({0x1p0, 0x1.8p1, 0X.8P-1, 0x1p-12, 0x1p24, 0x1p-1074, 0x1.fffffffffffffp1023, 0x1p0f, 0x1.8p1F, 0x1p-12f, 0x1p24f, 0x1p-149f, 0x0p0, 0x1p0d})"#,
                r#"@A({1.0, 3.0, 0.25, 2.44140625E-4, 1.6777216E7, 4.9E-324, 1.7976931348623157E308, 1.0F, 3.0F, 2.4414062E-4F, 1.6777216E7F, 1.4E-45F, 0.0, 1.0})"#,
            ),
            (
                r#"@A({x.new <T>@B Y<T>(1) {
      int z;
      void w() {}
    }.z, y})"#,
                "@A({x.new <T>@B Y<T>(1){\n.z, y})",
            ),
            (
                r#"@A({x().new Y(), x().new <T>Y(1), x().new @B Y<T>(), x().new Y<>(), x().new Y().z, x.new Y()})"#,
                r#"@A({x().new Y(), x().new <T>Y(1), x().new @B Y<T>(), x().new Y<>(), x().new Y().z, x.new Y()})"#,
            ),
            (r#"@A(x().new Y() {})"#, "@A(x().new Y(){\n)"),
            (
                r#"@A({1, 0x10, 010, 0, 0b11, 1_000, 2147483647, -2147483648, -1_0, 0xFFFFFFFF, 10L, 0x7fffffffffffffffl, -9223372036854775808L})"#,
                r#"@A({1, 16, 8, 0, 3, 1000, 2147483647, -2147483648, -10, -1, 10L, 9223372036854775807L, -9223372036854775808L})"#,
            ),
            (
                r#"@A({(A & B) x, (A & B & C) x, (java.lang.Object & B) x, (A & int[]) x, (A & void) x, (A & @B C) x})"#,
                r#"@A({(A & B)x, (A & B & C)x, (java.lang.Object & B)x, (A & int[])x, (A & void)x, (A & @B C)x})"#,
            ),
            (
                r#"@A({"s".length(), 'c'.x(), 1 .x(), -1 .x(), 1.0.x(), true.x, null[0]})"#,
                r#"@A({"s".length(), 'c'.x(), 1.x(), -1.x(), 1.0.x(), true.x, null[0]})"#,
            ),
            (
                r#"@A({int[]::new, String[]::new, x::y, (x)::y, x.y::z, int[][]::new, x::new, x.y[]::new, int::new, x::y.z, x()::y, x.y()::z, (x + y)::z})"#,
                r#"@A({int[]::new, String[]::new, x::y, (x)::y, x.y::z, int[][]::new, x::new, x.y[]::new, int::new, x::y.z, x()::y, x.y()::z, (x + y)::z})"#,
            ),
            (
                r#"@A(v = {@B(x), {,}, {y,}})"#,
                r#"@A(v = {@B(x), {}, {y}})"#,
            ),
            (r#"@A(v = x, w = y.z)"#, r#"@A(v = x, w = y.z)"#),
            (
                r#"@A({(List<T>) x, (Map<K, V>) x, (List<?>) x, (List<? extends T>) x, (List<? super T>) x, (List<List<T>>) x, (List<int[]>) x, (x.Y<T>.Z<U>) x, (Y<T>.Z) x, (List<T>[]) x, (List<void>) x})"#,
                r#"@A({(List<T>)x, (Map<K, V>)x, (List<?>)x, (List<? extends T>)x, (List<? super T>)x, (List<List<T>>)x, (List<int[]>)x, (x.Y<T>.Z<U>)x, (Y<T>.Z)x, (List<T>[])x, (List<void>)x})"#,
            ),
            (
                r#"@A({(x), ((1)), (x + 1) * 2, -(0), x - (y - z), (x ? y : z) ? 1 : 2, !(x), (x).y, (x).y()})"#,
                r#"@A({(x), ((1)), (x + 1) * 2, -(0), x - (y - z), (x ? y : z) ? 1 : 2, !(x), (x).y, (x).y()})"#,
            ),
            (
                r#"@A({x.super::m, x.y.super::m, x.super::<T>m})"#,
                r#"@A({x.super::m, x.y.super::m, x.super::<T>m})"#,
            ),
            (
                r#"@A({x.super.f, x.y.super.m(), x.super.<T>m(y)})"#,
                r#"@A({x.super.f, x.y.super.m(), x.super.<T>m(y)})"#,
            ),
            (
                r#"@A({x instanceof R(), x instanceof R(int y, var z, _), x instanceof R(S(T t), final U u), x instanceof R<T>(var[] y, var.x z, var(), x.var w), x instanceof x.R(final var y, @B T t)})"#,
                "@A({x instanceof R(), x instanceof R(int y, /*missing*/ z, _), x instanceof R(S(T t), final U u), x instanceof R<T>(/*missing*/ y, /*missing*/ z, /*missing*/(), x.var w), x instanceof x.R(final /*missing*/ y, @B\nT t)})",
            ),
            (
                r#"@A({x instanceof B<T>[]::m++, x instanceof B[].x[]::<U>m.n, x instanceof B<T>[]::m-- y})"#,
                r#"@A({x instanceof B<T>[]::m++, x instanceof B[].x[]::<U>m.n, x instanceof B<T>[]::m-- y})"#,
            ),
            (
                r#"@A({x instanceof B<T>[]::m})"#,
                r#"@A({x instanceof B<T>[]::m})"#,
            ),
            (
                r#"@A((List<int[].x @B(1) .y>) x)"#,
                r#"@A((List<int[].x.y>)x)"#,
            ),
            (
                r#"@A({(List<int[].x>) x, (List<int[].x[]>) x, (List<int[].x<T>>) x, (List<int[].x.y>) x, (List<int[].x @C []>) x, (List<int[].x<T>.y[]>) x, (List<A[].@B x>) x})"#,
                r#"@A({(List<int[].x>)x, (List<int[].x[]>)x, (List<int[].x<T>>)x, (List<int[].x.y>)x, (List<int[].x @C []>)x, (List<int[].x<T>.y[]>)x, (List<A[].@B x>)x})"#,
            ),
            (
                r#"@A({x instanceof B[].x, x instanceof B[]<T>, x instanceof B[].x y, x instanceof B[]<T>(c d)})"#,
                r#"@A({x instanceof B[].x, x instanceof B[]<T>, x instanceof B[].x y, x instanceof B[]<T>(c d)})"#,
            ),
            (
                r#"@A({x().y, x().y(), x.y().z().w, x().y.z, String.class.getName()})"#,
                r#"@A({x().y, x().y(), x.y().z().w, x().y.z, String.class.getName()})"#,
            ),
            (
                r#"@A({super(), x.super(y), super(y, z)})"#,
                r#"@A({super(), x.super(y), super(y, z)})"#,
            ),
            (
                r#"@A({super::m, super::<T>m, super::<T, U>m})"#,
                r#"@A({super::m, super::<T>m, super::<T, U>m})"#,
            ),
            (
                r#"@A({super.f, super.m(), super.<T>m(x), super.f.g})"#,
                r#"@A({super.f, super.m(), super.<T>m(x), super.f.g})"#,
            ),
            (
                r#"@A("""
        x "y"
          z\
        w
        """)"#,
                r#"@A("x \"y\"\n  zw\n")"#,
            ),
            (
                r#"@A({true, false, null, 'a', '\'', '\s', 'é', "x\ty\n\r\b\f", "\"\\\0\177~ ", "\u00e9😀"})"#,
                r#"@A({true, false, null, 'a', '\'', ' ', '\u00e9', "x\ty\n\r\b\f", "\"\\\u0000\u007f~ ", "\u00e9\ud83d\ude00"})"#,
            ),
            (
                r#"@A({this, x.this, x.y.this, this.x})"#,
                r#"@A({this, x.this, x.y.this, this.x})"#,
            ),
            (
                r#"@A({x instanceof T, x instanceof int[], x instanceof List<T>, x instanceof x.Y, x instanceof List<?>[], a + b instanceof T, x instanceof T == y, (x instanceof T)})"#,
                r#"@A({x instanceof T, x instanceof int[], x instanceof List<T>, x instanceof x.Y, x instanceof List<?>[], a + b instanceof T, x instanceof T == y, (x instanceof T)})"#,
            ),
            (
                r#"@A({-'a', -0x10, !x, -0, -0L, ~1, +x, - -1, -x, - -x, ++x, --x, x++, x--, -~x, !!x})"#,
                r#"@A({-'a', -16, !x, -0, -0L, ~1, +x, --1, -x, --x, ++x, --x, x++, x--, -~x, !!x})"#,
            ),
            (r#"@A(x)"#, r#"@A(x)"#),
            (
                r#"@A({(void) x, (@B void) x})"#,
                r#"@A({(void)x, (@B void)x})"#,
            ),
            (
                r#"@A({x instanceof void, x instanceof @B void})"#,
                r#"@A({x instanceof void, x instanceof @B void})"#,
            ),
            (r#"@A()"#, r#"@A"#),
            (r#"@x.B"#, r#"@x.B"#),
            (
                r#"@A({() -> x, x -> x, (x, y) -> x, _ -> 1, (_) -> 1, (x, _) -> x, x -> y -> x + 1, (x -> x).y, () -> {}})"#,
                "@A({()->x, (x)->x, (x,y)->x, ()->1, ()->1, (x,)->x, (x)->(y)->x + 1, ((x)->x).y, ()->{\n})",
            ),
            (
                r#"@A({(int x) -> x, (var x) -> x, (final int x, String... y) -> x, (int x[], int @B [] y) -> x, (String @B @C ... y) -> 1, (int _) -> 1, (var _, var y) -> 1, (final var x, var y) -> x, (@B var x) -> x, (List<T> x, a.B<?>[] y) -> x, (int[]... x) -> 1, (int @B [] @C ... x) -> 1, (int @B [] x @C []) -> 1, (int... _) -> 1, (a.@B C<T> x) -> 1, (void x) -> 1, (int[].x y) -> 1, (int[].x[] y) -> 1, (int[].x @B [] y @C []) -> 1, (int[].x @B [][]... y) -> 1, (int x) -> {}})"#,
                "@A({(int x)->x, (x)->x, (final int x, String... y)->x, (int[] x, int @B [] y)->x, (String @B @C ... y)->1, (int _)->1, (,y)->1, (x,y)->x, (x)->x, (List<T> x, a.B<?>[] y)->x, (int[]... x)->1, (int @C [] @B ... x)->1, (int @C [] @B [] x)->1, (int... )->1, (a.@B C<T> x)->1, (void x)->1, (int[].x y)->1, (int[].x[] y)->1, (int[].x @C [] @B [] y)->1, (int[].x[][] @B ... y)->1, (int x)->{\n})",
            ),
            (
                r#"@A({switch (x) { default -> 1; }, switch ((x)) {}, switch (x = 1) { case 1 -> 2; }})"#,
                "@A({switch (x) {\n, switch ((x)) {\n, switch (x = 1) {\n})",
            ),
            (
                r#"@A({new X(), new <T, U>X<V>(1, y), new @B a.X(), new a.@B X<?>.Y<>(), new X<>().y, new X() { void g() {} }})"#,
                "@A({new X(), new <T, U>X<V>(1, y), new @B a.X(), new a.@B X<?>.Y<>(), new X<>().y, new X(){\n})",
            ),
            (
                r#"@A({new int[0], new int[x = 1][y()][], new @B int @C [0] @D [] @E [], new a.X<T>[0].length, new X<T>.Y[1 + 2]})"#,
                r#"@A({new int[0], new int[x = 1][y()][], new @B int @C [0] @D [] @E [], new a.X<T>[0].length, new X<T>.Y[1 + 2]})"#,
            ),
            (
                r#"@A({new int[] {1, 2}, new int[][] {{1}, {}, {,}, x = 1}, new int @B [] @C [] {}, new X[] {,}, new int[] {1}[0]})"#,
                r#"@A({new int[]{1, 2}, new int[][]{{1}, {}, {}, x = 1}, new int @B [] @C []{}, new X[]{}, new int[]{1}[0]})"#,
            ),
            (r#"@A(this())"#, "@A(this())"),
            (r#"@A(<T>this())"#, r#"@A(<T>this())"#),
            (r#"@A(<T>super())"#, r#"@A(<T>super())"#),
            (r#"@A(x().super())"#, r#"@A(x().super())"#),
            (r#"@A(x + @B B::m)"#, r#"@A(x + @B B::m)"#),
            (
                r#"@A({x + @B C::m, x + @B @C C::m, x + @B x.y.z::m, x + @B super::m, x + @B X.super::m, x + @B x.y.super::m, x + @B super.x::m, x + @B this::m})"#,
                r#"@A({x + @B C::m, x + @B @C C::m, x + x.y.@B z::m, x + @B super::m, x + X.@B super::m, x + x.y.@B super::m, x + super.@B x::m, x + @B this::m})"#,
            ),
            (
                r#"@A({x + @B int.class::m, x + @B int[]::new, x + @B int::m, x + @B void.class::m, x + @B C[]::m, x + @B C @C [] []::m, x + @B C[] @C []::m, x + @B x[].class::m})"#,
                r#"@A({x + int.@B class::m, x + int @B []::new, x + @B int::m, x + void.@B class::m, x + C @B []::m, x + @B C @C [][]::m, x + C @B [] @C []::m, x + x[].@B class::m})"#,
            ),
            (
                r#"@A({x + @B C<T>[]::m, x + @B x.Y<T>.Z::m, x + @B C<T>::m, x + @B x.class::m, x + @B x.this::m, x + @B x.super.y::m, x + @B X.super.y()::m, x + @B x.y[0]::m})"#,
                r#"@A({x + C<T> @B []::m, x + x.Y<T>.@B Z::m, x + @B C<T>::m, x + x.@B class::m, x + x.@B this::m, x + x.super.@B y::m, x + @B X.super.y()::m, x + @B x.y[0]::m})"#,
            ),
            (
                r#"@A({x + @B x::m::n, x + @B x::m.y::n, x + @B int.class.x::m, x + @B int[]::new::m, x + @B x.y().z::m, x + @B x::m[0]::n})"#,
                r#"@A({x + @B x::m::n, x + x::m.@B y::n, x + int.class.@B x::m, x + @B int[]::new::m, x + x.y().@B z::m, x + @B x::m[0]::n})"#,
            ),
            (r#"@A(x + @B x -> {}.y::m)"#, "@A(x + (x)->{\n.@B y::m)"),
            (r#"@A(x.<T>y.<U>z())"#, r#"@A(x.y.<U>z())"#),
            (r#"@A(x.<T>y.class)"#, r#"@A(x.y.class)"#),
            (r#"@A((, y) -> 1)"#, r#"@A((<error>,y)->1)"#),
        ];
        for (plain, expected) in cases {
            let (words, _) = Scanned::new(plain).expect(plain);
            let dropped = words
                .tokens
                .iter()
                .flat_map(|token| {
                    let behind = match token.kind {
                        TokenKind::Identifier | TokenKind::Keyword(_) => "\u{ad}",
                        _ => "",
                    };
                    [&plain[token.start..token.end], behind]
                })
                .collect::<String>();
            for source in [plain, &dropped] {
                let (scanned, _) = Scanned::new(source).expect("the source lexes");
                let input = Input {
                    scan: Parser::from(&scanned).scan,
                    pos: 0,
                    severed: None,
                    overflow: Overflow::Failing,
                };
                let Ok((annotation, _)) = AnnotationGrammar.run(input) else {
                    panic!("the annotation reads: {source}");
                };

                let printed = Printing(&annotation, &scanned.text).to_string();

                assert_eq!(printed, expected, "{source}");
            }
        }
    }

    #[test]
    fn when_operand_with_an_annotated_statement_head_then_returns_javac_s_text() {
        let cases = [
            ("a.@B c", "a.@B c"),
            ("a.b.@B @C(1) c.d", "a.b.@B @C(1) c.d"),
            ("a.@B b.@C c.d(x).e", "a.@B b.@C c.d(x).e"),
            ("a.@B c[0]++", "a.@B c[0]++"),
            ("a.@B(x\u{ad}) c", "a.@B(x) c"),
            ("a\u{ad}.@\\u0042 c\\u00ad.d\u{1a}", "a.@B c.d"),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let input = Input {
                scan: Parser::from(&scanned).scan,
                pos: 0,
                severed: None,
                overflow: Overflow::Failing,
            };
            let Ok((read, _)) = StartOperand(Place::Statement).run(input) else {
                panic!("the operand reads: {source}");
            };

            let printed = operand(&read, &scanned.text);

            assert_eq!(printed, expected, "{source}");
        }
    }

    #[test]
    fn when_lambda_with_a_declared_parameter_without_its_name_then_returns_an_error_name() {
        let cases = [
            ("(int x) -> 1", Kind::Implicit, "(int <error>)->1"),
            (
                "(final int @B [] x) -> 1",
                Kind::Explicit,
                "(final int @B [] <error>)->1",
            ),
            ("(int... x) -> 1", Kind::Explicit, "(int... <error>)->1"),
            ("(var x) -> 1", Kind::Var, "(<error>)->1"),
        ];
        for (source, kind, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let input = Input {
                scan: Parser::from(&scanned).scan,
                pos: 0,
                severed: None,
                overflow: Overflow::Failing,
            };
            let Ok((Operand::Lambda(read, _), _)) = Unary.run(input) else {
                panic!("the lambda reads: {source}");
            };
            let Parameters::Explicit(declarations) = &read.parameters else {
                panic!("the parameters are declared: {source}");
            };
            let Some((_, (first, others))) = &declarations.listed else {
                panic!("a parameter is declared: {source}");
            };
            let nameless = Lambda {
                parameters: Parameters::Explicit(Box::new(Declarations {
                    listed: Some((
                        kind,
                        (
                            Explicit {
                                name: None,
                                ..first.clone()
                            },
                            others.clone(),
                        ),
                    )),
                    ..declarations.as_ref().clone()
                })),
                ..read.as_ref().clone()
            };

            let printed = lambda(&nameless, &scanned.text);

            assert_eq!(printed, expected, "{source}");
        }
    }
}
