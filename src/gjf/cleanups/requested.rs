use super::{Context, Request};
use crate::gjf::visitor::declarations::type_declaration_start;
use crate::gjf::visitor::types::annotated_start;
use crate::lexer::token::{Punct, TokenKind};
use crate::parser::annotated::{
    AnnotatedName, AnnotatedReference, Qualifier, Selected, Unreferenced,
};
use crate::parser::blocks::{
    Block, BlockStatement, EmbeddedStatement, Executable, ForInit, ForUpdate, LocalVariable,
    Modifiers as LocalModifiers, Resource, Statement, StatementExpression, StatementExpressions,
};
use crate::parser::case_labels::{CaseLabel, CaseLabels};
use crate::parser::compilation_unit::{CompilationUnit, Item};
use crate::parser::continued::{Conditioning, Enclosing, Operated};
use crate::parser::control::{Catch, Condition, Handled, Resources, Simple};
use crate::parser::creators::{
    ArrayInitializer, Created, Creator, Elements, Inner, Instance, Sized,
};
use crate::parser::declarations::{
    Body, Declarator, Declarators, Initializer, LocalDeclarators, Member, Method, Parameter,
    Returns, VarargsAnnotations,
};
use crate::parser::grammar::Lexeme;
use crate::parser::instanceof::{
    Bracketed, Referenced, Selected as TypeSelected, Target, Tested, TestedType, TypeRest,
};
use crate::parser::lambdas::{
    Body as LambdaBody, Enclosed, Explicit as ExplicitParameter, Implicit, Lambda,
    Parameters as LambdaParameters,
};
use crate::parser::modifiers::{
    Annotation, AnnotationArguments, Argument as AnnotationArgument, Arguments as AnnotationList,
    ElementValue, Elements as ElementValues, Modifier, Modifiers,
};
use crate::parser::names::{BasicTerm, Named, Read, Typed};
use crate::parser::operators::{Assigned, Conditioned, Operand, Operation};
use crate::parser::patterns::{Components, Pattern};
use crate::parser::selectors::{
    Call, Dotted, End, Head, Invoked, Qualident, Qualified, Reference, Rest, Segment, Select,
    SuperSuffix,
};
use crate::parser::switch::{Entry, Label, RuleBody, Switch};
use crate::parser::type_declarations::{
    Bound, ClassBody, Clause, Component, EnumConstant, EnumItem, Form, RecordHeader,
    TypeDeclaration, TypeParameter, TypeParameters,
};
use crate::parser::types::{
    Argument, ArgumentType, Base, BaseKind, ClassType, CreatorArguments, Dimension, Type,
    TypeArguments, TypeOrVoid,
};

pub(super) trait Requested {
    fn requests(&self, context: &Context) -> Vec<Request>;
}

impl<T: Requested> Requested for [T] {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.iter()
            .flat_map(|item| item.requests(context))
            .collect()
    }
}

const EMPTY: fn(&Member) -> Option<usize> = |member| match member {
    Member::Empty(semicolon) => Some(semicolon.token.start),
    Member::Type(_)
    | Member::Initializer { .. }
    | Member::Compact { .. }
    | Member::Method(_)
    | Member::Field(_) => None,
};

impl Requested for CompilationUnit {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.package
            .iter()
            .flat_map(|package| package.modifiers.requests(context))
            .chain(self.items.iter().flat_map(|item| item.requests(context)))
            .collect()
    }
}

impl Requested for Item {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            Item::Import { .. } => Vec::new(),
            Item::Empty(semicolon) => vec![Request::Semicolon(semicolon.token.start)],
            Item::Module(module) => module.modifiers.requests(context),
            Item::Declaration(declaration) => declaration.requests(context),
            Item::Member(member) => member.requests(context),
        }
    }
}

impl Requested for Modifiers {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.modifiers
            .iter()
            .flat_map(|modifier| match modifier {
                Modifier::Keyword(_) => Vec::new(),
                Modifier::Annotation(annotation) => annotation.requests(context),
            })
            .collect()
    }
}

impl Requested for LocalModifiers {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            LocalModifiers::Absent => Vec::new(),
            LocalModifiers::Read(modifiers) => modifiers.requests(context),
        }
    }
}

impl Requested for Annotation {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match &self.arguments {
            AnnotationArguments::Bare => Vec::new(),
            AnnotationArguments::Closed(AnnotationList {
                listed: None,
                close,
                ..
            }) => {
                let start = self
                    .name
                    .rest
                    .last()
                    .map_or(&self.name.first, |(_, name)| name)
                    .token
                    .end;
                match context
                    .comments
                    .iter()
                    .any(|comment| (start..close.token.end).contains(comment))
                {
                    true => Vec::new(),
                    false => vec![Request::Range(start, close.token.end)],
                }
            }
            AnnotationArguments::Closed(AnnotationList {
                listed: Some((first, rest)),
                ..
            }) => std::iter::once(first)
                .chain(rest.iter().map(|(_, argument)| argument))
                .flat_map(|argument| argument.requests(context))
                .collect(),
            AnnotationArguments::Unclosed(arguments) => arguments
                .dimensions
                .iter()
                .flat_map(|dimension| dimension.requests(context))
                .collect(),
        }
    }
}

impl Requested for AnnotationArgument {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            AnnotationArgument::Pair { value, .. } | AnnotationArgument::Value(value) => {
                value.requests(context)
            }
        }
    }
}

impl Requested for ElementValue {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            ElementValue::Annotation(annotation) => annotation.requests(context),
            ElementValue::Array { elements, .. } => match elements {
                ElementValues::Empty | ElementValues::Comma(_) => Vec::new(),
                ElementValues::Values { first, rest, .. } => first
                    .requests(context)
                    .into_iter()
                    .chain(rest.iter().flat_map(|(_, value)| value.requests(context)))
                    .collect(),
            },
            ElementValue::Expression(expression) => expression.requests(context),
        }
    }
}

impl Requested for TypeDeclaration {
    fn requests(&self, context: &Context) -> Vec<Request> {
        let start = type_declaration_start(self).start;
        let header = |open: &Lexeme| {
            context
                .semicolons
                .iter()
                .copied()
                .filter(move |semicolon| (start..open.token.start).contains(semicolon))
                .collect::<Vec<usize>>()
        };
        let (parts, dropped) = match &self.form {
            Form::Class {
                parameters,
                extends,
                implements,
                body,
                ..
            } => (
                [
                    parameters
                        .iter()
                        .flat_map(|parameters| parameters.requests(context))
                        .collect(),
                    extends
                        .iter()
                        .flat_map(|extends| extends.ty.requests(context))
                        .collect(),
                    implements
                        .iter()
                        .flat_map(|clause| clause.requests(context))
                        .collect(),
                    body.requests(context),
                ]
                .concat(),
                [
                    header(&body.open),
                    body.members.iter().filter_map(EMPTY).collect(),
                ]
                .concat(),
            ),
            Form::Interface {
                parameters,
                extends,
                body,
                ..
            } => (
                [
                    parameters
                        .iter()
                        .flat_map(|parameters| parameters.requests(context))
                        .collect(),
                    extends
                        .iter()
                        .flat_map(|clause| clause.requests(context))
                        .collect(),
                    body.requests(context),
                ]
                .concat(),
                [
                    header(&body.open),
                    body.members.iter().filter_map(EMPTY).collect(),
                ]
                .concat(),
            ),
            Form::Record {
                parameters,
                header: record,
                implements,
                body,
            } => (
                [
                    parameters
                        .iter()
                        .flat_map(|parameters| parameters.requests(context))
                        .collect(),
                    record.requests(context),
                    implements
                        .iter()
                        .flat_map(|clause| clause.requests(context))
                        .collect(),
                    body.requests(context),
                ]
                .concat(),
                [
                    header(&body.open),
                    body.members.iter().filter_map(EMPTY).collect(),
                ]
                .concat(),
            ),
            Form::Enum { implements, body } => {
                let semicolon = |item: &EnumItem| match item {
                    EnumItem::Separator(separator)
                        if separator.token.kind == TokenKind::Punct(Punct::Semicolon) =>
                    {
                        Some(separator.token.start)
                    }
                    EnumItem::Separator(_) | EnumItem::Constant(_) => None,
                    EnumItem::Member(member) => EMPTY(member),
                };
                let real = |item: &&EnumItem| match item {
                    EnumItem::Constant(_) => true,
                    EnumItem::Separator(_) => false,
                    EnumItem::Member(member) => !matches!(member, Member::Empty(_)),
                };
                let lead: Vec<usize> = match body
                    .items
                    .iter()
                    .rposition(|item| matches!(item, EnumItem::Constant(_)))
                {
                    Some(last) => body.items[last + 1..]
                        .iter()
                        .take_while(|item| !real(item))
                        .filter_map(semicolon)
                        .collect(),
                    None => header(&body.open)
                        .into_iter()
                        .chain(
                            body.items
                                .iter()
                                .take_while(|item| !real(item))
                                .filter_map(semicolon),
                        )
                        .collect(),
                };
                let kept = lead
                    .first()
                    .filter(|_| body.items.iter().any(|item| real(&item)));
                (
                    implements
                        .iter()
                        .flat_map(|clause| clause.requests(context))
                        .chain(body.items.iter().flat_map(|item| match item {
                            EnumItem::Constant(constant) => constant.requests(context),
                            EnumItem::Separator(_) => Vec::new(),
                            EnumItem::Member(member) => member.requests(context),
                        }))
                        .collect(),
                    header(&body.open)
                        .into_iter()
                        .chain(body.items.iter().filter_map(semicolon))
                        .filter(|semicolon| Some(semicolon) != kept)
                        .collect(),
                )
            }
        };
        dropped
            .into_iter()
            .map(Request::Semicolon)
            .chain(self.modifiers.requests(context))
            .chain(parts)
            .collect()
    }
}

