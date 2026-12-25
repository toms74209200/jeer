use super::super::builder::{Op, Unformatted};
use super::declared::{DeclaredHead, DeclaredType};
use super::expressions::{self, Link, Parent, lambda_start, operand_start};
use super::selectors::{Base, Leader, Named, Qualifying};
use super::types::{ClassArguments, Parameters};
use super::types::{annotated_start, base_start};
use super::{
    CLOSE, FILL_SPACE, OPEN_PLUS_FOUR, OPEN_ZERO, PLUS_FOUR, SPACE, SPACE_BREAK, Visitor, ZERO,
};
use crate::lexer::token::{Punct, Token, TokenKind};
use crate::parser;
use crate::parser::annotated::{Qualifier, Selected as Selection, Unreferenced};
use crate::parser::creators::Created;
use crate::parser::creators::{Creator, Instance};
use crate::parser::grammar::Lexeme;
use crate::parser::instanceof;
use crate::parser::lambdas::Lambda;
use crate::parser::modifiers::Annotation;
use crate::parser::names::{Arrayed, BasicTerm, Generic, Read, Typed};
use crate::parser::operators::Operand;
use crate::parser::parens::Parenthesized;
use crate::parser::selectors::{Head, Qualident, Reference, Rest, SuperSuffix};
use crate::parser::switch::Switch;
use crate::parser::types::{ArgumentType, ClassType, Dimension, Type, TypeArguments};

