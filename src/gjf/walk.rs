use crate::parser::annotated::{
    AnnotatedName, AnnotatedReference, Qualifier, Selected, Unreferenced,
};
use crate::parser::blocks::{
    Block, BlockStatement, EmbeddedStatement, Executable, ForInit, ForUpdate, LocalVariable,
    Modifiers as LocalModifiers, Resource, Statement, StatementExpression, StatementExpressions,
};
use crate::parser::case_labels::{CaseLabel, CaseLabels};
use crate::parser::compilation_unit::{CompilationUnit, Item, Module};
use crate::parser::continued::{Conditioning, Enclosing, Operated};
use crate::parser::control::{Catch, Condition, Handled, Resources, Simple};
use crate::parser::creators::{
    ArrayInitializer, Created, Creator, Elements, Inner, Instance, Sized,
};
use crate::parser::declarations::{
    Body, Declarator, Declarators, Initializer, LocalDeclarators, Member, Method, Parameter,
    Returns, VarargsAnnotations, VariableDeclaratorId,
};
use crate::parser::grammar::Lexeme;
use crate::parser::instanceof::{
    Bracketed, Referenced, Selected as TypeSelected, Target, Tested, TestedType, TypeRest,
};
use crate::parser::lambdas::{
    Body as LambdaBody, Explicit as ExplicitParameter, Lambda, Parameters as LambdaParameters,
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
use crate::parser::units::{Directive, QualifiedName, Targets};

pub enum Construct<'a> {
    CompilationUnit(&'a CompilationUnit),
    Module(&'a Module),
    Name(&'a Lexeme),
    Member(&'a Member),
    EmptyItem(&'a Lexeme),
    Annotation(&'a Annotation),
    TypeDeclaration(&'a TypeDeclaration),
    EnumConstant(&'a EnumConstant),
    Anonymous(&'a ClassBody),
    Statements(&'a [BlockStatement]),
    Lambda(&'a Lambda),
}

#[derive(Clone, Copy)]
pub enum Taken<'a> {
    Operation(&'a Operation),
    Operand(&'a Operand),
    Continued(&'a Enclosing, &'a [Enclosing]),
}

pub trait Reader {
    type Found: Clone;
    fn read(&self, construct: Construct) -> Vec<Self::Found>;
    fn take(&self, taken: Taken) -> Vec<Self::Found>;
}

pub trait Walk {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found>;
}

impl<T: Walk> Walk for [T] {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.iter().flat_map(|item| item.walk(reader)).collect()
    }
}

impl Walk for CompilationUnit {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        reader
            .read(Construct::CompilationUnit(self))
            .into_iter()
            .chain(self.package.iter().flat_map(|package| {
                [
                    package.modifiers.walk(reader),
                    package.body.name.walk(reader),
                ]
                .concat()
            }))
            .chain(self.items.iter().flat_map(|item| item.walk(reader)))
            .collect()
    }
}

impl Walk for Item {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            Item::Import { .. } => Vec::new(),
            Item::Empty(semicolon) => reader.read(Construct::EmptyItem(semicolon)),
            Item::Module(module) => module.walk(reader),
            Item::Declaration(declaration) => declaration.walk(reader),
            Item::Member(member) => member.walk(reader),
        }
    }
}

impl Walk for Module {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        let directives = self
            .body
            .directives
            .iter()
            .flat_map(|directive| match directive {
                Directive::Requires { name, .. } | Directive::Uses { name, .. } => {
                    name.walk(reader)
                }
                Directive::Exports { name, targets, .. } => name
                    .walk(reader)
                    .into_iter()
                    .chain(targets.iter().flat_map(|Targets { first, rest, .. }| {
                        std::iter::once(first)
                            .chain(rest.iter().map(|(_, target)| target))
                            .flat_map(|target| target.walk(reader))
                    }))
                    .collect(),
                Directive::Provides {
                    name, first, rest, ..
                } => std::iter::once(name)
                    .chain([first])
                    .chain(rest.iter().map(|(_, provider)| provider))
                    .flat_map(|provided| provided.walk(reader))
                    .collect(),
            });
        [
            reader.read(Construct::Module(self)),
            self.modifiers.walk(reader),
            self.body.name.walk(reader),
        ]
        .into_iter()
        .flatten()
        .chain(directives)
        .collect()
    }
}

impl Walk for QualifiedName {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        reader.read(Construct::Name(&self.first))
    }
}

impl Walk for Modifiers {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.modifiers
            .iter()
            .flat_map(|modifier| match modifier {
                Modifier::Keyword(_) => Vec::new(),
                Modifier::Annotation(annotation) => annotation.walk(reader),
            })
            .collect()
    }
}

impl Walk for LocalModifiers {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            LocalModifiers::Absent => Vec::new(),
            LocalModifiers::Read(modifiers) => modifiers.walk(reader),
        }
    }
}

impl Walk for Annotation {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        let arguments = match &self.arguments {
            AnnotationArguments::Bare
            | AnnotationArguments::Closed(AnnotationList { listed: None, .. }) => Vec::new(),
            AnnotationArguments::Closed(AnnotationList {
                listed: Some((first, rest)),
                ..
            }) => std::iter::once(first)
                .chain(rest.iter().map(|(_, argument)| argument))
                .flat_map(|argument| argument.walk(reader))
                .collect(),
            AnnotationArguments::Unclosed(arguments) => arguments
                .dimensions
                .iter()
                .flat_map(|dimension| dimension.walk(reader))
                .collect(),
        };
        [
            reader.read(Construct::Annotation(self)),
            reader.read(Construct::Name(&self.name.first)),
            arguments,
        ]
        .concat()
    }
}

impl Walk for AnnotationArgument {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            AnnotationArgument::Pair { name, value, .. } => {
                [reader.read(Construct::Name(name)), value.walk(reader)].concat()
            }
            AnnotationArgument::Value(value) => value.walk(reader),
        }
    }
}