impl<T: Requested> Requested for Clause<T> {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.first
            .requests(context)
            .into_iter()
            .chain(
                self.rest
                    .iter()
                    .flat_map(|(_, item)| item.requests(context)),
            )
            .collect()
    }
}

impl Requested for TypeParameters {
    fn requests(&self, context: &Context) -> Vec<Request> {
        std::iter::once(&self.first)
            .chain(self.rest.iter().map(|(_, parameter)| parameter))
            .flat_map(|parameter| parameter.requests(context))
            .collect()
    }
}

impl Requested for TypeParameter {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.annotations
            .iter()
            .flat_map(|annotation| annotation.requests(context))
            .chain(self.bound.iter().flat_map(|bound| bound.requests(context)))
            .collect()
    }
}

impl Requested for Bound {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.first
            .requests(context)
            .into_iter()
            .chain(self.rest.iter().flat_map(|(_, ty)| ty.requests(context)))
            .collect()
    }
}

impl Requested for ClassBody {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.members
            .iter()
            .flat_map(|member| member.requests(context))
            .collect()
    }
}

impl Requested for EnumConstant {
    fn requests(&self, context: &Context) -> Vec<Request> {
        let dropped = self.body.iter().flat_map(|body| {
            let start = annotated_start(&self.annotations, &self.name).start;
            let lead: Vec<usize> = context
                .semicolons
                .iter()
                .copied()
                .filter(|semicolon| (start..body.open.token.start).contains(semicolon))
                .chain(body.members.iter().map_while(EMPTY))
                .collect();
            let empty: Vec<usize> = body.members.iter().filter_map(EMPTY).collect();
            let argued = self
                .arguments
                .as_ref()
                .is_some_and(|call| call.listed.is_some());
            let kept = lead
                .first()
                .copied()
                .filter(|_| argued || empty.len() < body.members.len());
            empty
                .into_iter()
                .filter(move |&semicolon| Some(semicolon) != kept)
                .map(Request::Semicolon)
        });
        dropped
            .chain(
                self.annotations
                    .iter()
                    .flat_map(|annotation| annotation.requests(context)),
            )
            .chain(
                self.arguments
                    .iter()
                    .flat_map(|call| call.requests(context)),
            )
            .chain(self.body.iter().flat_map(|body| body.requests(context)))
            .collect()
    }
}

impl Requested for RecordHeader {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.components
            .iter()
            .flat_map(|(first, rest)| {
                std::iter::once(first).chain(rest.iter().map(|(_, component)| component))
            })
            .flat_map(|component| component.requests(context))
            .collect()
    }
}

impl Requested for Component {
    fn requests(&self, context: &Context) -> Vec<Request> {
        [
            self.modifiers.requests(context),
            self.ty.requests(context),
            self.rest.requests(context),
            self.annotations.requests(context),
        ]
        .concat()
    }
}

impl Requested for VarargsAnnotations {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.as_slice()
            .iter()
            .flat_map(|annotation| annotation.requests(context))
            .collect()
    }
}

impl Requested for Member {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            Member::Empty(_) => Vec::new(),
            Member::Type(declaration) => declaration.requests(context),
            Member::Initializer { block, .. } => block.requests(context),
            Member::Compact {
                modifiers,
                parameters,
                block,
                ..
            } => [
                modifiers.requests(context),
                parameters
                    .iter()
                    .flat_map(|parameters| parameters.requests(context))
                    .collect(),
                block.requests(context),
            ]
            .concat(),
            Member::Method(method) => method.requests(context),
            Member::Field(field) => [
                field.modifiers.requests(context),
                field.ty.requests(context),
                field.declarators.requests(context),
            ]
            .concat(),
        }
    }
}

impl Requested for Method {
    fn requests(&self, context: &Context) -> Vec<Request> {
        let returns = match &self.returns {
            Returns::Constructor => Vec::new(),
            Returns::Void { annotations, .. } => annotations
                .iter()
                .flat_map(|annotation| annotation.requests(context))
                .collect(),
            Returns::Value(ty) => ty.requests(context),
        };
        let body = match &self.body {
            Body::Block(block) => block.requests(context),
            Body::Default { value, .. } => value.requests(context),
            Body::Abstract(_) => Vec::new(),
        };
        [
            self.modifiers.requests(context),
            self.parameters
                .iter()
                .flat_map(|parameters| parameters.requests(context))
                .collect(),
            returns,
            self.formals
                .parameters
                .iter()
                .flat_map(|(first, rest)| {
                    std::iter::once(first).chain(rest.iter().map(|(_, parameter)| parameter))
                })
                .flat_map(|parameter| parameter.requests(context))
                .collect(),
            self.dimensions
                .iter()
                .flat_map(|dimension| dimension.requests(context))
                .collect(),
            self.throws
                .iter()
                .flat_map(|(_, first, rest)| {
                    std::iter::once(first).chain(rest.iter().map(|(_, ty)| ty))
                })
                .flat_map(|ty| ty.requests(context))
                .collect(),
            body,
        ]
        .concat()
    }
}

impl Requested for Parameter {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            Parameter::Formal {
                modifiers,
                ty,
                rest,
                annotations,
                dimensions,
                ..
            } => [
                modifiers.requests(context),
                ty.requests(context),
                rest.requests(context),
                annotations.requests(context),
                dimensions
                    .iter()
                    .flat_map(|dimension| dimension.requests(context))
                    .collect(),
            ]
            .concat(),
            Parameter::Receiver {
                modifiers,
                ty,
                rest,
                ..
            } => [
                modifiers.requests(context),
                ty.requests(context),
                rest.requests(context),
            ]
            .concat(),
        }
    }
}

impl Requested for Declarators {
    fn requests(&self, context: &Context) -> Vec<Request> {
        std::iter::once(&self.first)
            .chain(self.rest.iter().map(|(_, declarator)| declarator))
            .flat_map(|declarator| declarator.requests(context))
            .collect()
    }
}

impl Requested for Declarator {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.dimensions
            .iter()
            .flat_map(|dimension| dimension.requests(context))
            .chain(
                self.initializer
                    .iter()
                    .flat_map(|(_, initializer)| initializer.requests(context)),
            )
            .collect()
    }
}

impl Requested for Initializer {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            Initializer::Array(initializer) => initializer.requests(context),
            Initializer::Expression(expression) => expression.requests(context),
        }
    }
}

impl Requested for ArrayInitializer {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match &self.elements {
            Elements::Empty | Elements::Comma(_) => Vec::new(),
            Elements::Listed { first, rest, .. } => first
                .requests(context)
                .into_iter()
                .chain(
                    rest.iter()
                        .flat_map(|(_, initializer)| initializer.requests(context)),
                )
                .collect(),
        }
    }
}