#[derive(Clone, Copy)]
pub(super) enum Primary<'a> {
    Literal(&'a Lexeme),
    Negative(&'a Lexeme, &'a Lexeme),
    Created(&'a Creator),
    Switch(&'a Switch),
    SuperReference(&'a Lexeme, &'a Reference),
    Parenthesized(&'a Parenthesized),
    Lambda(&'a Lambda),
    Type(TypeHead<'a>),
    Annotated(AnnotatedType<'a>),
    Declared(DeclaredHead<'a>),
}

#[derive(Clone, Copy)]
pub(super) struct AnnotatedType<'a> {
    pub(super) name: &'a Token,
    pub(super) class: &'a [(Lexeme, (Vec<Annotation>, Lexeme))],
}

#[derive(Clone, Copy)]
pub(super) enum TypeHead<'a> {
    Basic(&'a Lexeme, &'a [Dimension]),
    Array(
        &'a Token,
        &'a [(Lexeme, Lexeme)],
        &'a Dimension,
        &'a [Dimension],
    ),
    Generic(
        &'a Token,
        &'a [(Lexeme, Lexeme)],
        &'a TypeArguments,
        &'a [(Lexeme, (Lexeme, Option<TypeArguments>))],
        &'a [Dimension],
    ),
}

impl<'a> Primary<'a> {
    pub(super) fn start(self) -> &'a Token {
        match self {
            Primary::Literal(first)
            | Primary::Negative(first, _)
            | Primary::SuperReference(first, _)
            | Primary::Type(TypeHead::Basic(first, _)) => &first.token,
            Primary::Annotated(AnnotatedType { name, .. })
            | Primary::Type(TypeHead::Array(name, ..) | TypeHead::Generic(name, ..)) => name,
            Primary::Created(creator) => &creator.new.token,
            Primary::Switch(switch) => &switch.keyword.token,
            Primary::Parenthesized(parenthesized) => &parenthesized.open.token,
            Primary::Lambda(lambda) => lambda_start(lambda),
            Primary::Declared(head) => head.start(),
        }
    }
}

pub(super) struct Parameterized<'a> {
    class: Class<'a>,
    arguments: Parameters<'a>,
}

pub(super) enum Innermost<'a> {
    Type(Vec<&'a Annotation>, &'a Type),
    Annotated(Vec<&'a Annotation>, &'a Token),
    Member(Box<Ended<'a>>, &'a Token, Vec<&'a Annotation>, &'a Token),
}

pub(super) enum Class<'a> {
    Names(&'a Token, Vec<(&'a Lexeme, &'a Lexeme)>),
    Selected(Selected<'a>),
    Type(Innermost<'a>),
}

pub(super) struct Selected<'a> {
    head: Box<expressions::Head<'a>>,
    links: Vec<Link<'a>>,
    last: Link<'a>,
}

pub(super) enum Ended<'a> {
    Class(Class<'a>),
    Parameterized(Parameterized<'a>),
}

impl<'a> Ended<'a> {
    fn select(self, dot: &'a Lexeme, name: &'a Lexeme) -> Class<'a> {
        let link = Link {
            dot: Some(&dot.token),
            name: &name.token,
            call: None,
            indices: Vec::new(),
            end: name.token.end,
        };
        match self {
            Ended::Class(Class::Names(first, fields)) => {
                Class::Names(first, fields.into_iter().chain([(dot, name)]).collect())
            }
            Ended::Class(Class::Type(innermost)) => Class::Selected(Selected {
                head: Box::new(expressions::Head::Declared(innermost)),
                links: Vec::new(),
                last: link,
            }),
            Ended::Parameterized(parameterized) => Class::Selected(Selected {
                head: Box::new(expressions::Head::Parameterized(parameterized)),
                links: Vec::new(),
                last: link,
            }),
            Ended::Class(Class::Selected(Selected { head, links, last })) => {
                Class::Selected(Selected {
                    head,
                    links: links.into_iter().chain([last]).collect(),
                    last: link,
                })
            }
        }
    }

    fn member(
        self,
        dot: &'a Lexeme,
        annotations: Vec<&'a Annotation>,
        name: &'a Lexeme,
        arguments: Option<&'a impl ClassArguments<'a>>,
    ) -> Ended<'a> {
        let class = match annotations.is_empty() {
            true => self.select(dot, name),
            false => Class::Type(Innermost::Member(
                Box::new(self),
                &dot.token,
                annotations,
                &name.token,
            )),
        };
        match arguments {
            None => Ended::Class(class),
            Some(arguments) => Ended::Parameterized(Parameterized {
                class,
                arguments: arguments.parameters(),
            }),
        }
    }
}

impl<'a> From<&'a Head> for Base<'a> {
    fn from(head: &'a Head) -> Self {
        match head {
            Head::This(keyword, None) => {
                Base::Name(Leader::Name(&keyword.token), Named::Qualident(&[], None))
            }
            Head::This(keyword, Some(call)) | Head::Super(keyword, SuperSuffix::Call(call)) => {
                Base::Name(Leader::Name(&keyword.token), Named::Called((None, call)))
            }
            Head::Invocation {
                arguments,
                keyword,
                call,
            } => Base::Name(
                Leader::Name(&keyword.token),
                Named::Called((Some(arguments), call)),
            ),
            Head::Super(keyword, SuperSuffix::Select(dot, select)) => Base::Name(
                Leader::Name(&keyword.token),
                Named::Selected(&dot.token, select),
            ),
            Head::Literal(literal) => Base::Primary(Primary::Literal(literal)),
            Head::Negative(minus, literal) => Base::Primary(Primary::Negative(minus, literal)),
            Head::Created(creator) => Base::Primary(Primary::Created(creator)),
            Head::Switch(switch) => Base::Primary(Primary::Switch(switch)),
            Head::Super(keyword, SuperSuffix::Reference(reference)) => {
                Base::Primary(Primary::SuperReference(keyword, reference))
            }
        }
    }
}

fn typed_base<'a>(name: &'a Token, fields: &'a [(Lexeme, Lexeme)], typed: &'a Typed) -> Base<'a> {
    match typed {
        Typed::Array(Arrayed {
            first,
            dimensions,
            suffix: None,
        }) => Base::Primary(Primary::Type(TypeHead::Array(
            name, fields, first, dimensions,
        ))),
        Typed::Array(Arrayed {
            first,
            dimensions,
            suffix: Some(literal),
        }) => Base::Classed(TypeHead::Array(name, fields, first, dimensions), literal),
        Typed::Generic(Generic {
            arguments,
            members,
            dimensions,
        }) => Base::Primary(Primary::Type(TypeHead::Generic(
            name, fields, arguments, members, dimensions,
        ))),
    }
}

