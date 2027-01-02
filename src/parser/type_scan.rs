use std::ops::ControlFlow;

use super::blocks::{
    self, Block, BlockStatement, EmbeddedStatement, Executable, ForInit, ForUpdate, LocalVariable,
    Resource, Statement, StatementExpressions,
};
use super::case_labels::CaseLabel;
use super::continued::{Conditioning, Enclosing, Operated};
use super::control::{Catch, Handled, Simple};
use super::creators::{ArrayInitializer, Created, Creator, Elements, Inner, Instance};
use super::declarations::{
    Body, Declarator, DimensionsOrQualifier, Initializer, LocalDeclarators, Member, Parameter,
    Returns,
};
use super::grammar::Lexeme;
use super::instanceof::{Target, TestedType, TypeRest};
use super::lambdas::{self, Lambda, Parameters};
use super::modifiers::{
    self, Annotation, AnnotationArguments, Argument, ElementValue, Modifier, Modifiers,
};
use super::names::{Arrayed, BasicTerm, Generic, Read, Typed};
use super::operators::{Assigned, Branches, Conditioned, Operand, Operation};
use super::patterns::Pattern;
use super::selectors::{
    Call, Dotted, End, Explicit, Head, Index, Qualident, Qualified, Reference, Rest, Select,
    SuperSuffix,
};
use super::switch::{Entry, Label, RuleBody, SwitchBlock};
use super::type_declarations::{Clause, EnumItem, Form, TypeDeclaration, TypeParameters};
use super::types::{
    Annotated, ArgumentType, Base, BaseKind, CreatorArguments, Dimension, TypeOrVoid, Unrestricted,
    annotated_dimension,
};