impl Requested for Block {
    fn requests(&self, context: &Context) -> Vec<Request> {
        statements(&self.statements, context)
    }
}

fn statements(statements: &[BlockStatement], context: &Context) -> Vec<Request> {
    let empty = statements.iter().filter_map(|statement| match statement {
        BlockStatement::Simple(simple) => match simple.as_ref() {
            Simple::Empty(semicolon) => Some(Request::Semicolon(semicolon.token.start)),
            _ => None,
        },
        BlockStatement::Read(_) => None,
    });
    empty
        .chain(statements.iter().flat_map(|statement| match statement {
            BlockStatement::Simple(simple) => simple.requests(context),
            BlockStatement::Read(statement) => statement.requests(context),
        }))
        .collect()
}

impl Requested for Statement {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            Statement::Class { declaration, .. } => declaration.requests(context),
            Statement::Variable { variable, .. } => variable.requests(context),
            Statement::Executable(executable) => executable.requests(context),
        }
    }
}

impl Requested for Executable {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            Executable::Labeled(labeled) => labeled.statement.requests(context),
            Executable::Expression { expression, .. } => expression.requests(context),
        }
    }
}

impl Requested for StatementExpression {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.0.requests(context)
    }
}

impl Requested for StatementExpressions {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.first
            .requests(context)
            .into_iter()
            .chain(
                self.rest
                    .iter()
                    .flat_map(|(_, expression)| expression.requests(context)),
            )
            .collect()
    }
}

impl Requested for EmbeddedStatement {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            EmbeddedStatement::Simple(simple) => simple.requests(context),
            EmbeddedStatement::Executable(executable) => executable.requests(context),
        }
    }
}

impl Requested for LocalVariable {
    fn requests(&self, context: &Context) -> Vec<Request> {
        let declarators = match &self.declarators {
            LocalDeclarators::Listed(declarators) => declarators.requests(context),
            LocalDeclarators::Bare(declarator) => declarator.requests(context),
        };
        [
            self.modifiers.requests(context),
            self.ty.requests(context),
            declarators,
        ]
        .concat()
    }
}

impl Requested for Simple {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            Simple::Block(block) => block.requests(context),
            Simple::If(branch) => [
                branch.condition.requests(context),
                branch.then.requests(context),
                branch
                    .otherwise
                    .iter()
                    .flat_map(|(_, otherwise)| otherwise.requests(context))
                    .collect(),
            ]
            .concat(),
            Simple::While {
                condition, body, ..
            } => [condition.requests(context), body.requests(context)].concat(),
            Simple::Do(looped) => [
                looped.body.requests(context),
                looped.condition.requests(context),
            ]
            .concat(),
            Simple::For(looped) => {
                let init = match &looped.init {
                    ForInit::Empty => Vec::new(),
                    ForInit::Variable(variable) => variable.requests(context),
                    ForInit::Expressions(expressions) => expressions.requests(context),
                };
                let update = match &looped.update {
                    ForUpdate::Empty => Vec::new(),
                    ForUpdate::Expressions(expressions) => expressions.requests(context),
                };
                [
                    init,
                    looped
                        .condition
                        .iter()
                        .flat_map(|condition| condition.requests(context))
                        .collect(),
                    update,
                    looped.body.requests(context),
                ]
                .concat()
            }
            Simple::ForEach(looped) => [
                looped.variable.requests(context),
                looped.expression.requests(context),
                looped.body.requests(context),
            ]
            .concat(),
            Simple::Try(tried) => [
                tried.body.requests(context),
                tried.handled.requests(context),
            ]
            .concat(),
            Simple::Synchronized { lock, body, .. } => {
                [lock.requests(context), body.requests(context)].concat()
            }
            Simple::Return { value, .. } => value
                .iter()
                .flat_map(|value| value.requests(context))
                .collect(),
            Simple::Throw(thrown) => thrown.value.requests(context),
            Simple::Switch(switch) => switch.requests(context),
            Simple::Yield(yielded) => yielded.value.requests(context),
            Simple::Break { .. } | Simple::Continue { .. } | Simple::Empty(_) => Vec::new(),
            Simple::Assert {
                condition, message, ..
            } => condition
                .requests(context)
                .into_iter()
                .chain(
                    message
                        .iter()
                        .flat_map(|(_, message)| message.requests(context)),
                )
                .collect(),
        }
    }
}

impl Requested for Condition {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.expression.requests(context)
    }
}

impl Requested for Handled {
    fn requests(&self, context: &Context) -> Vec<Request> {
        let (resources, catches, finally): (Vec<Request>, Vec<&Catch>, _) = match self {
            Handled::Resources {
                resources,
                catches,
                finally,
            } => (
                resources.requests(context),
                catches.iter().collect(),
                finally.as_ref(),
            ),
            Handled::Caught {
                first,
                rest,
                finally,
            } => (
                Vec::new(),
                std::iter::once(first.as_ref()).chain(rest).collect(),
                finally.as_ref(),
            ),
            Handled::Finally(finally) => (Vec::new(), Vec::new(), Some(finally)),
        };
        resources
            .into_iter()
            .chain(catches.iter().flat_map(|catch| catch.requests(context)))
            .chain(
                finally
                    .iter()
                    .flat_map(|(_, block)| block.requests(context)),
            )
            .collect()
    }
}

impl Requested for Resources {
    fn requests(&self, context: &Context) -> Vec<Request> {
        std::iter::once(&self.first)
            .chain(self.rest.iter().map(|(_, resource)| resource))
            .flat_map(|resource| match resource {
                Resource::Variable(variable) => variable.requests(context),
                Resource::Expression(expression) => expression.requests(context),
                Resource::Type(ty) => ty.requests(context),
            })
            .collect()
    }
}

impl Requested for Catch {
    fn requests(&self, context: &Context) -> Vec<Request> {
        [
            self.modifiers.requests(context),
            std::iter::once(&self.first)
                .chain(self.rest.iter().map(|(_, ty)| ty))
                .flat_map(|ty| ty.as_ref().requests(context))
                .collect(),
            self.dimensions
                .iter()
                .flat_map(|dimension| dimension.requests(context))
                .collect(),
            self.body.requests(context),
        ]
        .concat()
    }
}

impl Requested for Switch {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.selector
            .requests(context)
            .into_iter()
            .chain(self.block.entries.iter().flat_map(|entry| {
                match entry {
                    Entry::Rule { label, body, .. } => [
                        label.requests(context),
                        match body {
                            RuleBody::Block(block) => block.requests(context),
                            RuleBody::Throw(thrown) => thrown.value.requests(context),
                            RuleBody::Expression { expression, .. } => expression.requests(context),
                            RuleBody::Value { value, .. } => value.requests(context),
                        },
                    ]
                    .concat(),
                    Entry::Group {
                        label, statements, ..
                    } => [
                        label.requests(context),
                        self::statements(statements, context),
                    ]
                    .concat(),
                }
            }))
            .collect()
    }
}

impl Requested for Label {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            Label::Default(_) => Vec::new(),
            Label::Case { labels, guard, .. } => labels
                .requests(context)
                .into_iter()
                .chain(
                    guard
                        .iter()
                        .flat_map(|guard| guard.condition.requests(context)),
                )
                .collect(),
        }
    }
}

impl Requested for CaseLabels {
    fn requests(&self, context: &Context) -> Vec<Request> {
        std::iter::once(&self.first)
            .chain(self.rest.iter().map(|(_, label)| label))
            .flat_map(|label| match label {
                CaseLabel::Default(_) => Vec::new(),
                CaseLabel::Null(expression) | CaseLabel::Constant(expression) => {
                    expression.requests(context)
                }
                CaseLabel::Pattern(pattern) => pattern.requests(context),
            })
            .collect()
    }
}

impl Requested for Pattern {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            Pattern::Any { .. } => Vec::new(),
            Pattern::Binding {
                modifiers,
                ty,
                rest,
                ..
            } => [
                modifiers.requests(context),
                ty.requests(context),
                rest.requests(context),
            ]
            .concat(),
            Pattern::Record {
                modifiers,
                ty,
                rest,
                components,
            } => [
                modifiers.requests(context),
                ty.requests(context),
                rest.requests(context),
                components.requests(context),
            ]
            .concat(),
        }
    }
}