fn basic(term: &BasicTerm) -> (&[Rest], Base<'_>) {
    match term {
        BasicTerm::Primitive {
            keyword,
            dimensions,
            suffix: Some(literal),
            rest,
        } => (
            rest,
            Base::Classed(TypeHead::Basic(keyword, dimensions), literal),
        ),
        BasicTerm::Primitive {
            keyword,
            dimensions,
            suffix: None,
            rest,
        } => (
            rest,
            Base::Primary(Primary::Type(TypeHead::Basic(keyword, dimensions))),
        ),
        BasicTerm::Void {
            keyword,
            literal,
            rest,
        } => (rest, Base::Classed(TypeHead::Basic(keyword, &[]), literal)),
    }
}

fn named_base(named: &parser::names::Named) -> Result<(&[Rest], Base<'_>), Unformatted> {
    let base = match &named.read {
        Read::Qualified(Qualident { segments, end }) => Base::Name(
            Leader::Name(&named.name.token),
            Named::Qualident(segments, end.as_ref()),
        ),
        Read::ClassLiteral { fields, literal } => Base::Literal(&named.name.token, fields, literal),
        Read::Referenced { fields } => {
            return match named.rest.as_slice() {
                [Rest::Reference(reference), after @ ..] => Ok((
                    after,
                    Base::Referenced(&named.name.token, fields, reference),
                )),
                [] | [Rest::Index(_) | Rest::Dotted(..), ..] => Err(Unformatted::Deferred),
            };
        }
        Read::Typed { fields, typed } => typed_base(&named.name.token, fields, typed),
    };
    Ok((&named.rest, base))
}

impl<'a> From<&'a Qualifier> for Qualifying<'a> {
    fn from(qualifier: &'a Qualifier) -> Self {
        match qualifier {
            Qualifier::Names { name, fields } => Qualifying::Names(&name.token, fields),
            Qualifier::Super(keyword) => Qualifying::Selected(
                &[],
                Base::Name(Leader::Name(&keyword.token), Named::Qualident(&[], None)),
            ),
            Qualifier::QualifiedSuper {
                name,
                segments,
                dot,
                keyword,
            } => Qualifying::Selected(
                &[],
                Base::Name(
                    Leader::Name(&name.token),
                    Named::Super {
                        segments,
                        dot: &dot.token,
                        keyword: &keyword.token,
                    },
                ),
            ),
            Qualifier::Selected(selected) => {
                let (rest, base): (&[Rest], Base) = match selected {
                    Selection::Lambda(lambda, rest) => {
                        (rest, Base::Primary(Primary::Lambda(lambda)))
                    }
                    Selection::Named { name, read, rest } => (
                        rest,
                        match read.as_ref() {
                            Unreferenced::Typed { fields, typed } => {
                                typed_base(&name.token, fields, typed)
                            }
                            Unreferenced::ClassLiteral { fields, literal } => {
                                Base::Literal(&name.token, fields, literal)
                            }
                            Unreferenced::Qualified(Qualident { segments, end }) => Base::Name(
                                Leader::Name(&name.token),
                                Named::Qualident(segments, end.as_ref()),
                            ),
                        },
                    ),
                    Selection::Referenced {
                        name,
                        fields,
                        reference,
                        rest,
                    } => (rest, Base::Referenced(&name.token, fields, reference)),
                    Selection::Basic(term) => basic(term),
                    Selection::Parenthesized(parenthesized, rest) => {
                        (rest, Base::Primary(Primary::Parenthesized(parenthesized)))
                    }
                    Selection::Headed(head, rest) => (rest, Base::from(head.as_ref())),
                };
                Qualifying::Selected(rest, base)
            }
        }
    }
}