impl Walk for ElementValue {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            ElementValue::Annotation(annotation) => annotation.walk(reader),
            ElementValue::Array { elements, .. } => match elements {
                ElementValues::Empty | ElementValues::Comma(_) => Vec::new(),
                ElementValues::Values { first, rest, .. } => first
                    .walk(reader)
                    .into_iter()
                    .chain(rest.iter().flat_map(|(_, value)| value.walk(reader)))
                    .collect(),
            },
            ElementValue::Expression(expression) => expression.walk(reader),
        }
    }
}

impl Walk for TypeDeclaration {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        let parts = match &self.form {
            Form::Class {
                parameters,
                extends,
                implements,
                permits,
                body,
            } => [
                parameters
                    .iter()
                    .flat_map(|parameters| parameters.walk(reader))
                    .collect(),
                extends
                    .iter()
                    .flat_map(|extends| extends.ty.walk(reader))
                    .collect(),
                implements
                    .iter()
                    .flat_map(|clause| clause.walk(reader))
                    .collect(),
                permits
                    .iter()
                    .flat_map(|clause| clause.walk(reader))
                    .collect(),
                body.walk(reader),
            ]
            .concat(),
            Form::Interface {
                parameters,
                extends,
                permits,
                body,
                ..
            } => [
                parameters
                    .iter()
                    .flat_map(|parameters| parameters.walk(reader))
                    .collect(),
                extends
                    .iter()
                    .flat_map(|clause| clause.walk(reader))
                    .collect(),
                permits
                    .iter()
                    .flat_map(|clause| clause.walk(reader))
                    .collect(),
                body.walk(reader),
            ]
            .concat(),
            Form::Record {
                parameters,
                header,
                implements,
                body,
            } => [
                parameters
                    .iter()
                    .flat_map(|parameters| parameters.walk(reader))
                    .collect(),
                header.walk(reader),
                implements
                    .iter()
                    .flat_map(|clause| clause.walk(reader))
                    .collect(),
                body.walk(reader),
            ]
            .concat(),
            Form::Enum { implements, body } => implements
                .iter()
                .flat_map(|clause| clause.walk(reader))
                .chain(
                    body.items
                        .iter()
                        .find_map(|item| match item {
                            EnumItem::Constant(_) => Some(reader.read(Construct::Name(&self.name))),
                            EnumItem::Separator(_) | EnumItem::Member(_) => None,
                        })
                        .into_iter()
                        .flatten(),
                )
                .chain(body.items.iter().flat_map(|item| match item {
                    EnumItem::Constant(constant) => constant.walk(reader),
                    EnumItem::Separator(_) => Vec::new(),
                    EnumItem::Member(member) => member.walk(reader),
                }))
                .collect(),
        };
        [
            reader.read(Construct::TypeDeclaration(self)),
            self.modifiers.walk(reader),
            parts,
        ]
        .concat()
    }
}

impl<T: Walk> Walk for Clause<T> {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.first
            .walk(reader)
            .into_iter()
            .chain(self.rest.iter().flat_map(|(_, item)| item.walk(reader)))
            .collect()
    }
}

impl Walk for TypeParameters {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        std::iter::once(&self.first)
            .chain(self.rest.iter().map(|(_, parameter)| parameter))
            .flat_map(|parameter| parameter.walk(reader))
            .collect()
    }
}

impl Walk for TypeParameter {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.annotations
            .iter()
            .flat_map(|annotation| annotation.walk(reader))
            .chain(self.bound.iter().flat_map(|bound| bound.walk(reader)))
            .collect()
    }
}

impl Walk for Bound {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.first
            .walk(reader)
            .into_iter()
            .chain(self.rest.iter().flat_map(|(_, ty)| ty.walk(reader)))
            .collect()
    }
}

impl Walk for ClassBody {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.members
            .iter()
            .flat_map(|member| member.walk(reader))
            .collect()
    }
}

