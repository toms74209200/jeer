use super::super::builder::{Op, Unformatted};
use super::declarations::NODE;
use super::declared::{DeclaredHead, DeclaredType};
use super::expressions::{self, Argued, Link, lambda_start, operand_start};
use super::selectors::{Base, Leader, Named, Qualifying, Referenced};
use super::types::TYPE_ARGUMENTS;
use super::types::{ClassArguments, Parameters};
use super::types::{TypeAnnotations, annotated_start, base_start};
use super::{
    CLOSE, FILL_SPACE, OPEN_PLUS_FOUR, OPEN_ZERO, PLUS_FOUR, SPACE, SPACE_BREAK, Visitor, ZERO,
};
use crate::lexer::token::{Punct, Token, TokenKind};
use crate::parser::creators::Created;
use crate::parser::creators::{Creator, Instance};
use crate::parser::grammar::Lexeme;
use crate::parser::instanceof;
use crate::parser::lambdas::Lambda;
use crate::parser::modifiers::Annotation;
use crate::parser::names::{Arrayed, BasicTerm, Generic, Read, Typed};
use crate::parser::operators::Operand;
use crate::parser::parens::Parenthesized;
use crate::parser::selectors::{End, Head, Qualident, Qualified, Reference, Rest, SuperSuffix};
use crate::parser::switch::Switch;
use crate::parser::syntax::Node;
use crate::parser::types::{ArgumentType, BaseKind, ClassType, Dimension, Type, TypeArguments};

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
    Type(Vec<(&'a Annotation, &'a Node)>, &'a Type, &'a Node),
    Annotated(TypeAnnotations<'a>, &'a Token, &'a Node),
    Member(
        Box<Ended<'a>>,
        &'a Token,
        TypeAnnotations<'a>,
        &'a Token,
        &'a Node,
    ),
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
        annotations: TypeAnnotations<'a>,
        name: &'a Lexeme,
        node: &'a Node,
        arguments: Option<&'a impl ClassArguments<'a>>,
        arguments_node: impl FnOnce() -> Option<&'a Node>,
    ) -> Result<Ended<'a>, Unformatted> {
        let arguments = match arguments {
            None => None,
            Some(arguments) => Some(arguments.parameters(arguments_node)?),
        };
        let class = match annotations {
            TypeAnnotations::Own([]) => self.select(dot, name),
            TypeAnnotations::Paired(pairs) if pairs.is_empty() => self.select(dot, name),
            annotations => Class::Type(Innermost::Member(
                Box::new(self),
                &dot.token,
                annotations,
                &name.token,
                node,
            )),
        };
        Ok(match arguments {
            None => Ended::Class(class),
            Some(arguments) => Ended::Parameterized(Parameterized { class, arguments }),
        })
    }
}