impl<'a> Visitor<'a> {
    pub(super) fn typed_operand(&mut self, operand: &'a Operand) -> Result<(), Unformatted> {
        match operand {
            Operand::Headed(head, rest) => self.typed_selectors(rest, &Base::from(head.as_ref())),
            Operand::Named(named) => {
                let (rest, base) = named_base(named)?;
                self.typed_selectors(rest, &base)
            }
            Operand::Basic(term) => {
                let (rest, base) = basic(term);
                self.typed_selectors(rest, &base)
            }
            Operand::Parenthesized(parenthesized, rest) => {
                self.typed_selectors(rest, &Base::Primary(Primary::Parenthesized(parenthesized)))
            }
            Operand::Lambda(lambda, rest) => {
                self.typed_selectors(rest, &Base::Primary(Primary::Lambda(lambda)))
            }
            Operand::AnnotatedName(annotated) => self.typed_selectors(
                &annotated.rest,
                &Base::Name(
                    Leader::Annotated(AnnotatedType {
                        name: &annotated.name.token,
                        class: &annotated.class,
                    }),
                    Named::Qualident(
                        &annotated.qualident.segments,
                        annotated.qualident.end.as_ref(),
                    ),
                ),
            ),
            Operand::Annotated(.., split) => {
                let qualifier = Qualifying::from(&split.qualifier);
                self.typed_reference(&split.reference, &|visitor| {
                    visitor.typed_annotated_type(&split.annotations, &qualifier)
                })
            }
            Operand::Prefix(operator, operand) => {
                self.builder.add(Op::Sync(operator.token.start))?;
                self.token(&operator.token, ZERO, None)?;
                let signed = matches!(
                    operator.token.kind,
                    TokenKind::Punct(Punct::Minus | Punct::Plus)
                );
                let unary = match operand.as_ref() {
                    Operand::Prefix(..) => true,
                    Operand::Headed(head, rest) => {
                        rest.is_empty() && matches!(head.as_ref(), Head::Negative(..))
                    }
                    _ => false,
                };
                if signed && unary {
                    self.builder.add(SPACE)?;
                }
                self.typed_operand(operand)
            }
            Operand::Postfix(operand, operator) => {
                self.builder.add(Op::Sync(operand_start(operand).start))?;
                self.typed_operand(operand)?;
                self.token(&operator.token, ZERO, None)
            }
            Operand::Cast(cast) => {
                self.builder.add(Op::Sync(cast.open.token.start))?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.token(&cast.open.token, ZERO, None)?;
                if !cast.bounds.is_empty() {
                    self.builder.add(OPEN_PLUS_FOUR)?;
                }
                self.typed_argument_type(cast.ty.as_ref())?;
                for (amp, bound) in &cast.bounds {
                    self.builder.add(FILL_SPACE)?;
                    self.token(&amp.token, ZERO, None)?;
                    self.builder.add(SPACE)?;
                    self.typed_argument_type(bound.as_ref())?;
                }
                if !cast.bounds.is_empty() {
                    self.builder.add(CLOSE)?;
                }
                self.token(&cast.close.token, ZERO, None)?;
                self.builder.add(SPACE_BREAK)?;
                self.typed_operand(&cast.operand)?;
                self.builder.add(CLOSE)
            }
        }
    }