impl Requested for Components {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.listed
            .iter()
            .flat_map(|(first, rest)| {
                std::iter::once(first).chain(rest.iter().map(|(_, pattern)| pattern))
            })
            .flat_map(|pattern| pattern.requests(context))
            .collect()
    }
}

impl Requested for Assigned {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.target
            .requests(context)
            .into_iter()
            .chain(
                self.value
                    .iter()
                    .flat_map(|(_, value)| value.requests(context)),
            )
            .collect()
    }
}

impl Requested for Conditioned {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.condition
            .requests(context)
            .into_iter()
            .chain(self.branches.iter().flat_map(|branches| {
                [
                    branches.then.requests(context),
                    branches.otherwise.requests(context),
                ]
                .concat()
            }))
            .collect()
    }
}

impl Requested for Operation {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            Operation::Operand(operand) => operand.requests(context),
            Operation::Binary(left, _, _, right) => {
                [left.requests(context), right.requests(context)].concat()
            }
            Operation::TypeTest(tested, _, target) => {
                [tested.requests(context), target.requests(context)].concat()
            }
        }
    }
}

impl Requested for Target {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            Target::Type(tested) | Target::Binding(tested, _) => tested.requests(context),
            Target::Record(tested, components) => {
                [tested.requests(context), components.requests(context)].concat()
            }
        }
    }
}

impl Requested for Tested {
    fn requests(&self, context: &Context) -> Vec<Request> {
        let ty = match &self.ty {
            TestedType::Void(ty) => ty.as_ref().requests(context),
            TestedType::Type {
                ty,
                arguments,
                rest,
                referenced,
            } => [
                ty.as_ref().requests(context),
                arguments
                    .iter()
                    .flat_map(|arguments| arguments.requests(context))
                    .collect(),
                rest.requests(context),
                referenced
                    .iter()
                    .flat_map(|referenced| referenced.requests(context))
                    .collect(),
            ]
            .concat(),
        };
        [self.modifiers.requests(context), ty].concat()
    }
}

impl Requested for Referenced {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.rest
            .iter()
            .flat_map(|rest| rest.requests(context))
            .chain(
                self.continued
                    .iter()
                    .flat_map(|continued| continued.requests(context)),
            )
            .collect()
    }
}

impl Requested for Operated {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            Operated::Conditioned(conditioning, value) => {
                let conditioned = match conditioning {
                    Conditioning::Stepped(first, rest, branches) => std::iter::once(first)
                        .chain(rest)
                        .flat_map(|enclosing| match enclosing {
                            Enclosing::Binary(_, operation) => operation.requests(context),
                            Enclosing::TypeTest(_, target) => target.requests(context),
                        })
                        .chain(branches.iter().flat_map(|branches| {
                            [
                                branches.then.requests(context),
                                branches.otherwise.requests(context),
                            ]
                            .concat()
                        }))
                        .collect(),
                    Conditioning::Branched(branches) => [
                        branches.then.requests(context),
                        branches.otherwise.requests(context),
                    ]
                    .concat(),
                };
                conditioned
                    .into_iter()
                    .chain(value.iter().flat_map(|(_, value)| value.requests(context)))
                    .collect()
            }
            Operated::Assigned((_, value)) => value.requests(context),
        }
    }
}

impl Requested for Operand {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            Operand::Lambda(lambda, rest) => {
                [lambda.requests(context), rest.requests(context)].concat()
            }
            Operand::Cast(cast) => [
                cast.ty.as_ref().requests(context),
                cast.bounds
                    .iter()
                    .flat_map(|(_, bound)| bound.as_ref().requests(context))
                    .collect(),
                cast.operand.requests(context),
            ]
            .concat(),
            Operand::Named(named) => named.requests(context),
            Operand::Basic(basic) => basic.requests(context),
            Operand::Parenthesized(parenthesized, rest) => [
                parenthesized.expression.requests(context),
                rest.requests(context),
            ]
            .concat(),
            Operand::Headed(head, rest) => {
                [head.requests(context), rest.requests(context)].concat()
            }
            Operand::Annotated(.., split) => split.requests(context),
            Operand::AnnotatedName(name) => name.requests(context),
            Operand::Prefix(_, operand) | Operand::Postfix(operand, _) => operand.requests(context),
        }
    }
}

impl Requested for Lambda {
    fn requests(&self, context: &Context) -> Vec<Request> {
        let parameters = match &self.parameters {
            LambdaParameters::Single(_) | LambdaParameters::Implicit(_) => Vec::new(),
            LambdaParameters::Explicit(declarations) => declarations
                .listed
                .iter()
                .flat_map(|(_, (first, rest))| {
                    std::iter::once(first).chain(rest.iter().map(|(_, parameter)| parameter))
                })
                .flat_map(|parameter| parameter.requests(context))
                .collect(),
        };
        let body = match &self.body {
            LambdaBody::Block(block) => block.requests(context),
            LambdaBody::Expression(expression) => expression.requests(context),
        };
        let parentheses = match &self.parameters {
            LambdaParameters::Implicit(Enclosed {
                open,
                listed: (Implicit { name: Some(_) }, rest),
                close,
            }) if rest.is_empty()
                && !context
                    .comments
                    .iter()
                    .any(|comment| (open.token.start..close.token.end).contains(comment)) =>
            {
                vec![
                    Request::Range(open.token.start, open.token.end),
                    Request::Range(close.token.start, close.token.end),
                ]
            }
            LambdaParameters::Single(_)
            | LambdaParameters::Implicit(_)
            | LambdaParameters::Explicit(_) => Vec::new(),
        };
        [parameters, body, parentheses].concat()
    }
}

impl Requested for ExplicitParameter {
    fn requests(&self, context: &Context) -> Vec<Request> {
        [
            self.modifiers.requests(context),
            self.declared.requests(context),
            self.rest.requests(context),
            self.varargs
                .iter()
                .flat_map(|(annotations, _)| annotations.requests(context))
                .collect(),
            self.dimensions
                .iter()
                .flat_map(|dimension| dimension.requests(context))
                .collect(),
        ]
        .concat()
    }
}

impl Requested for Named {
    fn requests(&self, context: &Context) -> Vec<Request> {
        let read = match &self.read {
            Read::Typed { typed, .. } => typed.requests(context),
            Read::ClassLiteral { .. } | Read::Referenced { .. } => Vec::new(),
            Read::Qualified(qualident) => qualident.requests(context),
        };
        [read, self.rest.requests(context)].concat()
    }
}

impl Requested for Typed {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            Typed::Array(arrayed) => std::iter::once(&arrayed.first)
                .chain(&arrayed.dimensions)
                .flat_map(|dimension| dimension.requests(context))
                .collect(),
            Typed::Generic(generic) => generic
                .arguments
                .requests(context)
                .into_iter()
                .chain(
                    generic
                        .members
                        .iter()
                        .flat_map(|(_, (_, arguments))| arguments)
                        .flat_map(|arguments| arguments.requests(context)),
                )
                .chain(
                    generic
                        .dimensions
                        .iter()
                        .flat_map(|dimension| dimension.requests(context)),
                )
                .collect(),
        }
    }
}

impl Requested for BasicTerm {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            BasicTerm::Primitive {
                dimensions, rest, ..
            } => dimensions
                .iter()
                .flat_map(|dimension| dimension.requests(context))
                .chain(rest.requests(context))
                .collect(),
            BasicTerm::Void { rest, .. } => rest.requests(context),
        }
    }
}

impl Requested for Head {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            Head::Literal(_) | Head::Negative(..) => Vec::new(),
            Head::This(_, call) => call
                .iter()
                .flat_map(|call| call.requests(context))
                .collect(),
            Head::Super(_, suffix) => suffix.requests(context),
            Head::Created(creator) => creator.requests(context),
            Head::Invocation {
                arguments, call, ..
            } => [arguments.requests(context), call.requests(context)].concat(),
            Head::Switch(switch) => switch.requests(context),
        }
    }
}

impl Requested for Rest {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            Rest::Index(index) => index.index.requests(context),
            Rest::Reference(reference) => reference.requests(context),
            Rest::Dotted(_, Dotted::Super(_, call)) => call.requests(context),
            Rest::Dotted(_, Dotted::Created(inner)) => inner.requests(context),
            Rest::Dotted(_, Dotted::Select(select)) => select.requests(context),
        }
    }
}