fn based(operand: &Operand) -> Result<(&[Rest], Base<'_>), Unformatted> {
    match operand {
        Operand::Headed(head, rest) => {
            let base = match head.as_ref() {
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
            };
            Ok((rest, base))
        }
        Operand::Named(named) => {
            let base = match &named.read {
                Read::Qualified(Qualident { segments, end }) => Base::Name(
                    Leader::Name(&named.name.token),
                    Named::Qualident(segments, end.as_ref()),
                ),
                Read::ClassLiteral { fields, literal } => {
                    Base::Literal(&named.name.token, fields, literal)
                }
                Read::Referenced { fields } => {
                    return match named.rest.as_slice() {
                        [Rest::Reference(reference), after @ ..] => Ok((
                            after,
                            Base::Referenced(&named.name.token, fields, reference),
                        )),
                        [] | [Rest::Index(_) | Rest::Dotted(..), ..] => Err(Unformatted::Deferred),
                    };
                }
                Read::Typed {
                    fields,
                    typed:
                        Typed::Array(Arrayed {
                            first,
                            dimensions,
                            suffix: None,
                        }),
                } => Base::Primary(Primary::Type(TypeHead::Array(
                    &named.name.token,
                    fields,
                    first,
                    dimensions,
                ))),
                Read::Typed {
                    fields,
                    typed:
                        Typed::Array(Arrayed {
                            first,
                            dimensions,
                            suffix: Some(literal),
                        }),
                } => Base::Classed(
                    TypeHead::Array(&named.name.token, fields, first, dimensions),
                    literal,
                ),
                Read::Typed {
                    fields,
                    typed:
                        Typed::Generic(Generic {
                            arguments,
                            members,
                            dimensions,
                        }),
                } => Base::Primary(Primary::Type(TypeHead::Generic(
                    &named.name.token,
                    fields,
                    arguments,
                    members,
                    dimensions,
                ))),
            };
            Ok((&named.rest, base))
        }
        Operand::Basic(term) => match term.as_ref() {
            BasicTerm::Primitive {
                keyword,
                dimensions,
                suffix: Some(literal),
                rest,
            } => Ok((
                rest,
                Base::Classed(TypeHead::Basic(keyword, dimensions), literal),
            )),
            BasicTerm::Primitive {
                keyword,
                dimensions,
                suffix: None,
                rest,
            } => Ok((
                rest,
                Base::Primary(Primary::Type(TypeHead::Basic(keyword, dimensions))),
            )),
            BasicTerm::Void {
                keyword,
                literal,
                rest,
            } => Ok((rest, Base::Classed(TypeHead::Basic(keyword, &[]), literal))),
        },
        Operand::Parenthesized(parenthesized, rest) => {
            Ok((rest, Base::Primary(Primary::Parenthesized(parenthesized))))
        }
        Operand::Lambda(lambda, rest) => Ok((rest, Base::Primary(Primary::Lambda(lambda)))),
        Operand::AnnotatedName(annotated) => Ok((
            &annotated.rest,
            Base::Name(
                Leader::Annotated(AnnotatedType {
                    name: &annotated.name.token,
                    class: &annotated.class,
                }),
                Named::Qualident(
                    &annotated.qualident.segments,
                    annotated.qualident.end.as_ref(),
                ),
            ),
        )),
        Operand::Cast(_) | Operand::Annotated(..) | Operand::Prefix(..) | Operand::Postfix(..) => {
            Err(Unformatted::Deferred)
        }
    }
}