    pub(super) fn typed_class_creation<A: ClassArguments<'a>>(
        &mut self,
        new: &'a Lexeme,
        explicit: &'a Option<TypeArguments<ArgumentType>>,
        instance: &'a Instance<A>,
        enclosing: &dyn Fn(&mut Visitor<'a>) -> Result<(), Unformatted>,
    ) -> Result<(), Unformatted> {
        self.builder.add(OPEN_ZERO)?;
        enclosing(self)?;
        self.token(&new.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        if let Some(explicit) = explicit {
            self.typed_type_argument_list(explicit, OPEN_PLUS_FOUR)?;
        }
        if instance.body.is_some() {
            self.do_not_hug(&instance.call)?;
        }
        self.builder.add(Op::Sync(
            annotated_start(&instance.annotations, &instance.class.name.lexeme).start,
        ))?;
        self.typed_class(instance.annotations.iter().collect(), &instance.class)?;
        self.arguments(&instance.call, PLUS_FOUR, ZERO)?;
        self.builder.add(CLOSE)?;
        if let Some(body) = &instance.body {
            self.in_expression(|visitor| visitor.typed_class_body(body))?;
        }
        Ok(())
    }

    pub(super) fn parameterized_type(
        &mut self,
        ended: Ended<'a>,
        start: usize,
    ) -> Result<(), Unformatted> {
        match ended {
            Ended::Class(Class::Names(name, fields)) => self.typed_names(name, fields.into_iter()),
            Ended::Class(Class::Type(Innermost::Type(annotations, ty))) => {
                let first = ty
                    .dimensions
                    .first()
                    .map(|dimension| dimension.annotations.as_slice());
                let start = match (annotations.first(), first) {
                    (Some(annotation), None | Some([_, ..])) => &annotation.at.token,
                    (None, _) | (Some(_), Some([])) => base_start(&ty.base),
                };
                self.builder.add(Op::Sync(start.start))?;
                self.type_annotations(annotations)?;
                self.typed_type(ty)
            }
            Ended::Class(Class::Type(Innermost::Annotated(annotations, name))) => {
                self.type_annotations(annotations)?;
                self.token(name, ZERO, None)
            }
            Ended::Class(Class::Type(Innermost::Member(qualifier, dot, annotations, name))) => {
                self.parameterized_type(*qualifier, start)?;
                self.token(dot, ZERO, None)?;
                self.type_annotations(annotations)?;
                self.token(name, ZERO, None)
            }
            Ended::Class(Class::Selected(selected)) => self.dotted(
                Some(*selected.head),
                selected.links.into_iter().chain([selected.last]).collect(),
                start,
            ),
            Ended::Parameterized(Parameterized {
                class,
                arguments: Parameters::Listed(arguments),
            }) => {
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.parameterized_type(Ended::Class(class), start)?;
                arguments.typed_arguments(self)
            }
            Ended::Parameterized(Parameterized {
                class,
                arguments: Parameters::Diamond(open, close),
            }) => {
                self.parameterized_type(Ended::Class(class), start)?;
                self.token(&open.token, ZERO, None)?;
                self.token(&close.token, ZERO, None)
            }
        }
    }

    pub(super) fn typed_selected_type(
        &mut self,
        annotations: Vec<&'a Annotation>,
        ty: &'a Type,
        arguments: Option<&'a TypeArguments>,
        selected: &'a [instanceof::Selected],
    ) -> Result<(), Unformatted> {
        let start = match annotations.first() {
            Some(annotation) => &annotation.at.token,
            None => base_start(&ty.base),
        };
        let first = match arguments {
            Some(arguments) => Ended::Parameterized(Parameterized {
                class: Class::Type(Innermost::Type(annotations, ty)),
                arguments: arguments.parameters(),
            }),
            None => Ended::Class(Class::Type(Innermost::Type(annotations, ty))),
        };
        let ended = selected.iter().fold(first, |ended, member| {
            ended.member(
                &member.dot,
                member.type_annotations.iter().collect(),
                &member.name,
                member.arguments.as_ref(),
            )
        });
        self.parameterized_type(ended, start.start)
    }

    pub(super) fn typed_class<A: ClassArguments<'a>>(
        &mut self,
        annotations: Vec<&'a Annotation>,
        class: &'a ClassType<A>,
    ) -> Result<(), Unformatted> {
        let name = &class.name.lexeme.token;
        let start = match annotations.first() {
            Some(annotation) => annotation.at.token.start,
            None => name.start,
        };
        let head = match annotations.is_empty() {
            true => Class::Names(name, Vec::new()),
            false => Class::Type(Innermost::Annotated(annotations, name)),
        };
        self.class_members(head, class, start)
    }