impl Walk for EnumConstant {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        reader
            .read(Construct::EnumConstant(self))
            .into_iter()
            .chain(
                self.annotations
                    .iter()
                    .flat_map(|annotation| annotation.walk(reader)),
            )
            .chain(self.arguments.iter().flat_map(|call| call.walk(reader)))
            .chain(self.body.iter().flat_map(|body| body.walk(reader)))
            .collect()
    }
}

impl Walk for RecordHeader {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.components
            .iter()
            .flat_map(|(first, rest)| {
                std::iter::once(first).chain(rest.iter().map(|(_, component)| component))
            })
            .flat_map(|component| component.walk(reader))
            .collect()
    }
}

impl Walk for Component {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        [
            self.modifiers.walk(reader),
            self.ty.walk(reader),
            self.rest.walk(reader),
            self.annotations.walk(reader),
            VariableDeclaratorId::from(self).dimensions.walk(reader),
        ]
        .concat()
    }
}

impl Walk for VarargsAnnotations {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.as_slice()
            .iter()
            .flat_map(|annotation| annotation.walk(reader))
            .collect()
    }
}

impl Walk for Member {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        let parts = match self {
            Member::Empty(_) => Vec::new(),
            Member::Type(declaration) => declaration.walk(reader),
            Member::Initializer { block, .. } => block.walk(reader),
            Member::Compact {
                modifiers,
                parameters,
                block,
                ..
            } => [
                modifiers.walk(reader),
                parameters
                    .iter()
                    .flat_map(|parameters| parameters.walk(reader))
                    .collect(),
                block.walk(reader),
            ]
            .concat(),
            Member::Method(method) => method.walk(reader),
            Member::Field(field) => [
                field.modifiers.walk(reader),
                field.ty.walk(reader),
                field.declarators.walk(reader),
            ]
            .concat(),
        };
        [reader.read(Construct::Member(self)), parts].concat()
    }
}

impl Walk for Method {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        let returns = match &self.returns {
            Returns::Constructor => Vec::new(),
            Returns::Void { annotations, .. } => annotations
                .iter()
                .flat_map(|annotation| annotation.walk(reader))
                .collect(),
            Returns::Value(ty) => ty.walk(reader),
        };
        let body = match &self.body {
            Body::Block(block) => block.walk(reader),
            Body::Default { value, .. } => value.walk(reader),
            Body::Abstract(_) => Vec::new(),
        };
        [
            self.modifiers.walk(reader),
            self.parameters
                .iter()
                .flat_map(|parameters| parameters.walk(reader))
                .collect(),
            returns,
            self.formals
                .parameters
                .iter()
                .flat_map(|(first, rest)| {
                    std::iter::once(first).chain(rest.iter().map(|(_, parameter)| parameter))
                })
                .flat_map(|parameter| parameter.walk(reader))
                .collect(),
            self.dimensions
                .iter()
                .flat_map(|dimension| dimension.walk(reader))
                .collect(),
            self.throws
                .iter()
                .flat_map(|(_, first, rest)| {
                    std::iter::once(first).chain(rest.iter().map(|(_, ty)| ty))
                })
                .flat_map(|ty| ty.walk(reader))
                .collect(),
            body,
        ]
        .concat()
    }
}

impl Walk for Parameter {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            Parameter::Formal {
                modifiers,
                ty,
                rest,
                annotations,
                dimensions,
                ..
            } => [
                modifiers.walk(reader),
                ty.walk(reader),
                rest.walk(reader),
                annotations.walk(reader),
                dimensions
                    .iter()
                    .flat_map(|dimension| dimension.walk(reader))
                    .collect(),
            ]
            .concat(),
            Parameter::Receiver {
                modifiers,
                ty,
                rest,
                qualifier,
                ..
            } => [
                modifiers.walk(reader),
                ty.walk(reader),
                rest.walk(reader),
                qualifier
                    .first()
                    .into_iter()
                    .flat_map(|(name, _)| reader.read(Construct::Name(name)))
                    .collect(),
            ]
            .concat(),
        }
    }
}

impl Walk for Declarators {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        std::iter::once(&self.first)
            .chain(self.rest.iter().map(|(_, declarator)| declarator))
            .flat_map(|declarator| declarator.walk(reader))
            .collect()
    }
}

impl Walk for Declarator {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.dimensions
            .iter()
            .flat_map(|dimension| dimension.walk(reader))
            .chain(
                self.initializer
                    .iter()
                    .flat_map(|(_, initializer)| initializer.walk(reader)),
            )
            .collect()
    }
}

impl Walk for Initializer {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            Initializer::Array(initializer) => initializer.walk(reader),
            Initializer::Expression(expression) => expression.walk(reader),
        }
    }
}

impl Walk for ArrayInitializer {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match &self.elements {
            Elements::Empty | Elements::Comma(_) => Vec::new(),
            Elements::Listed { first, rest, .. } => first
                .walk(reader)
                .into_iter()
                .chain(
                    rest.iter()
                        .flat_map(|(_, initializer)| initializer.walk(reader)),
                )
                .collect(),
        }
    }
}