impl<'a> Visitor<'a> {
    pub(super) fn typed_operand(
        &mut self,
        operand: &'a Operand,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        match operand {
            Operand::Headed(..)
            | Operand::Named(_)
            | Operand::Basic(_)
            | Operand::Parenthesized(..)
            | Operand::Lambda(..)
            | Operand::AnnotatedName(_) => {
                let (rest, base) = based(operand)?;
                self.typed_selectors(rest, node, &base)
            }
            Operand::Annotated(annotations, operand, ..) => {
                let (rest, base) = based(operand)?;
                let referenced = match (rest.split_last(), base) {
                    (Some((Rest::Reference(reference), before)), base) => Some(Referenced {
                        qualifier: Qualifying::Selected(before, base),
                        reference,
                    }),
                    (None, Base::Referenced(name, fields, reference)) => Some(Referenced {
                        qualifier: Qualifying::Names(name, fields),
                        reference,
                    }),
                    (
                        None,
                        Base::Name(
                            name,
                            Named::Qualident(segments, Some(End::Dotted(dot, qualified))),
                        ),
                    ) => match qualified.as_ref() {
                        Qualified::Super(keyword, SuperSuffix::Reference(reference)) => {
                            Some(Referenced {
                                qualifier: Qualifying::Selected(
                                    &[],
                                    Base::Name(
                                        name,
                                        Named::Super {
                                            segments,
                                            dot: &dot.token,
                                            keyword: &keyword.token,
                                        },
                                    ),
                                ),
                                reference,
                            })
                        }
                        _ => None,
                    },
                    (None, Base::Primary(Primary::SuperReference(keyword, reference))) => {
                        Some(Referenced {
                            qualifier: Qualifying::Selected(
                                &[],
                                Base::Name(
                                    Leader::Name(&keyword.token),
                                    Named::Qualident(&[], None),
                                ),
                            ),
                            reference,
                        })
                    }
                    _ => None,
                }
                .ok_or(Unformatted::Deferred)?;
                self.typed_reference(referenced.reference, node, &|visitor, qualifier| {
                    visitor.typed_annotated_type(
                        annotations,
                        &referenced.qualifier,
                        node,
                        qualifier,
                    )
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
                for inner in node.children.iter().filter_map(NODE) {
                    self.typed_operand(operand, inner)?;
                }
                Ok(())
            }
            Operand::Postfix(operand, operator) => {
                self.builder.add(Op::Sync(operand_start(operand).start))?;
                for inner in node.children.iter().filter_map(NODE) {
                    self.typed_operand(operand, inner)?;
                }
                self.token(&operator.token, ZERO, None)
            }
            Operand::Cast(cast) => {
                self.builder.add(Op::Sync(cast.open.token.start))?;
                let parts: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.token(&cast.open.token, ZERO, None)?;
                if !cast.bounds.is_empty() {
                    self.builder.add(OPEN_PLUS_FOUR)?;
                }
                for ty in parts.iter().take(1) {
                    self.typed_argument_type(cast.ty.as_ref(), ty)?;
                }
                for ((amp, bound), ty) in cast.bounds.iter().zip(parts.iter().skip(1)) {
                    self.builder.add(FILL_SPACE)?;
                    self.token(&amp.token, ZERO, None)?;
                    self.builder.add(SPACE)?;
                    self.typed_argument_type(bound.as_ref(), ty)?;
                }
                if !cast.bounds.is_empty() {
                    self.builder.add(CLOSE)?;
                }
                self.token(&cast.close.token, ZERO, None)?;
                self.builder.add(SPACE_BREAK)?;
                for operand in parts.iter().skip(1 + cast.bounds.len()) {
                    self.typed_operand(&cast.operand, operand)?;
                }
                self.builder.add(CLOSE)
            }
        }
    }

    pub(super) fn typed_class_creation<A: ClassArguments<'a>>(
        &mut self,
        new: &'a Lexeme,
        explicit: &'a Option<TypeArguments<ArgumentType>>,
        instance: &'a Instance<A>,
        parts: &[&'a Node],
        enclosing: &dyn Fn(&mut Visitor<'a>) -> Result<(), Unformatted>,
    ) -> Result<(), Unformatted> {
        self.builder.add(OPEN_ZERO)?;
        enclosing(self)?;
        self.token(&new.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        for (explicit, type_arguments) in explicit.iter().zip(parts) {
            self.typed_type_argument_list(explicit, type_arguments, OPEN_PLUS_FOUR)?;
        }
        let generic = explicit.iter().count();
        for (created, arguments) in parts
            .iter()
            .skip(generic)
            .zip(parts.iter().skip(generic + 1))
            .take(1)
        {
            let argued = Argued::Typed(&instance.call, arguments);
            if instance.body.is_some() {
                self.do_not_hug(&argued)?;
            }
            self.builder.add(Op::Sync(
                annotated_start(&instance.annotations, &instance.class.name.lexeme).start,
            ))?;
            self.typed_class(
                TypeAnnotations::Own(&instance.annotations),
                &instance.class,
                created,
            )?;
            self.arguments(&argued, PLUS_FOUR, ZERO)?;
        }
        self.builder.add(CLOSE)?;
        for (body, body_node) in instance.body.iter().zip(parts.iter().skip(generic + 2)) {
            self.typed_class_body(body, body_node)?;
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
            Ended::Class(Class::Type(Innermost::Type(annotations, ty, node))) => {
                let first = ty
                    .dimensions
                    .first()
                    .map(|dimension| dimension.annotations.as_slice());
                let start = match (annotations.first(), first) {
                    (Some((annotation, _)), None | Some([_, ..])) => &annotation.at.token,
                    (None, _) | (Some(_), Some([])) => base_start(&ty.base),
                };
                self.builder.add(Op::Sync(start.start))?;
                self.type_annotations(TypeAnnotations::Paired(annotations), node)?;
                self.typed_type(ty, node)
            }
            Ended::Class(Class::Type(Innermost::Annotated(annotations, name, node))) => {
                self.type_annotations(annotations, node)?;
                self.token(name, ZERO, None)
            }
            Ended::Class(Class::Type(Innermost::Member(
                qualifier,
                dot,
                annotations,
                name,
                node,
            ))) => {
                self.parameterized_type(*qualifier, start)?;
                self.token(dot, ZERO, None)?;
                self.type_annotations(annotations, node)?;
                self.token(name, ZERO, None)
            }
            Ended::Class(Class::Selected(selected)) => self.dotted(
                Some(*selected.head),
                selected.links.into_iter().chain([selected.last]).collect(),
                start,
            ),
            Ended::Parameterized(Parameterized {
                class,
                arguments: Parameters::Listed(arguments, arguments_node),
            }) => {
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.parameterized_type(Ended::Class(class), start)?;
                arguments.typed_arguments(self, arguments_node)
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
        annotations: Vec<(&'a Annotation, &'a Node)>,
        ty: &'a Type,
        arguments: Option<&'a TypeArguments>,
        selected: &'a [instanceof::Selected],
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        let depth = match (arguments, &ty.base.kind, ty.dimensions.as_slice(), selected) {
            (None, BaseKind::Primitive(_), [], [_, ..]) => selected.len(),
            (_, _, _, _) => selected.len() + 1,
        };
        let levels: Vec<&'a Node> =
            std::iter::successors(Some(node), |level| level.children.iter().find_map(NODE))
                .take(depth)
                .collect();
        let (base, _) = levels.split_last().ok_or(Unformatted::Deferred)?;
        let start = match annotations.first() {
            Some((annotation, _)) => &annotation.at.token,
            None => base_start(&ty.base),
        };
        let first = match arguments {
            Some(arguments) => Ended::Parameterized(Parameterized {
                class: Class::Type(Innermost::Type(
                    annotations,
                    ty,
                    base.children
                        .iter()
                        .find_map(NODE)
                        .ok_or(Unformatted::Deferred)?,
                )),
                arguments: arguments
                    .parameters(|| base.children.iter().find_map(TYPE_ARGUMENTS))?,
            }),
            None => Ended::Class(Class::Type(Innermost::Type(annotations, ty, base))),
        };
        let ended = selected
            .iter()
            .zip(levels.iter().take(selected.len()).rev())
            .try_fold(first, |ended, (member, level)| {
                ended.member(
                    &member.dot,
                    TypeAnnotations::Own(&member.type_annotations),
                    &member.name,
                    level,
                    member.arguments.as_ref(),
                    || level.children.iter().find_map(TYPE_ARGUMENTS),
                )
            })?;
        self.parameterized_type(ended, start.start)
    }

    pub(super) fn typed_class<A: ClassArguments<'a>>(
        &mut self,
        annotations: TypeAnnotations<'a>,
        class: &'a ClassType<A>,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        let mut nodes = node.children.iter().filter_map(NODE);
        let pairs = match annotations {
            TypeAnnotations::Own(own) => own.iter().zip(nodes.by_ref()).collect(),
            TypeAnnotations::Paired(pairs) => pairs,
        };
        let name = &class.name.lexeme.token;
        let start = match pairs.first() {
            Some((annotation, _)) => annotation.at.token.start,
            None => name.start,
        };
        let head = match pairs.is_empty() {
            true => Class::Names(name, Vec::new()),
            false => Class::Type(Innermost::Annotated(
                TypeAnnotations::Paired(pairs),
                name,
                node,
            )),
        };
        self.class_members(head, class, nodes, node, start)
    }

    pub(super) fn class_members<A: ClassArguments<'a>>(
        &mut self,
        head: Class<'a>,
        class: &'a ClassType<A>,
        mut nodes: impl Iterator<Item = &'a Node>,
        node: &'a Node,
        start: usize,
    ) -> Result<(), Unformatted> {
        let first = match &class.arguments {
            None => Ended::Class(head),
            Some(arguments) => Ended::Parameterized(Parameterized {
                class: head,
                arguments: arguments.parameters(|| nodes.next())?,
            }),
        };
        let ended = class.members.iter().try_fold(first, |ended, member| {
            let annotations =
                TypeAnnotations::Paired(member.annotations.iter().zip(nodes.by_ref()).collect());
            ended.member(
                &member.dot,
                annotations,
                &member.name,
                node,
                member.arguments.as_ref(),
                || nodes.next(),
            )
        })?;
        self.parameterized_type(ended, start)
    }

    pub(super) fn typed_head(
        &mut self,
        primary: &Primary<'a>,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        match *primary {
            Primary::Literal(literal) => {
                self.builder.add(Op::Sync(literal.token.start))?;
                self.token(&literal.token, ZERO, None)
            }
            Primary::Switch(switch) => {
                self.builder.add(Op::Sync(switch.keyword.token.start))?;
                for (selector, block) in node
                    .children
                    .iter()
                    .filter_map(NODE)
                    .zip(node.children.iter().filter_map(NODE).skip(1))
                    .take(1)
                {
                    self.typed_switch(switch, selector, block)?;
                }
                Ok(())
            }
            Primary::Created(creator) => match &creator.created {
                Created::Class(instance) => {
                    self.builder.add(Op::Sync(creator.new.token.start))?;
                    let parts: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
                    self.typed_class_creation(
                        &creator.new,
                        &creator.arguments,
                        instance,
                        &parts,
                        &|_| Ok(()),
                    )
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
                    node,
                ),
                Created::Sized {
                    base,
                    first,
                    more,
                    empty,
                } => self.typed_sized_array((&creator.new, base), (first, more), empty, node),
            },
            Primary::SuperReference(keyword, reference) => {
                self.typed_reference(reference, node, &|visitor, _| {
                    visitor.builder.add(Op::Sync(keyword.token.start))?;
                    visitor.token(&keyword.token, ZERO, None)
                })
            }
            Primary::Lambda(lambda) => self.typed_lambda(lambda, node),
            Primary::Declared(head) => self.typed_type_or_void(DeclaredType::Selected(head), node),
            Primary::Annotated(annotated) => {
                self.builder.add(Op::Sync(annotated.name.start))?;
                self.typed_annotated_member_select(annotated, node)
            }
            Primary::Parenthesized(parenthesized) => {
                self.token(&parenthesized.open.token, ZERO, None)?;
                for inner in node.children.iter().filter_map(NODE) {
                    self.typed_expression(&parenthesized.expression, inner)?;
                }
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
                self.typed_dimensions(dimensions, node)?;
                self.builder.add(CLOSE)
            }
            Primary::Type(TypeHead::Array(name, fields, first, dimensions)) => {
                self.builder.add(Op::Sync(name.start))?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.typed_names(name, fields.iter().map(|(dot, field)| (dot, field)))?;
                self.typed_dimensions(std::iter::once(first).chain(dimensions), node)?;
                self.builder.add(CLOSE)
            }
            Primary::Type(TypeHead::Generic(name, fields, arguments, members, [])) => {
                let mut nodes = node.children.iter().filter_map(TYPE_ARGUMENTS);
                let first = Parameterized {
                    class: Class::Names(
                        name,
                        fields.iter().map(|(dot, field)| (dot, field)).collect(),
                    ),
                    arguments: arguments.parameters(|| nodes.next())?,
                };
                let ended = members.iter().try_fold(
                    Ended::Parameterized(first),
                    |ended, (dot, (member, member_arguments))| {
                        let selected = ended.select(dot, member);
                        match member_arguments {
                            None => Ok(Ended::Class(selected)),
                            Some(member_arguments) => Ok(Ended::Parameterized(Parameterized {
                                class: selected,
                                arguments: member_arguments.parameters(|| nodes.next())?,
                            })),
                        }
                    },
                )?;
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
                for class in node.children.iter().filter_map(NODE).take(1) {
                    self.typed_head(
                        &Primary::Type(TypeHead::Generic(name, fields, arguments, members, &[])),
                        class,
                    )?;
                }
                self.typed_dimensions(dimensions, node)?;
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
    use super::{AnnotatedType, Primary, based};
    use crate::gjf::visitor::declared::DeclaredHead;
    use crate::gjf::visitor::selectors::Base;
    use crate::parser::blocks::{BlockStatement, Executable, Statement};
    use crate::parser::compilation_unit::Item;
    use crate::parser::declarations::{Body, Initializer, Member};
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
            let Ok((_, base)) = based(operand) else {
                panic!("{statement}");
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
            let Ok((_, Base::Primary(primary))) = based(operand) else {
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
}