impl Requested for Reference {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.arguments
            .iter()
            .flat_map(|arguments| arguments.requests(context))
            .collect()
    }
}

impl Requested for Select {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            Select::Field(_) => Vec::new(),
            Select::Invoked(invoked) => invoked.requests(context),
        }
    }
}

impl Requested for Invoked {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.arguments
            .iter()
            .flat_map(|arguments| arguments.requests(context))
            .chain(self.call.requests(context))
            .collect()
    }
}

impl Requested for SuperSuffix {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            SuperSuffix::Call(call) => call.requests(context),
            SuperSuffix::Reference(reference) => reference.requests(context),
            SuperSuffix::Select(_, select) => select.requests(context),
        }
    }
}

impl<A: Requested> Requested for Call<A> {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.listed
            .iter()
            .flat_map(|(first, rest)| {
                std::iter::once(first.as_ref()).chain(rest.iter().map(|(_, argument)| argument))
            })
            .flat_map(|argument| argument.requests(context))
            .collect()
    }
}

impl Requested for Qualident {
    fn requests(&self, context: &Context) -> Vec<Request> {
        let end = match &self.end {
            None => Vec::new(),
            Some(End::Call(call)) => call.requests(context),
            Some(End::Index(index)) => index.index.requests(context),
            Some(End::Dotted(_, qualified)) => match qualified.as_ref() {
                Qualified::Class(_) | Qualified::This(_) => Vec::new(),
                Qualified::Super(_, suffix) => suffix.requests(context),
                Qualified::Created(inner) => inner.requests(context),
                Qualified::Invoked(invoked) => invoked.requests(context),
            },
        };
        self.segments
            .iter()
            .flat_map(|(_, segment)| match segment {
                Segment::Field(_) => Vec::new(),
                Segment::Typed(arguments, _) => arguments.requests(context),
            })
            .chain(end)
            .collect()
    }
}

impl Requested for Creator {
    fn requests(&self, context: &Context) -> Vec<Request> {
        let created = match &self.created {
            Created::Class(instance) => instance.requests(context),
            Created::Initialized {
                base,
                first,
                more,
                initializer,
            } => [
                base.requests(context),
                std::iter::once(first)
                    .chain(more)
                    .flat_map(|dimension| dimension.requests(context))
                    .collect(),
                initializer.requests(context),
            ]
            .concat(),
            Created::Sized {
                base,
                first,
                more,
                empty,
            } => [
                base.requests(context),
                std::iter::once(first)
                    .chain(more)
                    .flat_map(|sized| sized.requests(context))
                    .collect(),
                empty
                    .iter()
                    .flat_map(|dimension| dimension.requests(context))
                    .collect(),
            ]
            .concat(),
        };
        self.arguments
            .iter()
            .flat_map(|arguments| arguments.requests(context))
            .chain(created)
            .collect()
    }
}

impl<A: Requested> Requested for Instance<A> {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.body
            .iter()
            .flat_map(|body| body.members.iter().filter_map(EMPTY))
            .map(Request::Semicolon)
            .chain(
                self.annotations
                    .iter()
                    .flat_map(|annotation| annotation.requests(context)),
            )
            .chain(self.class.requests(context))
            .chain(self.call.requests(context))
            .chain(self.body.iter().flat_map(|body| body.requests(context)))
            .collect()
    }
}

impl Requested for Inner {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.arguments
            .iter()
            .flat_map(|arguments| arguments.requests(context))
            .chain(self.instance.requests(context))
            .collect()
    }
}

impl Requested for Sized {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.annotations
            .iter()
            .flat_map(|annotation| annotation.requests(context))
            .chain(self.size.requests(context))
            .collect()
    }
}

impl Requested for AnnotatedReference {
    fn requests(&self, context: &Context) -> Vec<Request> {
        let (first, rest) = &self.annotations;
        let qualifier = match &self.qualifier {
            Qualifier::Names { .. } | Qualifier::Super(_) => Vec::new(),
            Qualifier::QualifiedSuper { segments, .. } => segments
                .iter()
                .flat_map(|(_, segment)| match segment {
                    Segment::Field(_) => Vec::new(),
                    Segment::Typed(arguments, _) => arguments.requests(context),
                })
                .collect(),
            Qualifier::Selected(selected) => selected.requests(context),
        };
        std::iter::once(first)
            .chain(rest)
            .flat_map(|annotation| annotation.requests(context))
            .chain(qualifier)
            .chain(self.reference.requests(context))
            .collect()
    }
}

impl Requested for Selected {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            Selected::Lambda(lambda, rest) => {
                [lambda.requests(context), rest.requests(context)].concat()
            }
            Selected::Named { read, rest, .. } => {
                let read = match read.as_ref() {
                    Unreferenced::Typed { typed, .. } => typed.requests(context),
                    Unreferenced::ClassLiteral { .. } => Vec::new(),
                    Unreferenced::Qualified(qualident) => qualident.requests(context),
                };
                [read, rest.requests(context)].concat()
            }
            Selected::Referenced {
                reference, rest, ..
            } => [reference.requests(context), rest.requests(context)].concat(),
            Selected::Basic(basic) => basic.requests(context),
            Selected::Parenthesized(parenthesized, rest) => [
                parenthesized.expression.requests(context),
                rest.requests(context),
            ]
            .concat(),
            Selected::Headed(head, rest) => {
                [head.requests(context), rest.requests(context)].concat()
            }
        }
    }
}

impl Requested for AnnotatedName {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.class
            .iter()
            .flat_map(|(_, (annotations, _))| annotations)
            .flat_map(|annotation| annotation.requests(context))
            .chain(self.qualident.requests(context))
            .chain(self.rest.requests(context))
            .collect()
    }
}

impl Requested for TypeOrVoid {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            TypeOrVoid::Void { annotations, .. } => annotations
                .iter()
                .flat_map(|annotation| annotation.requests(context))
                .collect(),
            TypeOrVoid::Type(ty) => ty.requests(context),
        }
    }
}

impl<A: Requested> Requested for Type<A> {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.base
            .requests(context)
            .into_iter()
            .chain(
                self.dimensions
                    .iter()
                    .flat_map(|dimension| dimension.requests(context)),
            )
            .collect()
    }
}

impl<A: Requested> Requested for Base<A> {
    fn requests(&self, context: &Context) -> Vec<Request> {
        let kind = match &self.kind {
            BaseKind::Primitive(_) => Vec::new(),
            BaseKind::Class(class) => class.requests(context),
        };
        self.annotations
            .iter()
            .flat_map(|annotation| annotation.requests(context))
            .chain(kind)
            .collect()
    }
}

impl<A: Requested> Requested for ClassType<A> {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.arguments
            .iter()
            .flat_map(|arguments| arguments.requests(context))
            .chain(self.members.iter().flat_map(|member| {
                member
                    .annotations
                    .iter()
                    .flat_map(|annotation| annotation.requests(context))
                    .chain(
                        member
                            .arguments
                            .iter()
                            .flat_map(|arguments| arguments.requests(context)),
                    )
                    .collect::<Vec<Request>>()
            }))
            .collect()
    }
}

impl<A: Requested> Requested for TypeArguments<A> {
    fn requests(&self, context: &Context) -> Vec<Request> {
        std::iter::once(self.first.as_ref())
            .chain(self.rest.iter().map(|(_, argument)| argument))
            .flat_map(|argument| argument.requests(context))
            .collect()
    }
}

impl<A: Requested> Requested for CreatorArguments<A> {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            CreatorArguments::Diamond { .. } => Vec::new(),
            CreatorArguments::Arguments(arguments) => arguments.requests(context),
        }
    }
}

impl Requested for Argument {
    fn requests(&self, context: &Context) -> Vec<Request> {
        match self {
            Argument::Type(ty) => ty.requests(context),
            Argument::Wildcard {
                annotations, bound, ..
            } => annotations
                .iter()
                .flat_map(|annotation| annotation.requests(context))
                .chain(bound.iter().flat_map(|(_, ty)| ty.requests(context)))
                .collect(),
        }
    }
}

impl Requested for ArgumentType {
    fn requests(&self, context: &Context) -> Vec<Request> {
        [self.ty.requests(context), self.rest.requests(context)].concat()
    }
}