impl Walk for Block {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        [
            reader.read(Construct::Statements(&self.statements)),
            self.statements.walk(reader),
        ]
        .concat()
    }
}

impl Walk for BlockStatement {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            BlockStatement::Simple(simple) => simple.walk(reader),
            BlockStatement::Read(statement) => statement.walk(reader),
        }
    }
}

impl Walk for Statement {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            Statement::Class { declaration, .. } => declaration.walk(reader),
            Statement::Variable { variable, .. } => variable.walk(reader),
            Statement::Executable(executable) => executable.walk(reader),
        }
    }
}

impl Walk for Executable {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            Executable::Labeled(labeled) => labeled.statement.walk(reader),
            Executable::Expression { expression, .. } => expression.walk(reader),
        }
    }
}

impl Walk for StatementExpression {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.0.walk(reader)
    }
}

impl Walk for StatementExpressions {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.first
            .walk(reader)
            .into_iter()
            .chain(
                self.rest
                    .iter()
                    .flat_map(|(_, expression)| expression.walk(reader)),
            )
            .collect()
    }
}

impl Walk for EmbeddedStatement {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            EmbeddedStatement::Simple(simple) => simple.walk(reader),
            EmbeddedStatement::Executable(executable) => executable.walk(reader),
        }
    }
}

impl Walk for LocalVariable {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        let declarators = match &self.declarators {
            LocalDeclarators::Listed(declarators) => declarators.walk(reader),
            LocalDeclarators::Bare(declarator) => declarator.walk(reader),
        };
        [
            self.modifiers.walk(reader),
            self.ty.walk(reader),
            declarators,
        ]
        .concat()
    }
}

impl Walk for Simple {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            Simple::Block(block) => block.walk(reader),
            Simple::If(branch) => [
                branch.condition.walk(reader),
                branch.then.walk(reader),
                branch
                    .otherwise
                    .iter()
                    .flat_map(|(_, otherwise)| otherwise.walk(reader))
                    .collect(),
            ]
            .concat(),
            Simple::While {
                condition, body, ..
            } => [condition.walk(reader), body.walk(reader)].concat(),
            Simple::Do(looped) => {
                [looped.body.walk(reader), looped.condition.walk(reader)].concat()
            }
            Simple::For(looped) => {
                let init = match &looped.init {
                    ForInit::Empty => Vec::new(),
                    ForInit::Variable(variable) => variable.walk(reader),
                    ForInit::Expressions(expressions) => expressions.walk(reader),
                };
                let update = match &looped.update {
                    ForUpdate::Empty => Vec::new(),
                    ForUpdate::Expressions(expressions) => expressions.walk(reader),
                };
                [
                    init,
                    looped
                        .condition
                        .iter()
                        .flat_map(|condition| condition.walk(reader))
                        .collect(),
                    update,
                    looped.body.walk(reader),
                ]
                .concat()
            }
            Simple::ForEach(looped) => [
                looped.variable.walk(reader),
                looped.expression.walk(reader),
                looped.body.walk(reader),
            ]
            .concat(),
            Simple::Try(tried) => [tried.body.walk(reader), tried.handled.walk(reader)].concat(),
            Simple::Synchronized { lock, body, .. } => {
                [lock.walk(reader), body.walk(reader)].concat()
            }
            Simple::Return { value, .. } => {
                value.iter().flat_map(|value| value.walk(reader)).collect()
            }
            Simple::Throw(thrown) => thrown.value.walk(reader),
            Simple::Switch(switch) => switch.walk(reader),
            Simple::Yield(yielded) => yielded.value.walk(reader),
            Simple::Break { .. } | Simple::Continue { .. } | Simple::Empty(_) => Vec::new(),
            Simple::Assert {
                condition, message, ..
            } => condition
                .walk(reader)
                .into_iter()
                .chain(message.iter().flat_map(|(_, message)| message.walk(reader)))
                .collect(),
        }
    }
}

impl Walk for Condition {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.expression.walk(reader)
    }
}

impl Walk for Handled {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        let (resources, catches, finally): (Vec<R::Found>, Vec<&Catch>, _) = match self {
            Handled::Resources {
                resources,
                catches,
                finally,
            } => (
                resources.walk(reader),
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
            .chain(catches.iter().flat_map(|catch| catch.walk(reader)))
            .chain(finally.iter().flat_map(|(_, block)| block.walk(reader)))
            .collect()
    }
}

impl Walk for Resources {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        std::iter::once(&self.first)
            .chain(self.rest.iter().map(|(_, resource)| resource))
            .flat_map(|resource| match resource {
                Resource::Variable(variable) => variable.walk(reader),
                Resource::Expression(expression) => expression.walk(reader),
                Resource::Type(ty) => ty.walk(reader),
            })
            .collect()
    }
}