enum Node<'t> {
    Annotated(usize),
    Type(&'t TestedType),
    Annotation(&'t Annotation),
    Value(&'t ElementValue),
    Assigned(&'t Assigned),
    Conditioned(&'t Conditioned),
    Branches(&'t Branches),
    Operation(&'t Operation),
    Operand(&'t Operand),
    Head(&'t Head),
    Target(&'t Target),
    Pattern(&'t Pattern),
    Lambda(&'t Lambda),
    Initializer(&'t Initializer),
    Switch(&'t SwitchBlock),
    Block(&'t Block),
    BlockStatement(&'t BlockStatement),
    Embedded(&'t EmbeddedStatement),
    Variable(&'t LocalVariable),
    Resource(&'t Resource),
    Catch(&'t Catch),
    Declaration(&'t TypeDeclaration),
    Member(&'t Member),
}

enum Step<'t> {
    Call(Option<&'t Explicit>, &'t Call),
    Index(&'t Index),
    Reference(&'t Reference),
    Created(&'t Inner),
}

pub(super) fn annotated_type(ty: &TestedType) -> Option<usize> {
    let scan =
        std::iter::repeat(()).try_fold(vec![Node::Type(ty)], |mut pending, ()| {
            match pending.pop().map(below) {
                None => ControlFlow::Break(None),
                Some(ControlFlow::Break(at)) => ControlFlow::Break(Some(at)),
                Some(ControlFlow::Continue(nodes)) => {
                    pending.extend(nodes.into_iter().rev());
                    ControlFlow::Continue(pending)
                }
            }
        });
    scan.break_value().flatten()
}

fn below<'t>(node: Node<'t>) -> ControlFlow<usize, Vec<Node<'t>>> {
    let dimensions = |read: &'t DimensionsOrQualifier| match read {
        DimensionsOrQualifier::Dimensions(dimensions) => dimensions.as_slice(),
        DimensionsOrQualifier::Qualifier(_) => &[],
    };
    let initialized = |declarator: &'t Declarator| {
        declarator
            .initializer
            .iter()
            .map(|(_, initializer)| Node::Initializer(initializer))
    };
    let declarators = |first: &'t Declarator, rest: &'t [(Lexeme, Declarator)]| {
        initialized(first).chain(rest.iter().flat_map(move |(_, declarator)| {
            declared(None, &declarator.dimensions, None).chain(initialized(declarator))
        }))
    };
    let parameterized = |parameters: Option<&'t TypeParameters>| {
        parameters
            .into_iter()
            .flat_map(|parameters| {
                std::iter::once(&parameters.first)
                    .chain(parameters.rest.iter().map(|(_, parameter)| parameter))
            })
            .flat_map(|parameter| {
                let bounds = parameter.bound.iter().flat_map(|bound| {
                    std::iter::once(&bound.first).chain(bound.rest.iter().map(|(_, ty)| ty))
                });
                parameter
                    .annotations
                    .iter()
                    .map(Node::Annotation)
                    .chain(bounds.filter_map(Annotated::annotated).map(Node::Annotated))
            })
    };
    let listed = |clause: &'t Option<Clause<TypeOrVoid>>| {
        clause
            .iter()
            .flat_map(|clause| {
                std::iter::once(&clause.first).chain(clause.rest.iter().map(|(_, ty)| ty))
            })
            .filter_map(Annotated::annotated)
            .map(Node::Annotated)
    };
    let nodes: Vec<Node> = match node {
        Node::Annotated(at) => return ControlFlow::Break(at),
        Node::Type(TestedType::Void(_)) => Vec::new(),
        Node::Type(TestedType::Type {
            ty: Unrestricted(ty),
            arguments,
            rest,
            referenced,
        }) => {
            let annotated = rest
                .annotated(None, ty, arguments.as_deref())
                .map(Node::Annotated);
            let steps = referenced.iter().flat_map(|referenced| &referenced.rest);
            let (enclosings, branches, value) = match referenced
                .as_ref()
                .and_then(|referenced| referenced.continued.as_deref())
            {
                None => (Vec::new(), None, None),
                Some(Operated::Conditioned(Conditioning::Stepped(first, rest, forks), value)) => (
                    std::iter::once(first).chain(rest).collect(),
                    forks.as_ref(),
                    value.as_ref(),
                ),
                Some(Operated::Conditioned(Conditioning::Branched(forks), value)) => {
                    (Vec::new(), Some(forks), value.as_ref())
                }
                Some(Operated::Assigned(value)) => (Vec::new(), None, Some(value)),
            };
            stepped(
                annotated.into_iter().collect(),
                steps.filter_map(selected).collect(),
            )
            .into_iter()
            .chain(enclosings.into_iter().map(|enclosing| match enclosing {
                Enclosing::Binary(_, operation) => Node::Operation(operation),
                Enclosing::TypeTest(_, target) => Node::Target(target),
            }))
            .chain(branches.map(Node::Branches))
            .chain(value.map(|(_, value)| Node::Assigned(value)))
            .collect()
        }
        Node::Annotation(annotation) => match &annotation.arguments {
            AnnotationArguments::Bare | AnnotationArguments::Unclosed(_) => Vec::new(),
            AnnotationArguments::Closed(arguments) => arguments
                .listed
                .iter()
                .flat_map(|(first, rest)| {
                    std::iter::once(first).chain(rest.iter().map(|(_, argument)| argument))
                })
                .map(|argument| match argument {
                    Argument::Pair { value, .. } | Argument::Value(value) => Node::Value(value),
                })
                .collect(),
        },
        Node::Value(ElementValue::Annotation(annotation)) => vec![Node::Annotation(annotation)],
        Node::Value(ElementValue::Expression(expression)) => {
            vec![Node::Conditioned(expression)]
        }
        Node::Value(ElementValue::Array { elements, .. }) => match elements {
            modifiers::Elements::Empty | modifiers::Elements::Comma(_) => Vec::new(),
            modifiers::Elements::Values { first, rest, .. } => std::iter::once(first.as_ref())
                .chain(rest.iter().map(|(_, value)| value))
                .map(Node::Value)
                .collect(),
        },
        Node::Assigned(assigned) => std::iter::once(Node::Conditioned(&assigned.target))
            .chain(
                assigned
                    .value
                    .iter()
                    .map(|(_, value)| Node::Assigned(value)),
            )
            .collect(),
        Node::Conditioned(conditioned) => std::iter::once(Node::Operation(&conditioned.condition))
            .chain(conditioned.branches.iter().map(Node::Branches))
            .collect(),
        Node::Branches(branches) => vec![
            Node::Assigned(&branches.then),
            Node::Conditioned(&branches.otherwise),
        ],
        Node::Operation(Operation::Operand(operand)) => vec![Node::Operand(operand)],
        Node::Operation(Operation::Binary(left, _, _, right)) => {
            vec![Node::Operation(left), Node::Operation(right)]
        }
        Node::Operation(Operation::TypeTest(operand, _, target)) => {
            vec![Node::Operation(operand), Node::Target(target)]
        }
        Node::Operand(operand) => {
            let (base, rest): (Vec<Node>, &[Rest]) = match operand {
                Operand::Lambda(lambda, rest) => (vec![Node::Lambda(lambda)], rest),
                Operand::Cast(cast) => (
                    std::iter::once(&cast.ty)
                        .chain(cast.bounds.iter().map(|(_, ty)| ty))
                        .filter_map(|ty| ty.0.annotated())
                        .map(Node::Annotated)
                        .chain([Node::Operand(&cast.operand)])
                        .collect(),
                    &[],
                ),
                Operand::Named(named) => (self::read(&named.read), &named.rest),
                Operand::Basic(basic) => match basic.as_ref() {
                    BasicTerm::Primitive {
                        dimensions, rest, ..
                    } => (
                        annotated_dimension(None, dimensions)
                            .map(Node::Annotated)
                            .into_iter()
                            .collect(),
                        rest,
                    ),
                    BasicTerm::Void { rest, .. } => (Vec::new(), rest),
                },
                Operand::Parenthesized(parenthesized, rest) => {
                    (vec![Node::Assigned(&parenthesized.expression)], rest)
                }
                Operand::Headed(head, rest) => (vec![Node::Head(head)], rest),
                Operand::Annotated(reference) => {
                    (vec![Node::Annotated(reference.annotations.0.at.at)], &[])
                }
                Operand::AnnotatedName(named) => (
                    stepped(
                        named
                            .class
                            .iter()
                            .rev()
                            .find_map(|(_, (annotations, _))| annotations.first())
                            .map(|annotation| Node::Annotated(annotation.at.at))
                            .into_iter()
                            .collect(),
                        qualified(&named.qualident).into_iter().collect(),
                    ),
                    &named.rest,
                ),
                Operand::Prefix(_, operand) | Operand::Postfix(operand, _) => {
                    (vec![Node::Operand(operand)], &[])
                }
            };
            stepped(base, rest.iter().filter_map(selected).collect())
        }
        Node::Head(head) => match head {
            Head::Literal(_) | Head::Negative(..) | Head::This(_, None) => Vec::new(),
            Head::This(_, Some(call)) => passed(call).collect(),
            Head::Super(_, suffix) => stepped(Vec::new(), supered(suffix).into_iter().collect()),
            Head::Created(creator) => created(creator),
            Head::Invocation {
                arguments, call, ..
            } => stepped(Vec::new(), vec![Step::Call(Some(arguments), call)]),
            Head::Switch(switch) => vec![
                Node::Assigned(&switch.selector.expression),
                Node::Switch(&switch.block),
            ],
        },
        Node::Target(Target::Type(tested)) => {
            match (tested.modifiers.modifiers.first(), &tested.ty) {
                (
                    Some(Modifier::Annotation(annotation)),
                    TestedType::Type {
                        ty: Unrestricted(ty),
                        arguments,
                        rest,
                        ..
                    },
                ) => rest
                    .annotated(Some(annotation), ty, arguments.as_deref())
                    .map(Node::Annotated)
                    .into_iter()
                    .collect(),
                (Some(Modifier::Annotation(annotation)), TestedType::Void(_)) => {
                    vec![Node::Annotated(annotation.at.at)]
                }
                (Some(Modifier::Keyword(_)) | None, ty) => vec![Node::Type(ty)],
            }
        }
        Node::Target(Target::Binding(tested, _)) => declared(Some(&tested.modifiers), &[], None)
            .chain([Node::Type(&tested.ty)])
            .collect(),
        Node::Target(Target::Record(_, components))
        | Node::Pattern(Pattern::Record { components, .. }) => components
            .listed
            .iter()
            .flat_map(|(first, rest)| {
                std::iter::once(first).chain(rest.iter().map(|(_, pattern)| pattern))
            })
            .map(Node::Pattern)
            .collect(),
        Node::Pattern(Pattern::Any { .. }) => Vec::new(),
        Node::Pattern(Pattern::Binding {
            modifiers,
            ty,
            rest,
            ..
        }) => declared(Some(modifiers), &[], varied(ty, rest, &[])).collect(),
        Node::Lambda(lambda) => {
            let parameters: Vec<Node> = match &lambda.parameters {
                Parameters::Single(_) => Vec::new(),
                Parameters::Implicit(enclosed) => std::iter::once(&enclosed.listed.0)
                    .chain(enclosed.listed.1.iter().map(|(_, parameter)| parameter))
                    .filter_map(|parameter| annotated_dimension(None, &parameter.dimensions))
                    .map(Node::Annotated)
                    .collect(),
                Parameters::Explicit(declarations) => declarations
                    .listed
                    .iter()
                    .flat_map(|(_, (first, rest))| {
                        std::iter::once(first).chain(rest.iter().map(|(_, parameter)| parameter))
                    })
                    .flat_map(|parameter| {
                        let varargs = match &parameter.varargs {
                            Some((annotations, _)) => annotations.as_slice(),
                            None => &[],
                        };
                        declared(
                            Some(&parameter.modifiers),
                            dimensions(&parameter.dimensions),
                            varied(&parameter.declared, &parameter.rest, varargs),
                        )
                    })
                    .collect(),
            };
            parameters
                .into_iter()
                .chain([match &lambda.body {
                    lambdas::Body::Block(block) => Node::Block(block),
                    lambdas::Body::Expression(expression) => Node::Assigned(expression),
                }])
                .collect()
        }
        Node::Initializer(Initializer::Expression(expression)) => {
            vec![Node::Assigned(expression)]
        }
        Node::Initializer(Initializer::Array(array)) => elements(array).collect(),
        Node::Switch(block) => block
            .entries
            .iter()
            .flat_map(|entry| {
                let (label, body): (&Label, Vec<Node>) = match entry {
                    Entry::Rule { label, body, .. } => (
                        label,
                        vec![match body {
                            RuleBody::Block(block) => Node::Block(block),
                            RuleBody::Throw(thrown) => Node::Assigned(&thrown.value),
                            RuleBody::Expression { expression, .. } => {
                                Node::Assigned(&expression.0)
                            }
                            RuleBody::Value { value, .. } => Node::Assigned(value),
                        }],
                    ),
                    Entry::Group {
                        label, statements, ..
                    } => (label, statements.iter().map(Node::BlockStatement).collect()),
                };
                let (labels, guard) = match label {
                    Label::Default(_) => (None, None),
                    Label::Case { labels, guard, .. } => (Some(labels), guard.as_ref()),
                };
                labels
                    .into_iter()
                    .flat_map(|labels| {
                        std::iter::once(&labels.first)
                            .chain(labels.rest.iter().map(|(_, label)| label))
                    })
                    .filter_map(|label| match label {
                        CaseLabel::Default(_) => None,
                        CaseLabel::Null(constant) | CaseLabel::Constant(constant) => {
                            Some(Node::Assigned(constant))
                        }
                        CaseLabel::Pattern(pattern) => Some(Node::Pattern(pattern)),
                    })
                    .chain(guard.map(|guard| Node::Assigned(&guard.condition)))
                    .chain(body)
            })
            .collect(),
        Node::Block(block) => block.statements.iter().map(Node::BlockStatement).collect(),
        Node::BlockStatement(BlockStatement::Simple(simple))
        | Node::Embedded(EmbeddedStatement::Simple(simple)) => statement(simple),
        Node::BlockStatement(BlockStatement::Read(Statement::Class { declaration, .. }))
        | Node::Member(Member::Type(declaration)) => vec![Node::Declaration(declaration)],
        Node::BlockStatement(BlockStatement::Read(Statement::Variable { variable, .. })) => {
            vec![Node::Variable(variable)]
        }
        Node::BlockStatement(BlockStatement::Read(Statement::Executable(executable)))
        | Node::Embedded(EmbeddedStatement::Executable(executable)) => vec![match executable {
            Executable::Labeled(labeled) => Node::Embedded(&labeled.statement),
            Executable::Expression { expression, .. } => Node::Assigned(&expression.0),
        }],
        Node::Variable(variable) => {
            let modifiers = match &variable.modifiers {
                blocks::Modifiers::Absent => None,
                blocks::Modifiers::Read(modifiers) => Some(modifiers),
            };
            let (first, rest): (_, &[_]) = match &variable.declarators {
                LocalDeclarators::Listed(declarators) => (&declarators.first, &declarators.rest),
                LocalDeclarators::Bare(declarator) => (declarator, &[]),
            };
            declared(modifiers, &first.dimensions, variable.ty.annotated())
                .chain(declarators(first, rest))
                .collect()
        }
        Node::Resource(Resource::Variable(variable)) => vec![Node::Variable(variable)],
        Node::Resource(Resource::Expression(expression)) => vec![Node::Assigned(expression)],
        Node::Resource(Resource::Type(class)) => class
            .annotated(None)
            .map(Node::Annotated)
            .into_iter()
            .collect(),
        Node::Catch(catch) => declared(
            Some(&catch.modifiers),
            dimensions(&catch.dimensions),
            std::iter::once(&catch.first)
                .chain(catch.rest.iter().map(|(_, ty)| ty))
                .find_map(|ty| ty.0.annotated()),
        )
        .chain([Node::Block(&catch.body)])
        .collect(),
        Node::Declaration(declaration) => {
            let modifiers = declared(Some(&declaration.modifiers), &[], None);
            let rest: Vec<Node> = match &declaration.form {
                Form::Class {
                    parameters,
                    extends,
                    implements,
                    body,
                    ..
                } => parameterized(parameters.as_ref())
                    .chain(
                        extends
                            .iter()
                            .filter_map(|superclass| superclass.ty.annotated())
                            .map(Node::Annotated),
                    )
                    .chain(listed(implements))
                    .chain(body.members.iter().map(Node::Member))
                    .collect(),
                Form::Interface {
                    parameters,
                    extends,
                    body,
                    ..
                } => parameterized(parameters.as_ref())
                    .chain(listed(extends))
                    .chain(body.members.iter().map(Node::Member))
                    .collect(),
                Form::Enum { implements, body } => listed(implements)
                    .chain(body.items.iter().flat_map(|item| {
                        match item {
                            EnumItem::Separator(_) => Vec::new(),
                            EnumItem::Member(member) => vec![Node::Member(member)],
                            EnumItem::Constant(constant) => constant
                                .annotations
                                .iter()
                                .map(Node::Annotation)
                                .chain(constant.arguments.iter().flat_map(passed))
                                .chain(
                                    constant
                                        .body
                                        .iter()
                                        .flat_map(|body| &body.members)
                                        .map(Node::Member),
                                )
                                .collect(),
                        }
                    }))
                    .collect(),
                Form::Record {
                    parameters,
                    header,
                    implements,
                    body,
                } => parameterized(parameters.as_ref())
                    .chain(listed(implements))
                    .chain(
                        header
                            .components
                            .iter()
                            .flat_map(|(first, rest)| {
                                std::iter::once(first)
                                    .chain(rest.iter().map(|(_, component)| component))
                            })
                            .flat_map(|component| {
                                declared(
                                    Some(&component.modifiers),
                                    dimensions(&component.dimensions),
                                    varied(
                                        &component.ty,
                                        &component.rest,
                                        component.annotations.as_slice(),
                                    ),
                                )
                            }),
                    )
                    .chain(body.members.iter().map(Node::Member))
                    .collect(),
            };
            modifiers.chain(rest).collect()
        }
        Node::Member(Member::Empty(_)) => Vec::new(),
        Node::Member(Member::Initializer { block, .. }) => vec![Node::Block(block)],
        Node::Member(Member::Compact {
            modifiers,
            parameters,
            block,
            ..
        }) => declared(Some(modifiers), &[], None)
            .chain(parameterized(parameters.as_deref()))
            .chain([Node::Block(block)])
            .collect(),
        Node::Member(Member::Field(field)) => declared(
            Some(&field.modifiers),
            &field.declarators.first.dimensions,
            field.ty.annotated(),
        )
        .chain(declarators(
            &field.declarators.first,
            &field.declarators.rest,
        ))
        .collect(),
        Node::Member(Member::Method(method)) => {
            let (annotations, returned): (&[Annotation], _) = match &method.returns {
                Returns::Constructor => (&[], None),
                Returns::Void { annotations, .. }
                | Returns::Value(ArgumentType {
                    ty: TypeOrVoid::Void { annotations, .. },
                    ..
                }) => (annotations, None),
                Returns::Value(ArgumentType {
                    ty: TypeOrVoid::Type(ty),
                    rest,
                }) => (&ty.base.annotations, rest.annotated(None, ty, None)),
            };
            let formals = method.formals.parameters.iter().flat_map(|(first, rest)| {
                std::iter::once(first).chain(rest.iter().map(|(_, parameter)| parameter))
            });
            let throws = method.throws.iter().flat_map(|(_, first, rest)| {
                std::iter::once(first).chain(rest.iter().map(|(_, ty)| ty))
            });
            declared(Some(&method.modifiers), &[], None)
                .chain(annotations.iter().map(Node::Annotation))
                .chain(declared(None, &method.dimensions, returned))
                .chain(parameterized(method.parameters.as_ref()))
                .chain(formals.flat_map(|parameter| match parameter {
                    Parameter::Formal {
                        modifiers,
                        ty,
                        rest,
                        annotations,
                        dimensions,
                        ..
                    } => declared(
                        Some(modifiers),
                        dimensions,
                        varied(ty, rest, annotations.as_slice()),
                    ),
                    Parameter::Receiver {
                        modifiers,
                        ty,
                        rest,
                        ..
                    } => declared(Some(modifiers), &[], varied(ty, rest, &[])),
                }))
                .chain(
                    throws
                        .filter_map(|ty| ty.annotated(ty.base.annotations.first()))
                        .map(Node::Annotated),
                )
                .chain(match &method.body {
                    Body::Block(block) => Some(Node::Block(block)),
                    Body::Default { value, .. } => Some(Node::Value(value)),
                    Body::Abstract(_) => None,
                })
                .collect()
        }
    };
    ControlFlow::Continue(nodes)
}

fn passed<'t>(call: &'t Call) -> impl Iterator<Item = Node<'t>> {
    let listed = call.listed.iter().flat_map(|(first, rest)| {
        std::iter::once(first.as_ref()).chain(rest.iter().map(|(_, argument)| argument))
    });
    listed.map(Node::Assigned)
}

fn instantiated<'t, A: Annotated>(
    arguments: Option<&'t Explicit>,
    instance: &'t Instance<A>,
) -> Vec<Node<'t>> {
    let ty = arguments
        .and_then(Annotated::annotated)
        .or_else(|| instance.class.annotated(instance.annotations.first()));
    let members = instance.body.iter().flat_map(|body| &body.members);
    ty.map(Node::Annotated)
        .into_iter()
        .chain(passed(&instance.call))
        .chain(members.map(Node::Member))
        .collect()
}

fn invoked<'t>(select: &'t Select) -> Option<Step<'t>> {
    match select {
        Select::Field(_) => None,
        Select::Invoked(invoked) => Some(Step::Call(invoked.arguments.as_ref(), &invoked.call)),
    }
}

fn supered<'t>(suffix: &'t SuperSuffix) -> Option<Step<'t>> {
    match suffix {
        SuperSuffix::Call(call) => Some(Step::Call(None, call)),
        SuperSuffix::Reference(reference) => Some(Step::Reference(reference)),
        SuperSuffix::Select(_, select) => invoked(select),
    }
}

fn selected<'t>(rest: &'t Rest) -> Option<Step<'t>> {
    match rest {
        Rest::Index(index) => Some(Step::Index(index)),
        Rest::Reference(reference) => Some(Step::Reference(reference)),
        Rest::Dotted(_, Dotted::Super(_, call)) => Some(Step::Call(None, call)),
        Rest::Dotted(_, Dotted::Created(created)) => Some(Step::Created(created)),
        Rest::Dotted(_, Dotted::Select(select)) => invoked(select),
    }
}

fn qualified<'t>(qualident: &'t Qualident) -> Option<Step<'t>> {
    match qualident.end.as_ref()? {
        End::Call(call) => Some(Step::Call(None, call)),
        End::Index(index) => Some(Step::Index(index)),
        End::Dotted(_, qualified) => match qualified.as_ref() {
            Qualified::Class(_) | Qualified::This(_) => None,
            Qualified::Super(_, suffix) => supered(suffix),
            Qualified::Created(created) => Some(Step::Created(created)),
            Qualified::Invoked(invoked) => {
                Some(Step::Call(invoked.arguments.as_ref(), &invoked.call))
            }
        },
    }
}

fn stepped<'t>(base: Vec<Node<'t>>, steps: Vec<Step<'t>>) -> Vec<Node<'t>> {
    let typed = |arguments: Option<&'t Explicit>| {
        arguments
            .and_then(Annotated::annotated)
            .map(Node::Annotated)
    };
    let called: Vec<Node> = steps
        .iter()
        .rev()
        .filter_map(|step| match step {
            Step::Call(arguments, _) => typed(*arguments),
            Step::Index(_) | Step::Reference(_) | Step::Created(_) => None,
        })
        .collect();
    let applied = steps.into_iter().flat_map(|step| match step {
        Step::Call(_, call) => passed(call).collect(),
        Step::Index(index) => vec![Node::Assigned(&index.index)],
        Step::Reference(reference) => typed(reference.arguments.as_ref()).into_iter().collect(),
        Step::Created(created) => instantiated(created.arguments.as_ref(), &created.instance),
    });
    called.into_iter().chain(base).chain(applied).collect()
}

fn declared<'t>(
    modifiers: Option<&'t Modifiers>,
    dimensions: &'t [Dimension],
    ty: Option<usize>,
) -> impl Iterator<Item = Node<'t>> {
    let annotations = modifiers
        .into_iter()
        .flat_map(|modifiers| &modifiers.modifiers)
        .filter_map(|modifier| match modifier {
            Modifier::Keyword(_) => None,
            Modifier::Annotation(annotation) => Some(Node::Annotation(annotation)),
        });
    let annotated = annotated_dimension(None, dimensions).or(ty);
    annotations.chain(annotated.map(Node::Annotated))
}

fn varied(ty: &TypeOrVoid, rest: &TypeRest, varargs: &[Annotation]) -> Option<usize> {
    let varargs = varargs.first().map(|annotation| annotation.at.at);
    match ty {
        TypeOrVoid::Void { .. } => ty.annotated(),
        TypeOrVoid::Type(ty) => rest
            .annotated_dimension(ty)
            .or(varargs)
            .or_else(|| rest.annotated(ty.base.annotations.first(), ty, None)),
    }
}

fn read<'t>(read: &'t Read) -> Vec<Node<'t>> {
    let annotated = match read {
        Read::Typed {
            typed: Typed::Array(Arrayed {
                first, dimensions, ..
            }),
            ..
        } => annotated_dimension(Some(first), dimensions),
        Read::Typed {
            typed:
                Typed::Generic(Generic {
                    arguments,
                    members,
                    dimensions,
                }),
            ..
        } => annotated_dimension(None, dimensions).or_else(|| {
            std::iter::once(arguments)
                .chain(
                    members
                        .iter()
                        .filter_map(|(_, (_, arguments))| arguments.as_ref()),
                )
                .find_map(Annotated::annotated)
        }),
        Read::ClassLiteral { .. } | Read::Referenced { .. } => None,
        Read::Qualified(qualident) => {
            return stepped(Vec::new(), qualified(qualident).into_iter().collect());
        }
    };
    annotated.map(Node::Annotated).into_iter().collect()
}