impl Requested for TypeRest {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.selected
            .iter()
            .flat_map(|selected| selected.requests(context))
            .chain(
                self.bracketed
                    .iter()
                    .flat_map(|bracketed| bracketed.requests(context)),
            )
            .collect()
    }
}

impl Requested for TypeSelected {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.type_annotations
            .iter()
            .flat_map(|annotation| annotation.requests(context))
            .chain(
                self.arguments
                    .iter()
                    .flat_map(|arguments| arguments.requests(context)),
            )
            .collect()
    }
}

impl Requested for Bracketed {
    fn requests(&self, context: &Context) -> Vec<Request> {
        std::iter::once(&self.first)
            .chain(&self.dimensions)
            .flat_map(|dimension| dimension.requests(context))
            .collect()
    }
}

impl Requested for Dimension {
    fn requests(&self, context: &Context) -> Vec<Request> {
        self.annotations
            .iter()
            .flat_map(|annotation| annotation.requests(context))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::ast_cleanups;
    use crate::parser;

    #[test]
    fn when_ast_cleanups_with_semicolons_in_declarations_then_returns_them_dropped() {
        let cases = [
            (
                "@B(g(() -> { ; })) package p;\n",
                "@B(g(() -> {})) package p;\n",
            ),
            (
                "@B(g(() -> { ; })) module m {}\n",
                "@B(g(() -> {})) module m {}\n",
            ),
            ("void main() { ; }\n", "void main() {}\n"),
            (
                "final class C { @B int x; @B(v = g(() -> { ; })) int y; @B(g(() -> { ; })) int z; }\n",
                "final class C { @B int x; @B(v = g(() -> {})) int y; @B(g(() -> {})) int z; }\n",
            ),
            (
                "class C { @B(@D(g(() -> { ; }))) int x; @B({g(() -> { ; }), }) int y; @B({}) int z; @B({,}) int w; }\n",
                "class C { @B(@D(g(() -> {}))) int x; @B({g(() -> {}), }) int y; @B({}) int z; @B({,}) int w; }\n",
            ),
            (
                "class C<@B(g(() -> { ; })) T extends D & @B(g(() -> { ; })) E> extends @B(g(() -> { ; })) F implements @B(g(() -> { ; })) G, @B(g(() -> { ; })) H { ; }\n",
                "class C<@B(g(() -> {})) T extends D & @B(g(() -> {})) E> extends @B(g(() -> {})) F implements @B(g(() -> {})) G, @B(g(() -> {})) H {}\n",
            ),
            (
                "interface I<@B(g(() -> { ; })) T> extends @B(g(() -> { ; })) J { ; }\n",
                "interface I<@B(g(() -> {})) T> extends @B(g(() -> {})) J {}\n",
            ),
            (
                "record R<@B(g(() -> { ; })) T>(@B(g(() -> { ; })) int a, D @B(g(() -> { ; })) ... b) implements @B(g(() -> { ; })) J { ; }\n",
                "record R<@B(g(() -> {})) T>(@B(g(() -> {})) int a, D @B(g(() -> {})) ... b) implements @B(g(() -> {})) J {}\n",
            ),
            (
                "enum E implements @B(g(() -> { ; })) J { @B(g(() -> { ; })) X(g(() -> { ; })) { void f() { ; } }, Y }\n",
                "enum E implements @B(g(() -> {})) J { @B(g(() -> {})) X(g(() -> {})) { void f() {} }, Y }\n",
            ),
            (
                "class C { static { ; } { ; } C() { ; } class D { ; } }\n",
                "class C { static {} {} C() {} class D {} }\n",
            ),
            (
                "record R(int a) { @B(g(() -> { ; })) <T> R { ; } }\n",
                "record R(int a) { @B(g(() -> {})) <T> R {} }\n",
            ),
            (
                "class C { <@B(g(() -> { ; })) T> @B(g(() -> { ; })) int[] f(@B(g(() -> { ; })) int a, D @B(g(() -> { ; })) ... b) @B(g(() -> { ; })) [] throws @B(g(() -> { ; })) E, @B(g(() -> { ; })) F { ; } }\n",
                "class C { <@B(g(() -> {})) T> @B(g(() -> {})) int[] f(@B(g(() -> {})) int a, D @B(g(() -> {})) ... b) @B(g(() -> {})) [] throws @B(g(() -> {})) E, @B(g(() -> {})) F {} }\n",
            ),
            (
                "abstract class C { <T> @B(g(() -> { ; })) void f(@B(g(() -> { ; })) C this) { ; } abstract void h(); }\n",
                "abstract class C { <T> @B(g(() -> {})) void f(@B(g(() -> {})) C this) {} abstract void h(); }\n",
            ),
            (
                "@interface I { int a() default g(() -> { ; }); }\n",
                "@interface I { int a() default g(() -> {}); }\n",
            ),
            (
                "class C { @B(g(() -> { ; })) int a @B(g(() -> { ; })) [] = g(() -> { ; }), b = {g(() -> { ; }), {}}, c = {}, d = {,}; }\n",
                "class C { @B(g(() -> {})) int a @B(g(() -> {})) [] = g(() -> {}), b = {g(() -> {}), {}}, c = {}, d = {,}; }\n",
            ),
            (
                "<T> @B(int @B(g(() -> { ; })) [] m() { ; }\n",
                "<T> @B(int @B(g(() -> {})) [] m() {}\n",
            ),
            ("import p.Q;\n;\nclass C {}\n", "import p.Q;\nclass C {}\n"),
            (
                "enum E { X, Y; ; void h() {} }\n",
                "enum E { X, Y;void h() {} }\n",
            ),
            ("enum E { ; void f() {} }\n", "enum E { ; void f() {} }\n"),
            ("enum E { ; ; void f() {} }\n", "enum E { ;void f() {} }\n"),
            (
                "class C { void f() { switch (a) { case 1: ; } } }\n",
                "class C { void f() { switch (a) { case 1:} } }\n",
            ),
        ];
        for (source, expected) in cases {
            let unit = parser::parse(source).ok();

            let cleaned = unit.map(|unit| ast_cleanups(source, &unit));

            assert_eq!(cleaned.as_deref(), Some(expected), "{source:?}");
        }
    }

    #[test]
    fn when_ast_cleanups_with_semicolons_in_statements_then_returns_them_dropped() {
        let cases = [
            (
                "class C { void f() { int a = g(() -> { ; }); final int b = g(() -> { ; }); class D { { ; } } l: { ; } g(() -> { ; }); { ; } } }\n",
                "class C { void f() { int a = g(() -> {}); final int b = g(() -> {}); class D { {} } l: {} g(() -> {}); {} } }\n",
            ),
            (
                "class C { void f() { if (g(() -> { ; })) { ; } else { ; } if (a) { ; } } }\n",
                "class C { void f() { if (g(() -> {})) {} else {} if (a) {} } }\n",
            ),
            (
                "class C { void f() { while (g(() -> { ; })) { ; } do { ; } while (g(() -> { ; })); } }\n",
                "class C { void f() { while (g(() -> {})) {} do {} while (g(() -> {})); } }\n",
            ),
            (
                "class C { void f() { for (int i = g(() -> { ; }); g(() -> { ; }); i = g(() -> { ; })) { ; } for (;;) { ; } for (i = 0, j = 0; ; i++, j++) { ; } } }\n",
                "class C { void f() { for (int i = g(() -> {}); g(() -> {}); i = g(() -> {})) {} for (;;) {} for (i = 0, j = 0; ; i++, j++) {} } }\n",
            ),
            (
                "class C { void f() { for (int x : g(() -> { ; })) { ; } } }\n",
                "class C { void f() { for (int x : g(() -> {})) {} } }\n",
            ),
            (
                "class C { void f() { try (D d = g(() -> { ; }); g(() -> { ; }).h; d) { ; } catch (final @B(g(() -> { ; })) E | F e) { ; } finally { ; } } }\n",
                "class C { void f() { try (D d = g(() -> {}); g(() -> {}).h; d) {} catch (final @B(g(() -> {})) E | F e) {} finally {} } }\n",
            ),
            (
                "class C { void f() { try { ; } catch (E e) { ; } catch (F f) { ; } try { ; } finally { ; } } }\n",
                "class C { void f() { try {} catch (E e) {} catch (F f) {} try {} finally {} } }\n",
            ),
            (
                "class C { void f() { synchronized (g(() -> { ; })) { ; } return g(() -> { ; }); } }\n",
                "class C { void f() { synchronized (g(() -> {})) {} return g(() -> {}); } }\n",
            ),
            (
                "class C { void f() { return; } }\n",
                "class C { void f() { return; } }\n",
            ),
            (
                "class C { void f() { throw g(() -> { ; }); } }\n",
                "class C { void f() { throw g(() -> {}); } }\n",
            ),
            (
                "class C { void f() { while (a) { break; } while (a) { continue; } assert g(() -> { ; }) : g(() -> { ; }); assert a; } }\n",
                "class C { void f() { while (a) { break; } while (a) { continue; } assert g(() -> {}) : g(() -> {}); assert a; } }\n",
            ),
            (
                "class C { void f() { switch (g(() -> { ; })) { case 1 -> { ; } case 2 -> throw g(() -> { ; }); case 3 -> g(() -> { ; }); default -> { ; } } } }\n",
                "class C { void f() { switch (g(() -> {})) { case 1 -> {} case 2 -> throw g(() -> {}); case 3 -> g(() -> {}); default -> {} } } }\n",
            ),
            (
                "class C { void f() { int v = switch (a) { case 1 -> g(() -> { ; }); case 2: yield g(() -> { ; }); default: yield 0; }; } }\n",
                "class C { void f() { int v = switch (a) { case 1 -> g(() -> {}); case 2: yield g(() -> {}); default: yield 0; }; } }\n",
            ),
            (
                "class C { void f() { switch (o) { case null, default -> { ; } case D d when g(() -> { ; }) -> { ; } case R(final @B(g(() -> { ; })) D d, var _) -> { ; } case g(() -> { ; }) -> { ; } } } }\n",
                "class C { void f() { switch (o) { case null, default -> {} case D d when g(() -> {}) -> {} case R(final @B(g(() -> {})) D d, var _) -> {} case g(() -> {}) -> {} } } }\n",
            ),
        ];
        for (source, expected) in cases {
            let unit = parser::parse(source).ok();

            let cleaned = unit.map(|unit| ast_cleanups(source, &unit));

            assert_eq!(cleaned.as_deref(), Some(expected), "{source:?}");
        }
    }

    #[test]
    fn when_ast_cleanups_with_semicolons_in_expressions_then_returns_them_dropped() {
        let cases = [
            (
                "class C { void f() { a = g(() -> { ; }); } }\n",
                "class C { void f() { a = g(() -> {}); } }\n",
            ),
            (
                "class C { Object o = a ? g(() -> { ; }) : g(() -> { ; }); }\n",
                "class C { Object o = a ? g(() -> {}) : g(() -> {}); }\n",
            ),
            (
                "class C { Object o = g(() -> { ; }) + g(() -> { ; }); }\n",
                "class C { Object o = g(() -> {}) + g(() -> {}); }\n",
            ),
            (
                "class C { Object o = g(() -> { ; }) instanceof @B(g(() -> { ; })) D; }\n",
                "class C { Object o = g(() -> {}) instanceof @B(g(() -> {})) D; }\n",
            ),
            (
                "class C { Object o = o instanceof final @B(g(() -> { ; })) D d; }\n",
                "class C { Object o = o instanceof final @B(g(() -> {})) D d; }\n",
            ),
            (
                "class C { Object o = o instanceof R(D d); }\n",
                "class C { Object o = o instanceof R(D d); }\n",
            ),
            (
                "class C { Object o = o instanceof D<@B(g(() -> { ; })) E>.F[]; }\n",
                "class C { Object o = o instanceof D<@B(g(() -> {})) E>.F[]; }\n",
            ),
            (
                "class C { Object o = (@B(g(() -> { ; })) D & @B(g(() -> { ; })) E) g(() -> { ; }); }\n",
                "class C { Object o = (@B(g(() -> {})) D & @B(g(() -> {})) E) g(() -> {}); }\n",
            ),
            (
                "class C { Object o = D<@B(g(() -> { ; })) E>.F::m; }\n",
                "class C { Object o = D<@B(g(() -> {})) E>.F::m; }\n",
            ),
            (
                "class C { Object o = D @B(g(() -> { ; })) []::new; }\n",
                "class C { Object o = D @B(g(() -> {})) []::new; }\n",
            ),
            (
                "class C { Object o = D[].class; }\n",
                "class C { Object o = D[].class; }\n",
            ),
            (
                "class C { Object o = int[].class; }\n",
                "class C { Object o = int[].class; }\n",
            ),
            (
                "class C { Object o = void.class; }\n",
                "class C { Object o = void.class; }\n",
            ),
            (
                "class C { Object o = (g(() -> { ; })).h; }\n",
                "class C { Object o = (g(() -> {})).h; }\n",
            ),
            (
                "class C { Object o = -1; }\n",
                "class C { Object o = -1; }\n",
            ),
            (
                "class C { Object o = <T>this(g(() -> { ; })); }\n",
                "class C { Object o = <T>this(g(() -> {})); }\n",
            ),
            (
                "class C { Object o = super.m(g(() -> { ; })); }\n",
                "class C { Object o = super.m(g(() -> {})); }\n",
            ),
            (
                "class C { Object o = super::<@B(g(() -> { ; })) T>m; }\n",
                "class C { Object o = super::<@B(g(() -> {})) T>m; }\n",
            ),
            (
                "class C { Object o = super(g(() -> { ; })); }\n",
                "class C { Object o = super(g(() -> {})); }\n",
            ),
            (
                "class C { Object o = this(g(() -> { ; })); }\n",
                "class C { Object o = this(g(() -> {})); }\n",
            ),
            (
                "class C { Object o = this; }\n",
                "class C { Object o = this; }\n",
            ),
            (
                "class C { Object o = switch (a) { default -> g(() -> { ; }); }; }\n",
                "class C { Object o = switch (a) { default -> g(() -> {}); }; }\n",
            ),
            (
                "class C { Object o = -g(() -> { ; }); }\n",
                "class C { Object o = -g(() -> {}); }\n",
            ),
            (
                "class C { Object o = a++; }\n",
                "class C { Object o = a++; }\n",
            ),
            (
                "class C { Object o = a[g(() -> { ; })]; }\n",
                "class C { Object o = a[g(() -> {})]; }\n",
            ),
            (
                "class C { Object o = a::<@B(g(() -> { ; })) T>m; }\n",
                "class C { Object o = a::<@B(g(() -> {})) T>m; }\n",
            ),
            (
                "class C { Object o = a.super(g(() -> { ; })); }\n",
                "class C { Object o = a.super(g(() -> {})); }\n",
            ),
            (
                "class C { Object o = a.new <@B(g(() -> { ; })) T> D(g(() -> { ; })) { ; }; }\n",
                "class C { Object o = a.new <@B(g(() -> {})) T> D(g(() -> {})) {}; }\n",
            ),
            (
                "class C { Object o = a.<@B(g(() -> { ; })) T>m(g(() -> { ; })).h; }\n",
                "class C { Object o = a.<@B(g(() -> {})) T>m(g(() -> {})).h; }\n",
            ),
            (
                "class C { Object o = a.b.<@B(g(() -> { ; })) T>c(g(() -> { ; })); }\n",
                "class C { Object o = a.b.<@B(g(() -> {})) T>c(g(() -> {})); }\n",
            ),
            (
                "class C { Object o = a.b(g(() -> { ; })); }\n",
                "class C { Object o = a.b(g(() -> {})); }\n",
            ),
            (
                "class C { Object o = a.b[g(() -> { ; })]; }\n",
                "class C { Object o = a.b[g(() -> {})]; }\n",
            ),
            (
                "class C { Object o = a.b.class; }\n",
                "class C { Object o = a.b.class; }\n",
            ),
            (
                "class C { Object o = a.b.this; }\n",
                "class C { Object o = a.b.this; }\n",
            ),
            (
                "class C { Object o = a.b.super.m(g(() -> { ; })); }\n",
                "class C { Object o = a.b.super.m(g(() -> {})); }\n",
            ),
            (
                "class C { Object o = a.b.new D(g(() -> { ; })); }\n",
                "class C { Object o = a.b.new D(g(() -> {})); }\n",
            ),
            (
                "class C { Object o = a.b.<@B(g(() -> { ; })) T>m(g(() -> { ; })); }\n",
                "class C { Object o = a.b.<@B(g(() -> {})) T>m(g(() -> {})); }\n",
            ),
            (
                "class C { Object o = new <@B(g(() -> { ; })) T> D(); }\n",
                "class C { Object o = new <@B(g(() -> {})) T> D(); }\n",
            ),
            (
                "class C { Object o = new @B(g(() -> { ; })) D<@B(g(() -> { ; })) E>.@B(g(() -> { ; })) F<@B(g(() -> { ; })) G>(g(() -> { ; })) { ; }; }\n",
                "class C { Object o = new @B(g(() -> {})) D<@B(g(() -> {})) E>.@B(g(() -> {})) F<@B(g(() -> {})) G>(g(() -> {})) {}; }\n",
            ),
            (
                "class C { Object o = new D<>(); }\n",
                "class C { Object o = new D<>(); }\n",
            ),
            (
                "class C { Object o = new int @B(g(() -> { ; })) [] {g(() -> { ; })}; }\n",
                "class C { Object o = new int @B(g(() -> {})) [] {g(() -> {})}; }\n",
            ),
            (
                "class C { Object o = new int[g(() -> { ; })] @B(g(() -> { ; })) [] []; }\n",
                "class C { Object o = new int[g(() -> {})] @B(g(() -> {})) [] []; }\n",
            ),
            (
                "class C { Object o = @B(g(() -> { ; })) a.b::m; }\n",
                "class C { Object o = @B(g(() -> {})) a.b::m; }\n",
            ),
            (
                "class C { Object o = @B(g(() -> { ; })) super::m; }\n",
                "class C { Object o = @B(g(() -> {})) super::m; }\n",
            ),
            (
                "class C { Object o = @B(g(() -> { ; })) a.b.super::m; }\n",
                "class C { Object o = @B(g(() -> {})) a.b.super::m; }\n",
            ),
            (
                "class C { Object o = @B(g(() -> { ; })) a.<@B(g(() -> { ; })) T>b.super::m; }\n",
                "class C { Object o = @B(g(() -> {})) a.<@B(g(() -> {})) T>b.super::m; }\n",
            ),
            (
                "class C { Object o = @B(g(() -> { ; })) a::<@B(g(() -> { ; })) T>m::n; }\n",
                "class C { Object o = @B(g(() -> {})) a::<@B(g(() -> {})) T>m::n; }\n",
            ),
            (
                "class C { Object o = @B(g(() -> { ; })) a.b(g(() -> { ; }))::m; }\n",
                "class C { Object o = @B(g(() -> {})) a.b(g(() -> {}))::m; }\n",
            ),
            (
                "class C { Object o = @B(g(() -> { ; })) a.b::<@B(g(() -> { ; })) T>m; }\n",
                "class C { Object o = @B(g(() -> {})) a.b::<@B(g(() -> {})) T>m; }\n",
            ),
            (
                "class C { Object o = @B(g(() -> { ; })) int[]::new; }\n",
                "class C { Object o = @B(g(() -> {})) int[]::new; }\n",
            ),
            (
                "class C { Object o = @B(g(() -> { ; })) (g(() -> { ; }))::m; }\n",
                "class C { Object o = @B(g(() -> {})) (g(() -> {}))::m; }\n",
            ),
            (
                "class C { Object o = @B(g(() -> { ; })) new D(g(() -> { ; }))::m; }\n",
                "class C { Object o = @B(g(() -> {})) new D(g(() -> {}))::m; }\n",
            ),
            (
                "class C { Object o = @B(g(() -> { ; })) D<@B(g(() -> { ; })) E>::m; }\n",
                "class C { Object o = @B(g(() -> {})) D<@B(g(() -> {})) E>::m; }\n",
            ),
            (
                "class C { void f() { a.@B(g(() -> { ; })) b.c(g(() -> { ; })).h(g(() -> { ; })); } }\n",
                "class C { void f() { a.@B(g(() -> {})) b.c(g(() -> {})).h(g(() -> {})); } }\n",
            ),
            (
                "class C { Object o = (@B(g(() -> { ; })) final E b @B(g(() -> { ; })) [], D @B(g(() -> { ; })) ... a) -> { ; }; }\n",
                "class C { Object o = (@B(g(() -> {})) final E b @B(g(() -> {})) [], D @B(g(() -> {})) ... a) -> {}; }\n",
            ),
            (
                "class C { Object o = (a, b) -> g(() -> { ; }); }\n",
                "class C { Object o = (a, b) -> g(() -> {}); }\n",
            ),
        ];
        for (source, expected) in cases {
            let unit = parser::parse(source).ok();

            let cleaned = unit.map(|unit| ast_cleanups(source, &unit));

            assert_eq!(cleaned.as_deref(), Some(expected), "{source:?}");
        }
    }

    #[test]
    fn when_ast_cleanups_with_semicolons_in_types_then_returns_them_dropped() {
        let cases = [(
            "class C { List<@B(g(() -> { ; })) ? extends @B(g(() -> { ; })) D> a; List<?> b; List<D<E>.@B(g(() -> { ; })) F<@B(g(() -> { ; })) G>> c; List<D @B(g(() -> { ; })) []> d; @B(g(() -> { ; })) int e; }\n",
            "class C { List<@B(g(() -> {})) ? extends @B(g(() -> {})) D> a; List<?> b; List<D<E>.@B(g(() -> {})) F<@B(g(() -> {})) G>> c; List<D @B(g(() -> {})) []> d; @B(g(() -> {})) int e; }\n",
        )];
        for (source, expected) in cases {
            let unit = parser::parse(source).ok();

            let cleaned = unit.map(|unit| ast_cleanups(source, &unit));

            assert_eq!(cleaned.as_deref(), Some(expected), "{source:?}");
        }
    }

    #[test]
    fn when_ast_cleanups_with_annotation_arguments_then_returns_only_uncommented_empty_ones_dropped()
     {
        let cases = [
            ("@B class A {}\n", "@B class A {}\n"),
            ("@B() class A {}\n", "@B class A {}\n"),
            ("@a.B() class A {}\n", "@a.B class A {}\n"),
            ("@a.B(/* c */) class A {}\n", "@a.B(/* c */) class A {}\n"),
            ("@B(1) class A {}\n", "@B(1) class A {}\n"),
            ("@B(v = @C()) class A {}\n", "@B(v = @C) class A {}\n"),
            (
                "class A { List<int[].x @B(g(() -> { ; })) .y> v; }\n",
                "class A { List<int[].x @B(g(() -> { ; })) .y> v; }\n",
            ),
            (
                "class A { List<int[].x . @B() y> v; }\n",
                "class A { List<int[].x . @B y> v; }\n",
            ),
        ];
        for (source, expected) in cases {
            let unit = parser::parse(source).ok();

            let cleaned = unit.map(|unit| ast_cleanups(source, &unit));

            assert_eq!(cleaned.as_deref(), Some(expected), "{source:?}");
        }
    }

    #[test]
    fn when_ast_cleanups_with_lambda_parameters_then_returns_one_implicit_parameter_unparenthesized()
     {
        let cases = [
            (
                "class A { Object o = f((x) -> x); }\n",
                "class A { Object o = f(x -> x); }\n",
            ),
            (
                "class A { Object o = f((_) -> 1); }\n",
                "class A { Object o = f(_ -> 1); }\n",
            ),
            (
                "class A { Object o = f(x -> x); }\n",
                "class A { Object o = f(x -> x); }\n",
            ),
            (
                "class A { Object o = f((a, b) -> a); }\n",
                "class A { Object o = f((a, b) -> a); }\n",
            ),
            (
                "class A { Object o = f((x /* c */) -> x); }\n",
                "class A { Object o = f((x /* c */) -> x); }\n",
            ),
            (
                "class A { Object o = f((int x) -> x); }\n",
                "class A { Object o = f((int x) -> x); }\n",
            ),
        ];
        for (source, expected) in cases {
            let unit = parser::parse(source).ok();

            let cleaned = unit.map(|unit| ast_cleanups(source, &unit));

            assert_eq!(cleaned.as_deref(), Some(expected), "{source:?}");
        }
    }
}