    pub(super) fn class_members<A: ClassArguments<'a>>(
        &mut self,
        head: Class<'a>,
        class: &'a ClassType<A>,
        start: usize,
    ) -> Result<(), Unformatted> {
        let first = match &class.arguments {
            None => Ended::Class(head),
            Some(arguments) => Ended::Parameterized(Parameterized {
                class: head,
                arguments: arguments.parameters(),
            }),
        };
        let ended = class.members.iter().fold(first, |ended, member| {
            ended.member(
                &member.dot,
                member.annotations.iter().collect(),
                &member.name,
                member.arguments.as_ref(),
            )
        });
        self.parameterized_type(ended, start)
    }

    pub(super) fn typed_head(&mut self, primary: &Primary<'a>) -> Result<(), Unformatted> {
        match *primary {
            Primary::Literal(literal) => {
                self.builder.add(Op::Sync(literal.token.start))?;
                self.token(&literal.token, ZERO, None)
            }
            Primary::Switch(switch) => {
                self.builder.add(Op::Sync(switch.keyword.token.start))?;
                self.in_expression(|visitor| visitor.typed_switch(switch))
            }
            Primary::Created(creator) => match &creator.created {
                Created::Class(instance) => {
                    self.builder.add(Op::Sync(creator.new.token.start))?;
                    self.typed_class_creation(&creator.new, &creator.arguments, instance, &|_| {
                        Ok(())
                    })
                }
                Created::Initialized {
                    base,
                    first,
                    more,
                    initializer,
                } => self.typed_initialized_array(
                    (&creator.new, base),
                    (first, more),
                    initializer,
                    Parent::Other,
                ),
                Created::Sized {
                    base,
                    first,
                    more,
                    empty,
                } => self.typed_sized_array((&creator.new, base), (first, more), empty),
            },
            Primary::SuperReference(keyword, reference) => {
                self.typed_reference(reference, &|visitor| {
                    visitor.builder.add(Op::Sync(keyword.token.start))?;
                    visitor.token(&keyword.token, ZERO, None)
                })
            }
            Primary::Lambda(lambda) => self.typed_lambda(lambda),
            Primary::Declared(head) => self.typed_type_or_void(DeclaredType::Selected(head)),
            Primary::Annotated(annotated) => {
                self.builder.add(Op::Sync(annotated.name.start))?;
                self.typed_annotated_member_select(annotated)
            }
            Primary::Parenthesized(parenthesized) => {
                self.token(&parenthesized.open.token, ZERO, None)?;
                self.typed_expression(&parenthesized.expression)?;
                self.token(&parenthesized.close.token, ZERO, None)
            }
            Primary::Type(TypeHead::Basic(keyword, [])) => {
                self.builder.add(Op::Sync(keyword.token.start))?;
                self.token(&keyword.token, ZERO, None)
            }
            Primary::Type(TypeHead::Basic(keyword, dimensions @ [_, ..])) => {
                self.builder.add(Op::Sync(keyword.token.start))?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.token(&keyword.token, ZERO, None)?;
                self.typed_dimensions(dimensions)?;
                self.builder.add(CLOSE)
            }
            Primary::Type(TypeHead::Array(name, fields, first, dimensions)) => {
                self.builder.add(Op::Sync(name.start))?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.typed_names(name, fields.iter().map(|(dot, field)| (dot, field)))?;
                self.typed_dimensions(std::iter::once(first).chain(dimensions))?;
                self.builder.add(CLOSE)
            }
            Primary::Type(TypeHead::Generic(name, fields, arguments, members, [])) => {
                let first = Parameterized {
                    class: Class::Names(
                        name,
                        fields.iter().map(|(dot, field)| (dot, field)).collect(),
                    ),
                    arguments: arguments.parameters(),
                };
                let ended = members.iter().fold(
                    Ended::Parameterized(first),
                    |ended, (dot, (member, member_arguments))| {
                        let selected = ended.select(dot, member);
                        match member_arguments {
                            None => Ended::Class(selected),
                            Some(member_arguments) => Ended::Parameterized(Parameterized {
                                class: selected,
                                arguments: member_arguments.parameters(),
                            }),
                        }
                    },
                );
                self.builder.add(Op::Sync(name.start))?;
                self.parameterized_type(ended, name.start)
            }
            Primary::Type(TypeHead::Generic(
                name,
                fields,
                arguments,
                members,
                dimensions @ [_, ..],
            )) => {
                self.builder.add(Op::Sync(name.start))?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.typed_head(&Primary::Type(TypeHead::Generic(
                    name,
                    fields,
                    arguments,
                    members,
                    &[],
                )))?;
                self.typed_dimensions(dimensions)?;
                self.builder.add(CLOSE)
            }
            Primary::Negative(minus, literal) => {
                self.builder.add(Op::Sync(minus.token.start))?;
                self.token(&minus.token, ZERO, None)?;
                self.builder.add(Op::Token {
                    text: self.source[minus.token.end..literal.token.end].trim(),
                    comments_indent: ZERO,
                    trailing: None,
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AnnotatedType, Primary, basic, named_base};
    use crate::gjf::visitor::declared::DeclaredHead;
    use crate::gjf::visitor::selectors::Base;
    use crate::gjf::visitor::selectors::{Leader, Named, Qualifying};
    use crate::lexer::token::Token;
    use crate::parser::blocks::{BlockStatement, Executable, Statement};
    use crate::parser::compilation_unit::Item;
    use crate::parser::declarations::{Body, Initializer, Member};
    use crate::parser::operators::Operand;
    use crate::parser::operators::Operation;

    #[test]
    fn when_base_start_with_each_base_shape_then_returns_its_first_token() {
        let cases = [
            ("<T>this(1);", "<"),
            ("x = b.c;", "b"),
            ("b.@C D.e();", "b"),
            ("x = b.C.class;", "b"),
            ("x = b.c::d;", "b"),
            ("x = int.class;", "int"),
            ("x = (b).c;", "("),
        ];
        for (statement, expected) in cases {
            let source = format!("void m() {{ {statement} }}");
            let unit = crate::parser::parse(&source).expect("the source parses");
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
            let Operation::Operand(operand) = &argument.target.condition else {
                panic!("{statement}");
            };
            let base = match operand {
                Operand::Headed(head, _) => Base::from(head.as_ref()),
                Operand::Named(named) => named_base(named).expect("a named base").1,
                Operand::Basic(term) => basic(term).1,
                Operand::Parenthesized(parenthesized, _) => {
                    Base::Primary(Primary::Parenthesized(parenthesized))
                }
                Operand::AnnotatedName(annotated) => Base::Name(
                    Leader::Annotated(AnnotatedType {
                        name: &annotated.name.token,
                        class: &annotated.class,
                    }),
                    Named::Qualident(
                        &annotated.qualident.segments,
                        annotated.qualident.end.as_ref(),
                    ),
                ),
                _ => panic!("{statement}"),
            };

            let start = base.start();

            assert_eq!(&source[start.start..start.end], expected, "{statement}");
        }
    }

    #[test]
    fn when_primary_start_with_each_operand_primary_then_returns_its_first_token() {
        let cases = [
            ("Object a = 1;", "1"),
            ("Object a = -1;", "-"),
            ("Object a = super::m;", "super"),
            ("Object a = int[]::new;", "int"),
            ("Object a = b.C[]::new;", "b"),
            ("Object a = b.C<D>::new;", "b"),
            ("Object a = new B();", "new"),
            ("Object a = switch (b) { default -> 1; };", "switch"),
            ("Object a = (b);", "("),
            ("Object a = b -> b;", "b"),
            ("Object a = (b) -> b;", "("),
            ("Object a = (B b) -> b;", "("),
        ];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).expect("the source parses");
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
            let Operation::Operand(operand) = &assigned.target.condition else {
                panic!("{source}");
            };
            let base = match operand {
                Operand::Headed(head, _) => Base::from(head.as_ref()),
                Operand::Named(named) => named_base(named).expect("a named base").1,
                Operand::Basic(term) => basic(term).1,
                Operand::Parenthesized(parenthesized, _) => {
                    Base::Primary(Primary::Parenthesized(parenthesized))
                }
                Operand::Lambda(lambda, _) => Base::Primary(Primary::Lambda(lambda)),
                _ => panic!("{source}"),
            };
            let Base::Primary(primary) = base else {
                panic!("{source}");
            };

            let start = primary.start();

            assert_eq!(&source[start.start..start.end], expected, "{source}");
        }
    }

    #[test]
    fn when_primary_start_with_a_declared_or_annotated_type_then_returns_its_first_token() {
        let source = "java.util.List a;";
        let unit = crate::parser::parse(source).expect("the source parses");
        let [Item::Member(member)] = unit.unit.items.as_slice() else {
            panic!("{source}");
        };
        let Member::Field(field) = member.as_ref() else {
            panic!("{source}");
        };
        let primaries = [
            Primary::Declared(DeclaredHead::Type(&field.ty)),
            Primary::Annotated(AnnotatedType {
                name: &field.declarators.first.name.token,
                class: &[],
            }),
        ];

        let starts: Vec<&str> = primaries
            .into_iter()
            .map(|primary| primary.start())
            .map(|start| &source[start.start..start.end])
            .collect();

        assert_eq!(starts, ["java", "a"]);
    }

    #[test]
    fn when_qualifying_from_with_each_annotated_qualifier_then_returns_its_shape() {
        let cases = [
            ("@A a.B::m", "names a"),
            ("@A @B super::m", "name super with 0 selectors"),
            ("@A a.B.super::m", "super a . super with 0 selectors"),
            ("@A f().g::m", "name f with 1 selectors"),
            ("@A B<T>::m", "primary B with 0 selectors"),
            ("@A B.class::m", "literal B . class with 0 selectors"),
            ("@A a::m::n", "referenced a with 0 selectors"),
            ("@A this::m", "name this with 0 selectors"),
            ("@A int[]::new", "primary int with 0 selectors"),
            ("@A x -> {}::m", "primary x with 0 selectors"),
            ("@A() (a)[0]::m", "primary ( with 1 selectors"),
        ];
        for (expression, expected) in cases {
            let source = format!("Object x = {expression};");
            let unit = crate::parser::parse(&source).expect("the source parses");
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{expression}");
            };
            let Member::Field(field) = member.as_ref() else {
                panic!("{expression}");
            };
            let Some((_, Initializer::Expression(assigned))) = &field.declarators.first.initializer
            else {
                panic!("{expression}");
            };
            let Operation::Operand(Operand::Annotated(.., split)) = &assigned.target.condition
            else {
                panic!("{expression}");
            };
            let text = |token: &Token| &source[token.start..token.end];

            let qualifying = Qualifying::from(&split.qualifier);

            let described = match qualifying {
                Qualifying::Names(name, _) => format!("names {}", text(name)),
                Qualifying::Selected(rest, base) => {
                    let start = text(base.start());
                    let shape = match base {
                        Base::Name(_, Named::Super { dot, keyword, .. }) => {
                            format!("super {start} {} {}", text(dot), text(keyword))
                        }
                        Base::Name(..) => format!("name {start}"),
                        Base::Literal(.., literal) => format!(
                            "literal {start} {} {}",
                            text(&literal.dot.token),
                            text(&literal.keyword.token)
                        ),
                        Base::Referenced(..) => format!("referenced {start}"),
                        Base::Primary(_) | Base::Classed(..) => format!("primary {start}"),
                    };
                    format!("{shape} with {} selectors", rest.len())
                }
            };

            assert_eq!(described, expected, "{expression}");
        }
    }
}