impl Walk for Catch {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        [
            self.modifiers.walk(reader),
            std::iter::once(&self.first)
                .chain(self.rest.iter().map(|(_, ty)| ty))
                .flat_map(|ty| ty.as_ref().walk(reader))
                .collect(),
            self.dimensions
                .iter()
                .flat_map(|dimension| dimension.walk(reader))
                .collect(),
            self.body.walk(reader),
        ]
        .concat()
    }
}

impl Walk for Switch {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.selector
            .walk(reader)
            .into_iter()
            .chain(self.block.entries.iter().flat_map(|entry| {
                match entry {
                    Entry::Rule { label, body, .. } => [
                        label.walk(reader),
                        match body {
                            RuleBody::Block(block) => block.walk(reader),
                            RuleBody::Throw(thrown) => thrown.value.walk(reader),
                            RuleBody::Expression { expression, .. } => expression.walk(reader),
                            RuleBody::Value { value, .. } => value.walk(reader),
                        },
                    ]
                    .concat(),
                    Entry::Group {
                        label, statements, ..
                    } => [
                        label.walk(reader),
                        reader.read(Construct::Statements(statements)),
                        statements.walk(reader),
                    ]
                    .concat(),
                }
            }))
            .collect()
    }
}

impl Walk for Label {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            Label::Default(_) => Vec::new(),
            Label::Case { labels, guard, .. } => labels
                .walk(reader)
                .into_iter()
                .chain(guard.iter().flat_map(|guard| guard.condition.walk(reader)))
                .collect(),
        }
    }
}

impl Walk for CaseLabels {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        std::iter::once(&self.first)
            .chain(self.rest.iter().map(|(_, label)| label))
            .flat_map(|label| match label {
                CaseLabel::Default(_) => Vec::new(),
                CaseLabel::Null(expression) | CaseLabel::Constant(expression) => {
                    expression.walk(reader)
                }
                CaseLabel::Pattern(pattern) => pattern.walk(reader),
            })
            .collect()
    }
}

impl Walk for Pattern {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            Pattern::Any { .. } => Vec::new(),
            Pattern::Binding {
                modifiers,
                ty,
                rest,
                ..
            } => [modifiers.walk(reader), ty.walk(reader), rest.walk(reader)].concat(),
            Pattern::Record {
                modifiers,
                ty,
                rest,
                components,
            } => [
                modifiers.walk(reader),
                ty.walk(reader),
                rest.walk(reader),
                components.walk(reader),
            ]
            .concat(),
        }
    }
}

impl Walk for Components {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.listed
            .iter()
            .flat_map(|(first, rest)| {
                std::iter::once(first).chain(rest.iter().map(|(_, pattern)| pattern))
            })
            .flat_map(|pattern| pattern.walk(reader))
            .collect()
    }
}

impl Walk for Assigned {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.target
            .walk(reader)
            .into_iter()
            .chain(self.value.iter().flat_map(|(_, value)| value.walk(reader)))
            .collect()
    }
}

impl Walk for Conditioned {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.condition
            .walk(reader)
            .into_iter()
            .chain(self.branches.iter().flat_map(|branches| {
                [branches.then.walk(reader), branches.otherwise.walk(reader)].concat()
            }))
            .collect()
    }
}

impl Walk for Operation {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        reader.take(Taken::Operation(self))
    }
}

impl Walk for Target {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            Target::Type(tested) | Target::Binding(tested, _) => tested.walk(reader),
            Target::Record(tested, components) => {
                [tested.walk(reader), components.walk(reader)].concat()
            }
        }
    }
}

impl Walk for Tested {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        let ty = match &self.ty {
            TestedType::Void(ty) => ty.as_ref().walk(reader),
            TestedType::Type {
                ty,
                arguments,
                rest,
                referenced,
            } => [
                ty.as_ref().walk(reader),
                arguments
                    .iter()
                    .flat_map(|arguments| arguments.walk(reader))
                    .collect(),
                rest.walk(reader),
                referenced
                    .iter()
                    .flat_map(|referenced| referenced.walk(reader))
                    .collect(),
            ]
            .concat(),
        };
        [self.modifiers.walk(reader), ty].concat()
    }
}

impl Walk for Referenced {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.rest
            .iter()
            .flat_map(|rest| rest.walk(reader))
            .chain(
                self.continued
                    .iter()
                    .flat_map(|continued| continued.walk(reader)),
            )
            .collect()
    }
}

impl Walk for Operated {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            Operated::Conditioned(conditioning, value) => {
                let conditioned = match conditioning {
                    Conditioning::Stepped(first, rest, branches) => reader
                        .take(Taken::Continued(first, rest))
                        .into_iter()
                        .chain(branches.iter().flat_map(|branches| {
                            [branches.then.walk(reader), branches.otherwise.walk(reader)].concat()
                        }))
                        .collect(),
                    Conditioning::Branched(branches) => {
                        [branches.then.walk(reader), branches.otherwise.walk(reader)].concat()
                    }
                };
                conditioned
                    .into_iter()
                    .chain(value.iter().flat_map(|(_, value)| value.walk(reader)))
                    .collect()
            }
            Operated::Assigned((_, value)) => value.walk(reader),
        }
    }
}