fn elements<'t>(array: &'t ArrayInitializer) -> impl Iterator<Item = Node<'t>> {
    let listed = match &array.elements {
        Elements::Empty | Elements::Comma(_) => None,
        Elements::Listed { first, rest, .. } => Some((first.as_ref(), rest)),
    };
    listed
        .into_iter()
        .flat_map(|(first, rest)| {
            std::iter::once(first).chain(rest.iter().map(|(_, element)| element))
        })
        .map(Node::Initializer)
}

fn created<'t>(creator: &'t Creator) -> Vec<Node<'t>> {
    let element = |base: &Base<CreatorArguments>| match (&base.kind, base.annotations.first()) {
        (BaseKind::Primitive(keyword), Some(_)) => Some(keyword.at),
        (BaseKind::Primitive(_), None) => None,
        (BaseKind::Class(class), annotation) => class.annotated(annotation),
    };
    match &creator.created {
        Created::Class(instance) => instantiated(creator.arguments.as_ref(), instance),
        Created::Initialized {
            base,
            first,
            more,
            initializer,
        } => first
            .annotations
            .iter()
            .map(Node::Annotation)
            .chain(
                annotated_dimension(None, more)
                    .or_else(|| element(base))
                    .map(Node::Annotated),
            )
            .chain(elements(initializer))
            .collect(),
        Created::Sized {
            base,
            first,
            more,
            empty,
        } => annotated_dimension(None, empty)
            .or_else(|| element(base))
            .map(Node::Annotated)
            .into_iter()
            .chain(
                std::iter::once(first)
                    .chain(more)
                    .map(|sized| Node::Assigned(&sized.size)),
            )
            .chain(
                std::iter::once(first)
                    .chain(more)
                    .flat_map(|sized| &sized.annotations)
                    .map(Node::Annotation),
            )
            .collect(),
    }
}