impl Walk for Operand {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        reader.take(Taken::Operand(self))
    }
}

impl Walk for Enclosing {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            Enclosing::Binary(_, operation) => operation.walk(reader),
            Enclosing::TypeTest(_, target) => target.walk(reader),
        }
    }
}

impl Walk for Taken<'_> {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            Taken::Operation(operation) => match operation {
                Operation::Operand(operand) => operand.walk(reader),
                Operation::Binary(left, _, _, right) => {
                    [left.walk(reader), right.walk(reader)].concat()
                }
                Operation::TypeTest(tested, _, target) => {
                    [tested.walk(reader), target.walk(reader)].concat()
                }
            },
            Taken::Operand(operand) => match operand {
                Operand::Lambda(lambda, rest) => [lambda.walk(reader), rest.walk(reader)].concat(),
                Operand::Cast(cast) => [
                    cast.ty.as_ref().walk(reader),
                    cast.bounds
                        .iter()
                        .flat_map(|(_, bound)| bound.as_ref().walk(reader))
                        .collect(),
                    cast.operand.walk(reader),
                ]
                .concat(),
                Operand::Named(named) => named.walk(reader),
                Operand::Basic(basic) => basic.walk(reader),
                Operand::Parenthesized(parenthesized, rest) => {
                    [parenthesized.expression.walk(reader), rest.walk(reader)].concat()
                }
                Operand::Headed(head, rest) => [head.walk(reader), rest.walk(reader)].concat(),
                Operand::Annotated(.., split) => split.walk(reader),
                Operand::AnnotatedName(name) => name.walk(reader),
                Operand::Prefix(_, operand) | Operand::Postfix(operand, _) => operand.walk(reader),
            },
            Taken::Continued(first, rest) => std::iter::once(*first)
                .chain(*rest)
                .flat_map(|enclosing| enclosing.walk(reader))
                .collect(),
        }
    }
}

impl Walk for Lambda {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        let parameters = match &self.parameters {
            LambdaParameters::Single(_) | LambdaParameters::Implicit(_) => Vec::new(),
            LambdaParameters::Explicit(declarations) => declarations
                .listed
                .iter()
                .flat_map(|(_, (first, rest))| {
                    std::iter::once(first).chain(rest.iter().map(|(_, parameter)| parameter))
                })
                .flat_map(|parameter| parameter.walk(reader))
                .collect(),
        };
        let body = match &self.body {
            LambdaBody::Block(block) => block.walk(reader),
            LambdaBody::Expression(expression) => expression.walk(reader),
        };
        [parameters, body, reader.read(Construct::Lambda(self))].concat()
    }
}

impl Walk for ExplicitParameter {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        [
            self.modifiers.walk(reader),
            self.declared.walk(reader),
            self.rest.walk(reader),
            self.varargs
                .iter()
                .flat_map(|(annotations, _)| annotations.walk(reader))
                .collect(),
            self.dimensions
                .iter()
                .flat_map(|dimension| dimension.walk(reader))
                .collect(),
        ]
        .concat()
    }
}

impl Walk for Named {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        let read = match &self.read {
            Read::Typed { typed, .. } => typed.walk(reader),
            Read::ClassLiteral { .. } | Read::Referenced { .. } => Vec::new(),
            Read::Qualified(qualident) => qualident.walk(reader),
        };
        [
            reader.read(Construct::Name(&self.name)),
            read,
            self.rest.walk(reader),
        ]
        .concat()
    }
}

impl Walk for Typed {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            Typed::Array(arrayed) => std::iter::once(&arrayed.first)
                .chain(&arrayed.dimensions)
                .flat_map(|dimension| dimension.walk(reader))
                .collect(),
            Typed::Generic(generic) => generic
                .arguments
                .walk(reader)
                .into_iter()
                .chain(
                    generic
                        .members
                        .iter()
                        .flat_map(|(_, (_, arguments))| arguments)
                        .flat_map(|arguments| arguments.walk(reader)),
                )
                .chain(
                    generic
                        .dimensions
                        .iter()
                        .flat_map(|dimension| dimension.walk(reader)),
                )
                .collect(),
        }
    }
}

impl Walk for BasicTerm {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            BasicTerm::Primitive {
                dimensions, rest, ..
            } => dimensions
                .iter()
                .flat_map(|dimension| dimension.walk(reader))
                .chain(rest.walk(reader))
                .collect(),
            BasicTerm::Void { rest, .. } => rest.walk(reader),
        }
    }
}

impl Walk for Head {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            Head::Literal(_) | Head::Negative(..) => Vec::new(),
            Head::This(_, call) => call.iter().flat_map(|call| call.walk(reader)).collect(),
            Head::Super(_, suffix) => suffix.walk(reader),
            Head::Created(creator) => creator.walk(reader),
            Head::Invocation {
                arguments, call, ..
            } => [arguments.walk(reader), call.walk(reader)].concat(),
            Head::Switch(switch) => switch.walk(reader),
        }
    }
}