fn statement<'t>(simple: &'t Simple) -> Vec<Node<'t>> {
    let expressions = |expressions: &'t StatementExpressions| {
        std::iter::once(&expressions.first)
            .chain(expressions.rest.iter().map(|(_, expression)| expression))
            .map(|expression| Node::Assigned(&expression.0))
            .collect::<Vec<_>>()
    };
    match simple {
        Simple::Block(block) => vec![Node::Block(block)],
        Simple::If(statement) => [
            Node::Assigned(&statement.condition.expression),
            Node::Embedded(&statement.then),
        ]
        .into_iter()
        .chain(
            statement
                .otherwise
                .iter()
                .map(|(_, otherwise)| Node::Embedded(otherwise)),
        )
        .collect(),
        Simple::While {
            condition, body, ..
        } => vec![Node::Assigned(&condition.expression), Node::Embedded(body)],
        Simple::Do(statement) => vec![
            Node::Embedded(&statement.body),
            Node::Assigned(&statement.condition.expression),
        ],
        Simple::For(statement) => {
            let init = match &statement.init {
                ForInit::Empty => Vec::new(),
                ForInit::Variable(variable) => vec![Node::Variable(variable)],
                ForInit::Expressions(listed) => expressions(listed),
            };
            let update = match &statement.update {
                ForUpdate::Empty => Vec::new(),
                ForUpdate::Expressions(listed) => expressions(listed),
            };
            init.into_iter()
                .chain(
                    statement
                        .condition
                        .iter()
                        .map(|condition| Node::Assigned(condition)),
                )
                .chain(update)
                .chain([Node::Embedded(&statement.body)])
                .collect()
        }
        Simple::ForEach(statement) => vec![
            Node::Variable(&statement.variable),
            Node::Assigned(&statement.expression),
            Node::Embedded(&statement.body),
        ],
        Simple::Try(statement) => {
            let (resources, first, rest, finally) = match &statement.handled {
                Handled::Resources {
                    resources,
                    catches,
                    finally,
                } => (Some(resources), None, catches.as_slice(), finally.as_ref()),
                Handled::Caught {
                    first,
                    rest,
                    finally,
                } => (
                    None,
                    Some(first.as_ref()),
                    rest.as_slice(),
                    finally.as_ref(),
                ),
                Handled::Finally(finally) => (None, None, &[][..], Some(finally)),
            };
            resources
                .into_iter()
                .flat_map(|resources| {
                    std::iter::once(&resources.first)
                        .chain(resources.rest.iter().map(|(_, resource)| resource))
                })
                .map(Node::Resource)
                .chain([Node::Block(&statement.body)])
                .chain(first.into_iter().chain(rest).map(Node::Catch))
                .chain(finally.map(|(_, block)| Node::Block(block)))
                .collect()
        }
        Simple::Synchronized { lock, body, .. } => {
            vec![Node::Assigned(&lock.expression), Node::Block(body)]
        }
        Simple::Return { value, .. } => value.iter().map(|value| Node::Assigned(value)).collect(),
        Simple::Throw(thrown) => vec![Node::Assigned(&thrown.value)],
        Simple::Switch(switch) => vec![
            Node::Assigned(&switch.selector.expression),
            Node::Switch(&switch.block),
        ],
        Simple::Yield(yielded) => vec![Node::Assigned(&yielded.value)],
        Simple::Break { .. } | Simple::Continue { .. } | Simple::Empty(_) => Vec::new(),
        Simple::Assert {
            condition, message, ..
        } => std::iter::once(condition)
            .chain(message.iter().map(|(_, message)| message))
            .map(|expression| Node::Assigned(expression))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use crate::parser::{Diagnostic, ParseError};

    #[test]
    fn when_parse_with_each_method_reference_as_the_type_of_a_record_pattern_then_returns_the_place_javac_reports_first()
     {
        let cases = [
            (
                "class A { boolean b = o instanceof B<T>[]::<@X E>m(); }",
                Some(44),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::<E, F @X []>m(int x); }",
                Some(49),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::<E[] @X []>m(int x); }",
                Some(51),
            ),
            (
                "class A { boolean b = o instanceof B<@X T>[]::<@Y E>m(); }",
                Some(37),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new @X E()](); }",
                Some(49),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E<@X F>()](); }",
                Some(51),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@X E) c](); }",
                Some(46),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof @X E ? 1 : 2](); }",
                Some(58),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof D @X [] ? 1 : 2](); }",
                Some(60),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m.<@X E>f().g::n(); }",
                Some(46),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m.new @X E()(); }",
                Some(49),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m.new @X E()::n(); }",
                Some(49),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[D @X []::n](); }",
                Some(47),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[g((D @X [] y) -> 1)](); }",
                Some(50),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[g((@X D y) -> 1)](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m + c instanceof @X D (); }",
                Some(60),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m + new @X D()::n(); }",
                Some(51),
            ),
            ("class A { boolean b = o instanceof B<T>[]::<E>m(); }", None),
            (
                "class A { boolean b = o instanceof B<T>[]::<@X E>m; }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::<@X E>m c; }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { @X D c; }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { D @X [] c; }](); }",
                Some(57),
            ),
            (
                "class A { boolean b = o instanceof @Y B<T>[]::<@X E>m(); }",
                Some(35),
            ),
            (
                "class A { boolean b = o instanceof B<@P T>[]::m.<@X E>f()(); }",
                Some(49),
            ),
            (
                "class A { boolean b = o instanceof B<@P T>[]::m.f(new @X E())(); }",
                Some(37),
            ),
            (
                "class A { boolean b = o instanceof int.F.@P G[]::<@X E>m(); }",
                Some(41),
            ),
            (
                "class A { boolean b = o instanceof int @P [].F[]::<@X E>m(); }",
                Some(42),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof B<T>[]::<@X E>m()](); }",
                Some(67),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof B<T>[]::n(@Y D y)](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof B<T>[]::n(D @Y [] y)](); }",
                Some(70),
            ),
            (
                "class A { boolean b = o instanceof @Y B<T>[]::m[c instanceof B<T>[]::<@X E>m(int x)](); }",
                Some(70),
            ),
            (
                "class A { boolean b = o instanceof @Y B<T>[]::m[c instanceof @Z D(int x)](); }",
                Some(61),
            ),
            (
                "class A { boolean b = o instanceof @Y B<T>[]::m[f(c instanceof @Z D(int x), c instanceof @X D(int x))](); }",
                Some(63),
            ),
            (
                "class A { boolean b = o instanceof B<T> @X(a = (@Z F) c) .C[]::m(int x); }",
                None,
            ),
        ];
        for (source, offset) in cases {
            let result = crate::parser::parse(source);

            assert_eq!(
                result.map(|_| "accepted").err(),
                offset.map(|offset| ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: "annotations not allowed on record patterns".to_owned(),
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_each_type_in_the_method_reference_of_a_record_pattern_then_returns_the_place_javac_reports_first()
     {
        let cases = [
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@X int) c](); }",
                Some(46),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(int @X []) c](); }",
                Some(53),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(D @X []) c](); }",
                Some(48),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(D @X [] @Y []) c](); }",
                Some(48),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(D[] @X []) c](); }",
                Some(53),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@X D @Y []) c](); }",
                Some(51),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@X a.@Y b) c](); }",
                Some(51),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@X a.b) c](); }",
                Some(46),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@X D<@Y E>) c](); }",
                Some(46),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(D<@X E>.F<@Y G>) c](); }",
                Some(48),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(D<@X E>.@Y F) c](); }",
                Some(54),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(D<E> @X []) c](); }",
                Some(51),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@X int[].F) c](); }",
                Some(46),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@X int @Y [].F) c](); }",
                Some(46),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@X D @Y [].F.G) c](); }",
                Some(46),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(D<@X ?>) c](); }",
                Some(48),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(D<? super @Y E>) c](); }",
                Some(56),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(D<@X ? super @Y E>) c](); }",
                Some(48),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(E & @Y F) c](); }",
                Some(50),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof @X int @Y [] ? 1 : 2](); }",
                Some(68),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof @X a.b ? 1 : 2](); }",
                Some(58),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof @X a.@Y b ? 1 : 2](); }",
                Some(63),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof @X D<@Y E> ? 1 : 2](); }",
                Some(58),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof @X int.F ? 1 : 2](); }",
                Some(58),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof @X int.F.@Y G ? 1 : 2](); }",
                Some(67),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof @X int @Y [].F ? 1 : 2](); }",
                Some(58),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof @X D<E>.F ? 1 : 2](); }",
                Some(58),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@Z F) c instanceof @X E ? 1 : 2](); }",
                Some(46),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof @X D[] ? 1 : 2](); }",
                Some(58),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof @X int.F.G ? 1 : 2](); }",
                Some(58),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof @X int.@Y F.G ? 1 : 2](); }",
                Some(65),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof @X(a = (@Y F) c) E e](); }",
                Some(66),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof R(D d, E @X [] e)](); }",
                Some(67),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[@X D::n](); }",
                Some(45),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[@X D[]::n](); }",
                Some(45),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[@X D @Y []::n](); }",
                Some(45),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[@X a.b[]::n](); }",
                Some(45),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[@X int[]::n](); }",
                Some(45),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[@X D<@Y E>::n](); }",
                Some(45),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[D<@Y E>::n](); }",
                Some(47),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[D<E>.F @X []::n](); }",
                Some(55),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[D[] @X []::n](); }",
                Some(52),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[D<E>[] @X []::n](); }",
                Some(55),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[@X this::n](); }",
                Some(45),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[D::<@X E>n](); }",
                Some(49),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[f(new @X E())::<@Y F>n](); }",
                Some(51),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new D<E> @X [1]::n](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(D<@X void>) c](); }",
                Some(48),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@X void) c](); }",
                Some(46),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof @X void](); }",
                Some(58),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof void](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof @X void d](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::<@X void>m(); }",
                Some(44),
            ),
            ("class A { boolean b = o instanceof void(); }", None),
            (
                "class A { boolean b = o instanceof B<T>[]::m[int @X []::n](); }",
                Some(52),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof @X void ? 1 : 2](); }",
                Some(58),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[D<E>.F<@X G>::n](); }",
                Some(52),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[D<E>.F<G>::n](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof R(_)](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[c instanceof @X @Y E ? 1 : 2](); }",
                Some(58),
            ),
            ("class A { boolean b = o instanceof void(@X E x); }", None),
        ];
        for (source, offset) in cases {
            let result = crate::parser::parse(source);

            assert_eq!(
                result.map(|_| "accepted").err(),
                offset.map(|offset| ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: "annotations not allowed on record patterns".to_owned(),
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_each_lambda_in_the_method_reference_of_a_record_pattern_then_returns_the_place_javac_reports_first()
     {
        let cases = [
            (
                "class A { boolean b = o instanceof B<T>[]::m[(D @X(a = (@Z F) c) ... y) -> 1](); }",
                Some(48),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(z @X [], y) -> 1](); }",
                Some(51),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(D @Y [] y @X []) -> 1](); }",
                Some(59),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(D @Y [] @X ... y) -> 1](); }",
                Some(48),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(a.@Y D @X ... y) -> 1](); }",
                Some(53),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(int @X ... y) -> 1](); }",
                Some(50),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(D[] @X ... y) -> 1](); }",
                Some(50),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(D<@Y E> @X ... y) -> 1](); }",
                Some(54),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(D y) -> (@X E) y](); }",
                Some(55),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(void ... y) -> 1](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@X void y) -> 1](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(D<int @X> ... y) -> 1](); }",
                Some(52),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(D<int @X> @Y [] ... y) -> 1](); }",
                Some(56),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(D x, E y @X []) -> 1](); }",
                Some(58),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(x[], y @X [], z) -> 1](); }",
                Some(56),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[y -> 1](); }",
                None,
            ),
        ];
        for (source, offset) in cases {
            let result = crate::parser::parse(source);

            assert_eq!(
                result.map(|_| "accepted").err(),
                offset.map(|offset| ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: "annotations not allowed on record patterns".to_owned(),
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_each_creator_or_call_in_the_method_reference_of_a_record_pattern_then_returns_the_place_javac_reports_first()
     {
        let cases = [
            (
                "class A { boolean b = o instanceof B<T>[]::m[new @X int[1]](); }",
                Some(52),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new @X int[] { }](); }",
                Some(52),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new @X D[] { }](); }",
                Some(49),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new int @X [1]](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new int @X [1] @Y []](); }",
                Some(63),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new int[new @Y E()] @X []](); }",
                Some(68),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new @Z E[1] @X []](); }",
                Some(60),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new @Z E[new @Y F()]](); }",
                Some(49),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new int @X(a = (@Z G) c) [new @Y E()]](); }",
                Some(75),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new int @X(a = (@Z G) c) [1]](); }",
                Some(61),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E @X [] { }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E @X(a = (@Z G) c) [] @Y [] { }](); }",
                Some(59),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new @Z E @X [] @Y [] { }](); }",
                Some(63),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new int[] { (@X E) c }](); }",
                Some(58),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new int[][] { { new @Y D() } }](); }",
                Some(65),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new @Z E[] { new @Y D() }](); }",
                Some(49),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new <@X E>F<@Y G>()](); }",
                Some(50),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new D() { }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[f(new @X E()).<@Y F>g(new @Z G())](); }",
                Some(60),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[f(new @X E()).g(new @Y F())](); }",
                Some(51),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[a[new @X E()][new @Y F()]](); }",
                Some(51),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[void.class](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[void.class.f(new @X D())](); }",
                Some(62),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[int[].class.f(new @X D())](); }",
                Some(63),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[this.f((@X E) c)](); }",
                Some(53),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[this((@X E) c)](); }",
                Some(51),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[super.f((@X E) c)](); }",
                Some(54),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[super::<@X E>n](); }",
                Some(53),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[super.<@X E>f()](); }",
                Some(52),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[D.super.f((@X E) c)](); }",
                Some(56),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[D.super::<@X E>n](); }",
                Some(55),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[D.super.<@X E>f()](); }",
                Some(54),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[f()::<@X E>n](); }",
                Some(51),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[f().super((@X E) c)](); }",
                Some(56),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[f().new E((@X E) c)](); }",
                Some(56),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[d.new E((@X E) c)](); }",
                Some(54),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[d.<@X E>f()](); }",
                Some(48),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[f(1, (@X E) c)](); }",
                Some(51),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[f(1, 2)](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[a.<@X E>f().<@Y F>g()](); }",
                Some(58),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[f().<@X E>g().<@Y F>h()](); }",
                Some(60),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[d.new <@X E>@Y F()](); }",
                Some(52),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new <@X E>@Y F()](); }",
                Some(50),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[a.b.<@X E>f().<@Y F>g(new @Z G())](); }",
                Some(60),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new int[] { 1, (@X E) c }](); }",
                Some(61),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new D<>()](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new D<>() { ; }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[d.new D<>()](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[a.<@X E>b.<@Y F>c()](); }",
                Some(56),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[a.<@X E>b.<F>c()](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[a.<@X E>b.super.f()](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[a.<@X E>b.new D()](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[a.<@X E>b.this](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[a.<@X E>b.class](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[a.<@X E>b.super::f](); }",
                None,
            ),
        ];
        for (source, offset) in cases {
            let result = crate::parser::parse(source);

            assert_eq!(
                result.map(|_| "accepted").err(),
                offset.map(|offset| ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: "annotations not allowed on record patterns".to_owned(),
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_each_annotation_argument_in_the_method_reference_of_a_record_pattern_then_returns_the_place_javac_reports_first()
     {
        let cases = [
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@X(a = (@Y F) c) D y) -> 1](); }",
                Some(54),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@W(a = (@Z F) c) D @Y [] y @X []) -> 1](); }",
                Some(54),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[@W({(@X E) c, 1}) D::n](int x); }",
                Some(45),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@Z(a = (@Y E) c) D<@W F, int @X> ... y) -> 1](); }",
                Some(54),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@Z(@W((@X E) c)) D y) -> 1](); }",
                Some(53),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@Z({1, (@X E) c}) D y) -> 1](); }",
                Some(54),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@Z({(@X E) c}) D y) -> 1](); }",
                Some(51),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@Z(a = 1, b = (@X E) c) D y) -> 1](); }",
                Some(61),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@Z(a = 1 == 2 ? 3 : (@X E) c) D y) -> 1](); }",
                Some(67),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@Z({}) D y) -> 1](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[(@Z({,}) D y) -> 1](); }",
                None,
            ),
        ];
        for (source, offset) in cases {
            let result = crate::parser::parse(source);

            assert_eq!(
                result.map(|_| "accepted").err(),
                offset.map(|offset| ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: "annotations not allowed on record patterns".to_owned(),
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_each_statement_in_the_method_reference_of_a_record_pattern_then_returns_the_place_javac_reports_first()
     {
        let cases = [
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { @X(a = (@Y F) c) D @Z [] e; }](); }",
                Some(61),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { D @Z [] c @X [], e; }](); }",
                Some(66),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { D @Z [] c = d, e @X []; }](); }",
                Some(55),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { D c = (@X E) d, e @Y []; }](); }",
                Some(60),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try (D c = (@X E) d; F @Y [] e = f) { } }](); }",
                Some(65),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try (D @Y [] e @X [] = f) { } }](); }",
                Some(71),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { for (D @Y [] c @X [] : d) { } }](); }",
                Some(71),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { do (new @X E()).f(); while ((@Y F) c); }](); }",
                Some(61),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { for (;(@Y E) e; f((@Z F) g)) { (new @X F()).f(); } }](); }",
                Some(60),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try { } catch (@W(a = (@Z F) c) D.@Y F c @X []) { } }](); }",
                Some(76),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try { } catch (D | @X E c) { } }](); }",
                Some(72),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try { } catch (D.@Y F c @X []) { (new @Z G()).f(); } }](); }",
                Some(80),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try (a.b) { } }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { a.@X b.f(); }](); }",
                Some(55),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { a.@X B::n.f(); }](); }",
                Some(55),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { a.@X B.<@Y E>f(); }](); }",
                Some(61),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { a.@X B.@Y C.f(new @Z D()); }](); }",
                Some(60),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { for (a.@X b.f();;) { } }](); }",
                Some(60),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { D @X []::n.f(); }](); }",
                Some(55),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { a.@X B[0].f(); }](); }",
                Some(55),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { a.@X B[0]++; }](); }",
                Some(55),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { a.@X B = (@Y D) c; }](); }",
                Some(55),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { @X void y; }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try { } catch (D a.b.c) { } }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try (a.b; c) { } }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try (a) { } }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try (this) { } }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try (this.a) { } }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try (f(new @X E()).c) { } }](); }",
                Some(64),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try (a.b<C>.d) { } }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try (a<@X B>.d) { } }](); }",
                Some(60),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { if ((@X E) c) f(new @Y D()); else f(new @Z D()); }](); }",
                Some(58),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try (D @X [] a = b) { f(new @Y D()); } catch (E @Z [] c) { } finally { f(new @W D()); } }](); }",
                Some(60),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try (c) { f(new @Y D()); } catch (@W(a = (@Z F) c) E d) { } finally { f(new @V D()); } }](); }",
                Some(69),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try { } catch (D d) { f(new @Y D()); } finally { f(new @X D()); } }](); }",
                Some(81),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { D c = d, e = (@X E) c; }](); }",
                Some(67),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { D c, e @X []; }](); }",
                Some(63),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try (((@X E) c).d) { } }](); }",
                Some(60),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try (D c = d; E @X [] e = f) { } }](); }",
                Some(69),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try (D c = d; E e = (@X E) c) { } }](); }",
                Some(74),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { { f((@X E) c); } }](); }",
                Some(58),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { if ((@X E) c) ; }](); }",
                Some(58),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { if (c) f((@X E) c); }](); }",
                Some(63),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { if (c) ; else f((@X E) c); }](); }",
                Some(70),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { while ((@X E) c) ; }](); }",
                Some(61),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { while (c) f((@X E) c); }](); }",
                Some(66),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { do f((@X E) c); while (c); }](); }",
                Some(59),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { do ; while ((@X E) c); }](); }",
                Some(66),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { for (D c = (@X E) c; ; ) ; }](); }",
                Some(65),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { for (f(), g((@X E) c); ; ) ; }](); }",
                Some(66),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { for (f((@X E) c); ; ) ; }](); }",
                Some(61),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { for (; (@X E) c; ) ; }](); }",
                Some(61),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { for (; ; f((@X E) c)) ; }](); }",
                Some(65),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { for (; ; f(), g((@X E) c)) ; }](); }",
                Some(70),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { for (; ; ) f((@X E) c); }](); }",
                Some(67),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { for (D d : (@X E) c) ; }](); }",
                Some(65),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { for (D d : e) f((@X E) c); }](); }",
                Some(70),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { synchronized ((@X E) c) { } }](); }",
                Some(68),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { synchronized (c) { f((@X E) c); } }](); }",
                Some(75),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { return (@X E) c; }](); }",
                Some(61),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { return; }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { throw (@X E) c; }](); }",
                Some(60),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { assert (@X E) c; }](); }",
                Some(61),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { assert c : (@X E) c; }](); }",
                Some(65),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try { f((@X E) c); } finally { } }](); }",
                Some(62),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try { } finally { f((@X E) c); } }](); }",
                Some(74),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try { } catch (D c) { f((@X E) c); } }](); }",
                Some(78),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try { } catch (D c) { } catch (E c) { f((@X E) c); } }](); }",
                Some(94),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try (c) { } catch (D c) { f((@X E) c); } finally { } }](); }",
                Some(82),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { try (c) { } finally { f((@X E) c); } }](); }",
                Some(78),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { l: f((@X E) c); }](); }",
                Some(59),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { a.@X B.f(); }](); }",
                Some(55),
            ),
        ];
        for (source, offset) in cases {
            let result = crate::parser::parse(source);

            assert_eq!(
                result.map(|_| "accepted").err(),
                offset.map(|offset| ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: "annotations not allowed on record patterns".to_owned(),
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_each_switch_in_the_method_reference_of_a_record_pattern_then_returns_the_place_javac_reports_first()
     {
        let cases = [
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { switch (c) { case D @X [] d: break; } }](); }",
                Some(73),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[switch (c) { case D d when (@X E) d == 1 -> (@Y F) d; }](); }",
                Some(73),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[switch (c) { default -> { f((@X E) c); } }](); }",
                Some(74),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[switch (c) { default -> throw (@X E) c; }](); }",
                Some(76),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[switch (c) { default -> (@X E) c; }](); }",
                Some(70),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[switch ((@X E) c) { default -> 1; }](); }",
                Some(54),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[switch (c) { default: yield (@X E) c; }](); }",
                Some(74),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[switch (c) { case 1, (@X E) c -> 1; }](); }",
                Some(67),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[switch (c) { case D d, E @X [] e -> 1; }](); }",
                Some(70),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[switch (c) { case D d when (@X E) c -> 1; }](); }",
                Some(73),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[switch (c) { case null, default -> 1; }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { switch ((@X E) c) { case D d when (@Y E) c -> f(new @Z D()); } }](); }",
                Some(62),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { switch (c) { case D @X [] d when (@Y E) c -> f(new @Z D()); } }](); }",
                Some(73),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { switch ((@X E) c) { } }](); }",
                Some(62),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { switch (c) { default: f((@X E) c); } }](); }",
                Some(78),
            ),
        ];
        for (source, offset) in cases {
            let result = crate::parser::parse(source);

            assert_eq!(
                result.map(|_| "accepted").err(),
                offset.map(|offset| ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: "annotations not allowed on record patterns".to_owned(),
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_each_type_declaration_in_the_method_reference_of_a_record_pattern_then_returns_the_place_javac_reports_first()
     {
        let cases = [
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { record G(D @Y [] c) implements @Z F { D @X [] e() { } } }](); }",
                Some(84),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { record G(D @Y [] c) { D @X [] e() { } } }](); }",
                Some(64),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { record G(D @X ... c) { } }](); }",
                Some(64),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { record G(@X D c) { } }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { record G<V extends @X E>(D @Y [] c) { } }](); }",
                Some(72),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { enum G { @X H } }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { enum G implements @X E { H(new @Y F()) } }](); }",
                Some(71),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { @X(a = (@Y F) c) class G { } }](); }",
                Some(61),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { record G(D<int @X> ... y) { } }](); }",
                Some(68),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { class G { D @X [] c; } }](); }",
                Some(65),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { class G<U, V extends @X E> { } }](); }",
                Some(74),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { class G<V extends E & @X F> { } }](); }",
                Some(75),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { class G<@Z((@X E) c) V> { } }](); }",
                Some(65),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { class G extends @X E { } }](); }",
                Some(69),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { class G implements E, @X F { } }](); }",
                Some(75),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { interface G<V extends @X E> { } }](); }",
                Some(75),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { interface G extends E, @X F { } }](); }",
                Some(76),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { interface G { D @X [] c = d; } }](); }",
                Some(69),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { enum G implements @X E { } }](); }",
                Some(71),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { enum G { H((@X E) c) } }](); }",
                Some(65),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { enum G { @Z((@X E) c) H } }](); }",
                Some(66),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { enum G { H { D @X [] c; } } }](); }",
                Some(68),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { enum G { H; D @X [] c; } }](); }",
                Some(67),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { record G<V extends @X E>() { } }](); }",
                Some(72),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { record G() implements @X E { } }](); }",
                Some(75),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { record G(D @X [] c) { } }](); }",
                Some(64),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { record G(D c, E @X [] d) { } }](); }",
                Some(69),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { record G(D c) { D @X [] e() { } } }](); }",
                Some(71),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { record G() { G { f((@X E) c); } } }](); }",
                Some(73),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[() -> { record G() { @Z((@X E) c) G { } } }](); }",
                Some(70),
            ),
        ];
        for (source, offset) in cases {
            let result = crate::parser::parse(source);

            assert_eq!(
                result.map(|_| "accepted").err(),
                offset.map(|offset| ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: "annotations not allowed on record patterns".to_owned(),
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_each_member_in_the_method_reference_of_a_record_pattern_then_returns_the_place_javac_reports_first()
     {
        let cases = [
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { @X(a = (@Y F) c) D @Z [] e; }](); }",
                Some(63),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { D @Z [] c @X [], e; }](); }",
                Some(68),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <@X V> void c() { } }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <V extends @X E> D @Y [] c() { } }](); }",
                Some(74),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <V extends @X E> D c() @Y [] { } }](); }",
                Some(81),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { D @X [] c() @Y [] { } }](); }",
                Some(70),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <V extends @Z E> @X(a = (@Y F) c) void d() { } }](); }",
                Some(80),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <V extends @Z E> @X(a = (@Y F) c) D d() { } }](); }",
                Some(80),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <V extends @Z E> @X(a = (@Y F) c) int @W [] d() { } }](); }",
                Some(80),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <V> @X void c() { } }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <V> @X D c() { } }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <V> @X D[] c() { } }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <V> @X int @Y [] c() { } }](); }",
                Some(69),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <V> @X int c() { } }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <V> @X a.@Y b c() { } }](); }",
                Some(64),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <V> @X D<@Y E> c() { } }](); }",
                Some(64),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { @X(a = (@Y F) c) D @Z [] d() { } }](); }",
                Some(63),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { void c(a.@X E this, D @Y [] d) { } }](); }",
                Some(64),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { void c(@X D d) throws @Y E { (new @Z F()).f(); } }](); }",
                Some(77),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <V extends @X E> void c(@Y D @Z [] d) { } }](); }",
                Some(66),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { class G<V extends @Z F> extends @X D implements @Y E { } }](); }",
                Some(73),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { @interface G { D c() default (@X E) d; } }](); }",
                Some(85),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { class G { <V extends @X E> G(D @Y [] d) { } } }](); }",
                Some(76),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { void c(D<int @X> ... y) { } }](); }",
                Some(68),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { { f((@X E) c); } }](); }",
                Some(60),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { static { f((@X E) c); } }](); }",
                Some(67),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { class G { D @X [] c; } }](); }",
                Some(67),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <V extends @X E> void c() { } }](); }",
                Some(66),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { void c(D d, E @X [] e) { } }](); }",
                Some(69),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { void c(D @X [] d) { } }](); }",
                Some(64),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { void c() throws D, @X E { } }](); }",
                Some(74),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { void c() throws @X E { } }](); }",
                Some(71),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { void c() { f((@X E) c); } }](); }",
                Some(69),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { abstract void c(); }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { @interface G { D c() default (@X E) c; } }](); }",
                Some(85),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { G() { this((@X E) c); } }](); }",
                Some(67),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { G() { super((@X E) c); } }](); }",
                Some(68),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { G() { d.super((@X E) c); } }](); }",
                Some(70),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { G() { <@X E>this(); } }](); }",
                Some(62),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { G() { d.<@X E>super(); } }](); }",
                Some(64),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { D c = (@X E) c, d; }](); }",
                Some(62),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { D c, d = (@X E) c; }](); }",
                Some(65),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { D c, d @X []; }](); }",
                Some(65),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { D c = { (@X E) c }; }](); }",
                Some(64),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { int.@X F c; }](); }",
                Some(59),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { @X int.F c; }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { @X D c; }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { @X D[].F c; }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { D @X [].F c; }](); }",
                Some(57),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { D[].F @X [] c; }](); }",
                Some(61),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { D[].F<@X E> c; }](); }",
                Some(61),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { D[].F c; }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { D[].F c @X []; }](); }",
                Some(66),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { int.@X F f() { } }](); }",
                Some(59),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <T> @X int.F f() { } }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <T> @X int.@Y F f() { } }](); }",
                Some(66),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <T> @X(new @Z B()) int.@Y F f() { } }](); }",
                Some(66),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <T> @X int f() { } }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <T> @X D[].F f() { } }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <T> D @X [].F f() { } }](); }",
                Some(61),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <T> @X D @Y [].F f() { } }](); }",
                Some(64),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { D[].F @X [] f() { } }](); }",
                Some(61),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { D[].F f() @X [] { } }](); }",
                Some(68),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { D[].F<@X E> f() { } }](); }",
                Some(61),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { D[].F f() { } }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <T> @X void f() { } }](); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { D[].F.@X G f() { } }](); }",
                Some(61),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[new E() { <T> @X(new @Z B()) D f() { } }](); }",
                Some(66),
            ),
        ];
        for (source, offset) in cases {
            let result = crate::parser::parse(source);

            assert_eq!(
                result.map(|_| "accepted").err(),
                offset.map(|offset| ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: "annotations not allowed on record patterns".to_owned(),
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_each_operator_or_selector_behind_the_method_reference_of_a_record_pattern_then_returns_the_place_javac_reports_first()
     {
        let cases = [
            (
                "class A { boolean b = o instanceof B<T>[]::m ? (@X E) c : p(); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m ? a : (@X E) p(); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m ? a : p = (@X E) q::n(int x); }",
                Some(56),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m ? a : p::n(int x); }",
                None,
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m ? (@X E) a : p::n(int x); }",
                Some(48),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m ? a : (@X E) p::n(int x); }",
                Some(52),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m = (@X E) p::n(int x); }",
                Some(48),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m + 1 = (@X E) p::n(int x); }",
                Some(52),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m + 1 ? (@X E) p : q = (@Y E) r::n(int x); }",
                Some(52),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m ? p : q = (@Y E) r::n(int x); }",
                Some(56),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m instanceof @X E == p::n(int x); }",
                Some(56),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m + 1 - (@X E) p::n(int x); }",
                Some(52),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m.super(new @X E())(int x); }",
                Some(55),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m.new <@X D>E()(int x); }",
                Some(50),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m.new E<@X D>()(int x); }",
                Some(51),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m.new E(new @X D())(int x); }",
                Some(55),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m.new E() { D @X [] c; }(int x); }",
                Some(57),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m + (@X E) c == p::n(int x); }",
                Some(48),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m ? (@X E) c : p::n(int x); }",
                Some(48),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m ? a : p = (@X E) c::n(int x); }",
                Some(56),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m = (@X E) c::n(int x); }",
                Some(48),
            ),
        ];
        for (source, offset) in cases {
            let result = crate::parser::parse(source);

            assert_eq!(
                result.map(|_| "accepted").err(),
                offset.map(|offset| ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: "annotations not allowed on record patterns".to_owned(),
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_each_operator_in_the_method_reference_of_a_record_pattern_then_returns_the_place_javac_reports_first()
     {
        let cases = [
            (
                "class A { boolean b = o instanceof B<T>[]::m[a ? (@X E) c : 1](); }",
                Some(50),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[a ? 1 : (@X E) c](); }",
                Some(54),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[a = (@X E) c](); }",
                Some(50),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[-((@X E) c)](); }",
                Some(48),
            ),
            (
                "class A { boolean b = o instanceof B<T>[]::m[((@X E) c)++](); }",
                Some(47),
            ),
        ];
        for (source, offset) in cases {
            let result = crate::parser::parse(source);

            assert_eq!(
                result.map(|_| "accepted").err(),
                offset.map(|offset| ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: "annotations not allowed on record patterns".to_owned(),
                })),
                "{source}"
            );
        }
    }
}