impl Walk for Rest {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            Rest::Index(index) => index.index.walk(reader),
            Rest::Reference(reference) => reference.walk(reader),
            Rest::Dotted(_, Dotted::Super(_, call)) => call.walk(reader),
            Rest::Dotted(_, Dotted::Created(inner)) => inner.walk(reader),
            Rest::Dotted(_, Dotted::Select(select)) => select.walk(reader),
        }
    }
}

impl Walk for Reference {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.arguments
            .iter()
            .flat_map(|arguments| arguments.walk(reader))
            .collect()
    }
}

impl Walk for Select {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            Select::Field(_) => Vec::new(),
            Select::Invoked(invoked) => invoked.walk(reader),
        }
    }
}

impl Walk for Invoked {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.arguments
            .iter()
            .flat_map(|arguments| arguments.walk(reader))
            .chain(self.call.walk(reader))
            .collect()
    }
}

impl Walk for SuperSuffix {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            SuperSuffix::Call(call) => call.walk(reader),
            SuperSuffix::Reference(reference) => reference.walk(reader),
            SuperSuffix::Select(_, select) => select.walk(reader),
        }
    }
}

impl<A: Walk> Walk for Call<A> {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.listed
            .iter()
            .flat_map(|(first, rest)| {
                std::iter::once(first.as_ref()).chain(rest.iter().map(|(_, argument)| argument))
            })
            .flat_map(|argument| argument.walk(reader))
            .collect()
    }
}

impl Walk for Qualident {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        let end = match &self.end {
            None => Vec::new(),
            Some(End::Call(call)) => call.walk(reader),
            Some(End::Index(index)) => index.index.walk(reader),
            Some(End::Dotted(_, qualified)) => match qualified.as_ref() {
                Qualified::Class(_) | Qualified::This(_) => Vec::new(),
                Qualified::Super(_, suffix) => suffix.walk(reader),
                Qualified::Created(inner) => inner.walk(reader),
                Qualified::Invoked(invoked) => invoked.walk(reader),
            },
        };
        self.segments
            .iter()
            .flat_map(|(_, segment)| match segment {
                Segment::Field(_) => Vec::new(),
                Segment::Typed(arguments, _) => arguments.walk(reader),
            })
            .chain(end)
            .collect()
    }
}

impl Walk for Creator {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        let created = match &self.created {
            Created::Class(instance) => instance.walk(reader),
            Created::Initialized {
                base,
                first,
                more,
                initializer,
            } => [
                base.walk(reader),
                std::iter::once(first)
                    .chain(more)
                    .flat_map(|dimension| dimension.walk(reader))
                    .collect(),
                initializer.walk(reader),
            ]
            .concat(),
            Created::Sized {
                base,
                first,
                more,
                empty,
            } => [
                base.walk(reader),
                std::iter::once(first)
                    .chain(more)
                    .flat_map(|sized| sized.walk(reader))
                    .collect(),
                empty
                    .iter()
                    .flat_map(|dimension| dimension.walk(reader))
                    .collect(),
            ]
            .concat(),
        };
        self.arguments
            .iter()
            .flat_map(|arguments| arguments.walk(reader))
            .chain(created)
            .collect()
    }
}

impl<A: Walk> Walk for Instance<A> {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.body
            .iter()
            .flat_map(|body| reader.read(Construct::Anonymous(body)))
            .chain(
                self.annotations
                    .iter()
                    .flat_map(|annotation| annotation.walk(reader)),
            )
            .chain(self.class.walk(reader))
            .chain(self.call.walk(reader))
            .chain(self.body.iter().flat_map(|body| body.walk(reader)))
            .collect()
    }
}

impl Walk for Inner {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.arguments
            .iter()
            .flat_map(|arguments| arguments.walk(reader))
            .chain(self.instance.walk(reader))
            .collect()
    }
}

impl Walk for Sized {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.annotations
            .iter()
            .flat_map(|annotation| annotation.walk(reader))
            .chain(self.size.walk(reader))
            .collect()
    }
}

impl Walk for AnnotatedReference {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        let (first, rest) = &self.annotations;
        let qualifier = match &self.qualifier {
            Qualifier::Names { name, .. } => reader.read(Construct::Name(name)),
            Qualifier::Super(_) => Vec::new(),
            Qualifier::QualifiedSuper { name, segments, .. } => reader
                .read(Construct::Name(name))
                .into_iter()
                .chain(segments.iter().flat_map(|(_, segment)| match segment {
                    Segment::Field(_) => Vec::new(),
                    Segment::Typed(arguments, _) => arguments.walk(reader),
                }))
                .collect(),
            Qualifier::Selected(selected) => selected.walk(reader),
        };
        std::iter::once(first)
            .chain(rest)
            .flat_map(|annotation| annotation.walk(reader))
            .chain(qualifier)
            .chain(self.reference.walk(reader))
            .collect()
    }
}

impl Walk for Selected {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            Selected::Lambda(lambda, rest) => [lambda.walk(reader), rest.walk(reader)].concat(),
            Selected::Named { name, read, rest } => {
                let read = match read.as_ref() {
                    Unreferenced::Typed { typed, .. } => typed.walk(reader),
                    Unreferenced::ClassLiteral { .. } => Vec::new(),
                    Unreferenced::Qualified(qualident) => qualident.walk(reader),
                };
                [reader.read(Construct::Name(name)), read, rest.walk(reader)].concat()
            }
            Selected::Referenced {
                name,
                reference,
                rest,
                ..
            } => [
                reader.read(Construct::Name(name)),
                reference.walk(reader),
                rest.walk(reader),
            ]
            .concat(),
            Selected::Basic(basic) => basic.walk(reader),
            Selected::Parenthesized(parenthesized, rest) => {
                [parenthesized.expression.walk(reader), rest.walk(reader)].concat()
            }
            Selected::Headed(head, rest) => [head.walk(reader), rest.walk(reader)].concat(),
        }
    }
}

impl Walk for AnnotatedName {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        reader
            .read(Construct::Name(&self.name))
            .into_iter()
            .chain(
                self.class
                    .iter()
                    .flat_map(|(_, (annotations, _))| annotations)
                    .flat_map(|annotation| annotation.walk(reader)),
            )
            .chain(self.qualident.walk(reader))
            .chain(self.rest.walk(reader))
            .collect()
    }
}

impl Walk for TypeOrVoid {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            TypeOrVoid::Void { annotations, .. } => annotations
                .iter()
                .flat_map(|annotation| annotation.walk(reader))
                .collect(),
            TypeOrVoid::Type(ty) => ty.walk(reader),
        }
    }
}

impl<A: Walk> Walk for Type<A> {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.base
            .walk(reader)
            .into_iter()
            .chain(
                self.dimensions
                    .iter()
                    .flat_map(|dimension| dimension.walk(reader)),
            )
            .collect()
    }
}

impl<A: Walk> Walk for Base<A> {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        let kind = match &self.kind {
            BaseKind::Primitive(_) => Vec::new(),
            BaseKind::Class(class) => class.walk(reader),
        };
        self.annotations
            .iter()
            .flat_map(|annotation| annotation.walk(reader))
            .chain(kind)
            .collect()
    }
}

impl<A: Walk> Walk for ClassType<A> {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        reader
            .read(Construct::Name(&self.name.lexeme))
            .into_iter()
            .chain(
                self.arguments
                    .iter()
                    .flat_map(|arguments| arguments.walk(reader)),
            )
            .chain(self.members.iter().flat_map(|member| {
                member
                    .annotations
                    .iter()
                    .flat_map(|annotation| annotation.walk(reader))
                    .chain(
                        member
                            .arguments
                            .iter()
                            .flat_map(|arguments| arguments.walk(reader)),
                    )
                    .collect::<Vec<R::Found>>()
            }))
            .collect()
    }
}

impl<A: Walk> Walk for TypeArguments<A> {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        std::iter::once(self.first.as_ref())
            .chain(self.rest.iter().map(|(_, argument)| argument))
            .flat_map(|argument| argument.walk(reader))
            .collect()
    }
}

impl<A: Walk> Walk for CreatorArguments<A> {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            CreatorArguments::Diamond { .. } => Vec::new(),
            CreatorArguments::Arguments(arguments) => arguments.walk(reader),
        }
    }
}

impl Walk for Argument {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        match self {
            Argument::Type(ty) => ty.walk(reader),
            Argument::Wildcard {
                annotations, bound, ..
            } => annotations
                .iter()
                .flat_map(|annotation| annotation.walk(reader))
                .chain(bound.iter().flat_map(|(_, ty)| ty.walk(reader)))
                .collect(),
        }
    }
}

impl Walk for ArgumentType {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        [self.ty.walk(reader), self.rest.walk(reader)].concat()
    }
}

impl Walk for TypeRest {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.selected
            .iter()
            .flat_map(|selected| selected.walk(reader))
            .chain(
                self.bracketed
                    .iter()
                    .flat_map(|bracketed| bracketed.walk(reader)),
            )
            .collect()
    }
}

impl Walk for TypeSelected {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.type_annotations
            .iter()
            .flat_map(|annotation| annotation.walk(reader))
            .chain(
                self.arguments
                    .iter()
                    .flat_map(|arguments| arguments.walk(reader)),
            )
            .collect()
    }
}

impl Walk for Bracketed {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        std::iter::once(&self.first)
            .chain(&self.dimensions)
            .flat_map(|dimension| dimension.walk(reader))
            .collect()
    }
}

impl Walk for Dimension {
    fn walk<R: Reader>(&self, reader: &R) -> Vec<R::Found> {
        self.annotations
            .iter()
            .flat_map(|annotation| annotation.walk(reader))
            .collect()
    }
}
