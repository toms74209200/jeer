use super::visitor::declared::{DeclaredHead, DeclaredTree, DeclaredType};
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
    Body, Declarator, Declarators, DimensionsOrQualifier, Initializer, LocalDeclarators, Member,
    Method, Parameter, Returns, VarargsAnnotations,
};
use crate::parser::grammar::Lexeme;
use crate::parser::instanceof::{
    Bracketed, Referenced, Selected as TypeSelected, Target, Tested, TestedType, TypeRest,
};
use crate::parser::lambdas::{
    Body as LambdaBody, Enclosed, Explicit as ExplicitParameter, Kind, Lambda,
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
use crate::parser::units::{Directive, QualifiedName, Targets};

pub enum Construct<'a> {
    CompilationUnit(&'a CompilationUnit),
    Module(&'a Module),
    Name(&'a Lexeme),
    TopLevelType {
        semicolon: Option<&'a Lexeme>,
        declaration: &'a TypeDeclaration,
    },
    TopLevelMember {
        semicolon: Option<&'a Lexeme>,
        member: &'a Member,
    },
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
    type Found;
    fn read(&self, construct: Construct, found: Vec<Self::Found>) -> Vec<Self::Found>;
    fn take(&self, taken: Taken, found: Vec<Self::Found>) -> Vec<Self::Found>;
}

pub trait Walk {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found>;
}

impl<T: Walk> Walk for [T] {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.iter()
            .fold(found, |found, item| item.walk(reader, found))
    }
}

impl Walk for CompilationUnit {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = reader.read(Construct::CompilationUnit(self), found);
        let found = self.package.iter().fold(found, |found, package| {
            package
                .body
                .name
                .walk(reader, package.modifiers.walk(reader, found))
        });
        let semicolon = match (&self.package, self.items.first()) {
            (None, Some(Item::Empty(semicolon))) => Some(semicolon),
            (_, _) => None,
        };
        let (_, found) = self
            .items
            .iter()
            .fold((semicolon, found), |(semicolon, found), item| match item {
                Item::Import { .. } => (semicolon, found),
                Item::Empty(empty) => (semicolon, reader.read(Construct::EmptyItem(empty), found)),
                Item::Module(module) => (semicolon, module.walk(reader, found)),
                Item::Declaration(declaration) => {
                    let read = Construct::TopLevelType {
                        semicolon,
                        declaration,
                    };
                    (None, declaration.walk(reader, reader.read(read, found)))
                }
                Item::Member(member) => {
                    let read = Construct::TopLevelMember { semicolon, member };
                    (None, member.walk(reader, reader.read(read, found)))
                }
            });
        found
    }
}

impl Walk for Module {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = reader.read(Construct::Module(self), found);
        let found = self.modifiers.walk(reader, found);
        let found = self.body.name.walk(reader, found);
        self.body
            .directives
            .iter()
            .fold(found, |found, directive| match directive {
                Directive::Requires { name, .. } | Directive::Uses { name, .. } => {
                    name.walk(reader, found)
                }
                Directive::Exports { name, targets, .. } => targets.iter().fold(
                    name.walk(reader, found),
                    |found, Targets { first, rest, .. }| {
                        std::iter::once(first)
                            .chain(rest.iter().map(|(_, target)| target))
                            .fold(found, |found, target| target.walk(reader, found))
                    },
                ),
                Directive::Provides {
                    name, first, rest, ..
                } => std::iter::once(name)
                    .chain([first])
                    .chain(rest.iter().map(|(_, provider)| provider))
                    .fold(found, |found, provided| provided.walk(reader, found)),
            })
    }
}

impl Walk for QualifiedName {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        reader.read(Construct::Name(&self.first), found)
    }
}

impl Walk for Modifiers {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.modifiers
            .iter()
            .fold(found, |found, modifier| match modifier {
                Modifier::Keyword(_) => found,
                Modifier::Annotation(annotation) => annotation.walk(reader, found),
            })
    }
}

impl Walk for LocalModifiers {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            LocalModifiers::Absent => found,
            LocalModifiers::Read(modifiers) => modifiers.walk(reader, found),
        }
    }
}

impl Walk for Annotation {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = reader.read(Construct::Annotation(self), found);
        let found = reader.read(Construct::Name(&self.name.first), found);
        match &self.arguments {
            AnnotationArguments::Bare
            | AnnotationArguments::Closed(AnnotationList { listed: None, .. }) => found,
            AnnotationArguments::Closed(AnnotationList {
                listed: Some((first, rest)),
                ..
            }) => std::iter::once(first)
                .chain(rest.iter().map(|(_, argument)| argument))
                .fold(found, |found, argument| argument.walk(reader, found)),
            AnnotationArguments::Unclosed(arguments) => arguments
                .dimensions
                .iter()
                .fold(found, |found, dimension| dimension.walk(reader, found)),
        }
    }
}

impl Walk for AnnotationArgument {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            AnnotationArgument::Pair { name, value, .. } => {
                value.walk(reader, reader.read(Construct::Name(name), found))
            }
            AnnotationArgument::Value(value) => value.walk(reader, found),
        }
    }
}

impl Walk for ElementValue {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            ElementValue::Annotation(annotation) => annotation.walk(reader, found),
            ElementValue::Array { elements, .. } => match elements {
                ElementValues::Empty | ElementValues::Comma(_) => found,
                ElementValues::Values { first, rest, .. } => rest
                    .iter()
                    .fold(first.walk(reader, found), |found, (_, value)| {
                        value.walk(reader, found)
                    }),
            },
            ElementValue::Expression(expression) => expression.walk(reader, found),
        }
    }
}

impl Walk for TypeDeclaration {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = self.modifiers.walk(reader, found);
        match &self.form {
            Form::Class {
                parameters,
                extends,
                implements,
                permits,
                body,
            } => {
                let found = parameters
                    .iter()
                    .fold(found, |found, parameters| parameters.walk(reader, found));
                let found = extends
                    .iter()
                    .fold(found, |found, extends| extends.ty.walk(reader, found));
                let found = implements
                    .iter()
                    .fold(found, |found, clause| clause.walk(reader, found));
                let found = permits
                    .iter()
                    .fold(found, |found, clause| clause.walk(reader, found));
                body.walk(reader, found)
            }
            Form::Interface {
                parameters,
                extends,
                permits,
                body,
                ..
            } => {
                let found = parameters
                    .iter()
                    .fold(found, |found, parameters| parameters.walk(reader, found));
                let found = extends
                    .iter()
                    .fold(found, |found, clause| clause.walk(reader, found));
                let found = permits
                    .iter()
                    .fold(found, |found, clause| clause.walk(reader, found));
                body.walk(reader, found)
            }
            Form::Record {
                parameters,
                header,
                implements,
                body,
            } => {
                let found = parameters
                    .iter()
                    .fold(found, |found, parameters| parameters.walk(reader, found));
                let found = header.walk(reader, found);
                let found = implements
                    .iter()
                    .fold(found, |found, clause| clause.walk(reader, found));
                body.walk(reader, found)
            }
            Form::Enum { implements, body } => {
                let found = implements
                    .iter()
                    .fold(found, |found, clause| clause.walk(reader, found));
                let found = match body
                    .items
                    .iter()
                    .any(|item| matches!(item, EnumItem::Constant(_)))
                {
                    true => reader.read(Construct::Name(&self.name), found),
                    false => found,
                };
                body.items.iter().fold(found, |found, item| match item {
                    EnumItem::Constant(constant) => constant.walk(reader, found),
                    EnumItem::Separator(_) => found,
                    EnumItem::Member(member) => {
                        member.walk(reader, reader.read(Construct::Member(member), found))
                    }
                })
            }
        }
    }
}

impl<T: Walk> Walk for Clause<T> {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.rest
            .iter()
            .fold(self.first.walk(reader, found), |found, (_, item)| {
                item.walk(reader, found)
            })
    }
}

impl Walk for TypeParameters {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        std::iter::once(&self.first)
            .chain(self.rest.iter().map(|(_, parameter)| parameter))
            .fold(found, |found, parameter| parameter.walk(reader, found))
    }
}

impl Walk for TypeParameter {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = self
            .annotations
            .iter()
            .fold(found, |found, annotation| annotation.walk(reader, found));
        self.bound
            .iter()
            .fold(found, |found, bound| bound.walk(reader, found))
    }
}

impl Walk for Bound {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.rest
            .iter()
            .fold(self.first.walk(reader, found), |found, (_, ty)| {
                ty.walk(reader, found)
            })
    }
}

impl Walk for ClassBody {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.members.iter().fold(found, |found, member| {
            member.walk(reader, reader.read(Construct::Member(member), found))
        })
    }
}

impl Walk for EnumConstant {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = reader.read(Construct::EnumConstant(self), found);
        let found = self
            .annotations
            .iter()
            .fold(found, |found, annotation| annotation.walk(reader, found));
        let found = self
            .arguments
            .iter()
            .fold(found, |found, call| call.walk(reader, found));
        self.body
            .iter()
            .fold(found, |found, body| body.walk(reader, found))
    }
}

impl Walk for RecordHeader {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.components
            .iter()
            .flat_map(|(first, rest)| {
                std::iter::once(first).chain(rest.iter().map(|(_, component)| component))
            })
            .fold(found, |found, component| component.walk(reader, found))
    }
}

impl Walk for Component {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = self.modifiers.walk(reader, found);
        let found = self.ty.walk(reader, found);
        let found = self.rest.walk(reader, found);
        let found = self.annotations.walk(reader, found);
        self.dimensions.walk(reader, found)
    }
}

impl Walk for DimensionsOrQualifier {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            DimensionsOrQualifier::Dimensions(dimensions) => dimensions.walk(reader, found),
            DimensionsOrQualifier::Qualifier(names) => {
                reader.read(Construct::Name(&names.first.0), found)
            }
        }
    }
}

impl Walk for VarargsAnnotations {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.as_slice()
            .iter()
            .fold(found, |found, annotation| annotation.walk(reader, found))
    }
}

impl Walk for Member {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            Member::Empty(_) => found,
            Member::Type(declaration) => {
                let read = Construct::TypeDeclaration(declaration);
                declaration.walk(reader, reader.read(read, found))
            }
            Member::Initializer { block, .. } => block.walk(reader, found),
            Member::Compact {
                modifiers,
                parameters,
                block,
                ..
            } => {
                let found = modifiers.walk(reader, found);
                let found = parameters
                    .iter()
                    .fold(found, |found, parameters| parameters.walk(reader, found));
                block.walk(reader, found)
            }
            Member::Method(method) => method.walk(reader, found),
            Member::Field(field) => {
                let found = field.modifiers.walk(reader, found);
                let ty = DeclaredType::Selected(DeclaredHead::Type(&field.ty));
                match DeclaredTree::variable(ty) {
                    DeclaredTree::Kept(_) => {
                        field.declarators.walk(reader, field.ty.walk(reader, found))
                    }
                    DeclaredTree::Dropped(_) => {
                        field.declarators.first.initializer.walk(reader, found)
                    }
                }
            }
        }
    }
}

impl Walk for Method {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = self.modifiers.walk(reader, found);
        let found = self
            .parameters
            .iter()
            .fold(found, |found, parameters| parameters.walk(reader, found));
        let found = match &self.returns {
            Returns::Constructor => found,
            Returns::Void { annotations, .. } => annotations
                .iter()
                .fold(found, |found, annotation| annotation.walk(reader, found)),
            Returns::Value(ty) => ty.walk(reader, found),
        };
        let found = self
            .formals
            .parameters
            .iter()
            .flat_map(|(first, rest)| {
                std::iter::once(first).chain(rest.iter().map(|(_, parameter)| parameter))
            })
            .fold(found, |found, parameter| parameter.walk(reader, found));
        let found = self
            .dimensions
            .iter()
            .fold(found, |found, dimension| dimension.walk(reader, found));
        let found = self
            .throws
            .iter()
            .flat_map(|(_, first, rest)| {
                std::iter::once(first).chain(rest.iter().map(|(_, ty)| ty))
            })
            .fold(found, |found, ty| ty.walk(reader, found));
        match &self.body {
            Body::Block(block) => block.walk(reader, found),
            Body::Default { value, .. } => value.walk(reader, found),
            Body::Abstract(_) => found,
        }
    }
}

impl Walk for Parameter {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            Parameter::Formal {
                modifiers,
                ty,
                rest,
                annotations,
                dimensions,
                ..
            } => {
                let found = modifiers.walk(reader, found);
                let found = ty.walk(reader, found);
                let found = rest.walk(reader, found);
                let found = annotations.walk(reader, found);
                dimensions
                    .iter()
                    .fold(found, |found, dimension| dimension.walk(reader, found))
            }
            Parameter::Receiver {
                modifiers,
                ty,
                rest,
                qualifier,
                ..
            } => {
                let found = modifiers.walk(reader, found);
                let found = ty.walk(reader, found);
                let found = rest.walk(reader, found);
                qualifier
                    .first()
                    .into_iter()
                    .fold(found, |found, (name, _)| {
                        reader.read(Construct::Name(name), found)
                    })
            }
        }
    }
}

impl Walk for Declarators {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        std::iter::once(&self.first)
            .chain(self.rest.iter().map(|(_, declarator)| declarator))
            .fold(found, |found, declarator| declarator.walk(reader, found))
    }
}

impl Walk for Declarator {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = self
            .dimensions
            .iter()
            .fold(found, |found, dimension| dimension.walk(reader, found));
        self.initializer.walk(reader, found)
    }
}

impl Walk for Option<(Lexeme, Initializer)> {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.iter().fold(found, |found, (_, initializer)| {
            initializer.walk(reader, found)
        })
    }
}

impl Walk for Initializer {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            Initializer::Array(initializer) => initializer.walk(reader, found),
            Initializer::Expression(expression) => expression.walk(reader, found),
        }
    }
}

impl Walk for ArrayInitializer {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match &self.elements {
            Elements::Empty | Elements::Comma(_) => found,
            Elements::Listed { first, rest, .. } => rest
                .iter()
                .fold(first.walk(reader, found), |found, (_, initializer)| {
                    initializer.walk(reader, found)
                }),
        }
    }
}

impl Walk for Block {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.statements.walk(
            reader,
            reader.read(Construct::Statements(&self.statements), found),
        )
    }
}

impl Walk for BlockStatement {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            BlockStatement::Simple(simple) => simple.walk(reader, found),
            BlockStatement::Read(statement) => statement.walk(reader, found),
        }
    }
}

impl Walk for Statement {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            Statement::Class { declaration, .. } => {
                let read = Construct::TypeDeclaration(declaration);
                declaration.walk(reader, reader.read(read, found))
            }
            Statement::Variable { variable, .. } => variable.walk(reader, found),
            Statement::Executable(executable) => executable.walk(reader, found),
        }
    }
}

impl Walk for Executable {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            Executable::Labeled(labeled) => labeled.statement.walk(reader, found),
            Executable::Expression { expression, .. } => expression.walk(reader, found),
        }
    }
}

impl Walk for StatementExpression {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.0.walk(reader, found)
    }
}

impl Walk for StatementExpressions {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.rest
            .iter()
            .fold(self.first.walk(reader, found), |found, (_, expression)| {
                expression.walk(reader, found)
            })
    }
}

impl Walk for EmbeddedStatement {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            EmbeddedStatement::Simple(simple) => simple.walk(reader, found),
            EmbeddedStatement::Executable(executable) => executable.walk(reader, found),
        }
    }
}

impl Walk for LocalVariable {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = self.modifiers.walk(reader, found);
        match (DeclaredTree::variable((&self.ty).into()), &self.declarators) {
            (DeclaredTree::Kept(_), LocalDeclarators::Listed(declarators)) => {
                declarators.walk(reader, self.ty.walk(reader, found))
            }
            (DeclaredTree::Kept(_), LocalDeclarators::Bare(declarator)) => {
                declarator.walk(reader, self.ty.walk(reader, found))
            }
            (
                DeclaredTree::Dropped(_),
                LocalDeclarators::Listed(Declarators { first, .. }) | LocalDeclarators::Bare(first),
            ) => first.initializer.walk(reader, found),
        }
    }
}

impl Walk for Simple {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            Simple::Block(block) => block.walk(reader, found),
            Simple::If(branch) => {
                let found = branch.condition.walk(reader, found);
                let found = branch.then.walk(reader, found);
                branch
                    .otherwise
                    .iter()
                    .fold(found, |found, (_, otherwise)| otherwise.walk(reader, found))
            }
            Simple::While {
                condition, body, ..
            } => body.walk(reader, condition.walk(reader, found)),
            Simple::Do(looped) => looped
                .condition
                .walk(reader, looped.body.walk(reader, found)),
            Simple::For(looped) => {
                let found = match &looped.init {
                    ForInit::Empty => found,
                    ForInit::Variable(variable) => variable.walk(reader, found),
                    ForInit::Expressions(expressions) => expressions.walk(reader, found),
                };
                let found = looped
                    .condition
                    .iter()
                    .fold(found, |found, condition| condition.walk(reader, found));
                let found = match &looped.update {
                    ForUpdate::Empty => found,
                    ForUpdate::Expressions(expressions) => expressions.walk(reader, found),
                };
                looped.body.walk(reader, found)
            }
            Simple::ForEach(looped) => {
                let found = looped.variable.walk(reader, found);
                let found = looped.expression.walk(reader, found);
                looped.body.walk(reader, found)
            }
            Simple::Try(tried) => tried.handled.walk(reader, tried.body.walk(reader, found)),
            Simple::Synchronized { lock, body, .. } => body.walk(reader, lock.walk(reader, found)),
            Simple::Return { value, .. } => value
                .iter()
                .fold(found, |found, value| value.walk(reader, found)),
            Simple::Throw(thrown) => thrown.value.walk(reader, found),
            Simple::Switch(switch) => switch.walk(reader, found),
            Simple::Yield(yielded) => yielded.value.walk(reader, found),
            Simple::Break { .. } | Simple::Continue { .. } | Simple::Empty(_) => found,
            Simple::Assert {
                condition, message, ..
            } => message
                .iter()
                .fold(condition.walk(reader, found), |found, (_, message)| {
                    message.walk(reader, found)
                }),
        }
    }
}

impl Walk for Condition {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.expression.walk(reader, found)
    }
}

impl Walk for Handled {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let (found, catches, finally): (Vec<R::Found>, Vec<&Catch>, _) = match self {
            Handled::Resources {
                resources,
                catches,
                finally,
            } => (
                resources.walk(reader, found),
                catches.iter().collect(),
                finally.as_ref(),
            ),
            Handled::Caught {
                first,
                rest,
                finally,
            } => (
                found,
                std::iter::once(first.as_ref()).chain(rest).collect(),
                finally.as_ref(),
            ),
            Handled::Finally(finally) => (found, Vec::new(), Some(finally)),
        };
        let found = catches
            .iter()
            .fold(found, |found, catch| catch.walk(reader, found));
        finally
            .iter()
            .fold(found, |found, (_, block)| block.walk(reader, found))
    }
}

impl Walk for Resources {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        std::iter::once(&self.first)
            .chain(self.rest.iter().map(|(_, resource)| resource))
            .fold(found, |found, resource| match resource {
                Resource::Variable(variable) => variable.walk(reader, found),
                Resource::Expression(expression) => expression.walk(reader, found),
                Resource::Type(ty) => ty.walk(reader, found),
            })
    }
}

impl Walk for Catch {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = self.modifiers.walk(reader, found);
        let found = std::iter::once(&self.first)
            .chain(self.rest.iter().map(|(_, ty)| ty))
            .fold(found, |found, ty| ty.as_ref().walk(reader, found));
        let found = self.dimensions.walk(reader, found);
        self.body.walk(reader, found)
    }
}

impl Walk for Switch {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.block.entries.iter().fold(
            self.selector.walk(reader, found),
            |found, entry| match entry {
                Entry::Rule { label, body, .. } => {
                    let found = label.walk(reader, found);
                    match body {
                        RuleBody::Block(block) => block.walk(reader, found),
                        RuleBody::Throw(thrown) => thrown.value.walk(reader, found),
                        RuleBody::Expression { expression, .. } => expression.walk(reader, found),
                        RuleBody::Value { value, .. } => value.walk(reader, found),
                    }
                }
                Entry::Group {
                    label, statements, ..
                } => {
                    let found = label.walk(reader, found);
                    let found = reader.read(Construct::Statements(statements), found);
                    statements.walk(reader, found)
                }
            },
        )
    }
}

impl Walk for Label {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            Label::Default(_) => found,
            Label::Case { labels, guard, .. } => guard
                .iter()
                .fold(labels.walk(reader, found), |found, guard| {
                    guard.condition.walk(reader, found)
                }),
        }
    }
}

impl Walk for CaseLabels {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        std::iter::once(&self.first)
            .chain(self.rest.iter().map(|(_, label)| label))
            .fold(found, |found, label| match label {
                CaseLabel::Default(_) => found,
                CaseLabel::Null(expression) | CaseLabel::Constant(expression) => {
                    expression.walk(reader, found)
                }
                CaseLabel::Pattern(pattern) => pattern.walk(reader, found),
            })
    }
}

impl Walk for Pattern {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            Pattern::Any { .. } => found,
            Pattern::Binding {
                modifiers,
                ty,
                rest,
                ..
            } => {
                let found = modifiers.walk(reader, found);
                match DeclaredTree::pattern(ty, rest) {
                    DeclaredTree::Kept(_) => rest.walk(reader, ty.walk(reader, found)),
                    DeclaredTree::Dropped(_) => found,
                }
            }
            Pattern::Record {
                modifiers,
                ty,
                rest,
                components,
            } => {
                let found = modifiers.walk(reader, found);
                let found = match DeclaredTree::pattern(ty, rest) {
                    DeclaredTree::Kept(_) => rest.walk(reader, ty.walk(reader, found)),
                    DeclaredTree::Dropped(_) => found,
                };
                components.walk(reader, found)
            }
        }
    }
}

impl Walk for Components {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.listed
            .iter()
            .flat_map(|(first, rest)| {
                std::iter::once(first).chain(rest.iter().map(|(_, pattern)| pattern))
            })
            .fold(found, |found, pattern| pattern.walk(reader, found))
    }
}

impl Walk for Assigned {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.value
            .iter()
            .fold(self.target.walk(reader, found), |found, (_, value)| {
                value.walk(reader, found)
            })
    }
}

impl Walk for Conditioned {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.branches
            .iter()
            .fold(self.condition.walk(reader, found), |found, branches| {
                branches
                    .otherwise
                    .walk(reader, branches.then.walk(reader, found))
            })
    }
}

impl Walk for Operation {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        reader.take(Taken::Operation(self), found)
    }
}

impl Walk for Target {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            Target::Type(tested) | Target::Binding(tested, _) => tested.walk(reader, found),
            Target::Record(tested, components) => {
                components.walk(reader, tested.walk(reader, found))
            }
        }
    }
}

impl Walk for Tested {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = self.modifiers.walk(reader, found);
        match &self.ty {
            TestedType::Void(ty) => ty.as_ref().walk(reader, found),
            TestedType::Type {
                ty,
                arguments,
                rest,
                referenced,
            } => {
                let found = ty.as_ref().walk(reader, found);
                let found = arguments
                    .iter()
                    .fold(found, |found, arguments| arguments.walk(reader, found));
                let found = rest.walk(reader, found);
                referenced
                    .iter()
                    .fold(found, |found, referenced| referenced.walk(reader, found))
            }
        }
    }
}

impl Walk for Referenced {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = self
            .rest
            .iter()
            .fold(found, |found, rest| rest.walk(reader, found));
        self.continued
            .iter()
            .fold(found, |found, continued| continued.walk(reader, found))
    }
}

impl Walk for Operated {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            Operated::Conditioned(conditioning, value) => {
                let (found, branches) = match conditioning {
                    Conditioning::Stepped(first, rest, branches) => (
                        reader.take(Taken::Continued(first, rest), found),
                        branches.as_ref(),
                    ),
                    Conditioning::Branched(branches) => (found, Some(branches)),
                };
                let found = branches.iter().fold(found, |found, branches| {
                    branches
                        .otherwise
                        .walk(reader, branches.then.walk(reader, found))
                });
                value
                    .iter()
                    .fold(found, |found, (_, value)| value.walk(reader, found))
            }
            Operated::Assigned((_, value)) => value.walk(reader, found),
        }
    }
}

impl Walk for Operand {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        reader.take(Taken::Operand(self), found)
    }
}

impl Walk for Enclosing {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            Enclosing::Binary(_, operation) => operation.walk(reader, found),
            Enclosing::TypeTest(_, target) => target.walk(reader, found),
        }
    }
}

impl Walk for Taken<'_> {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            Taken::Operation(operation) => match operation {
                Operation::Operand(operand) => operand.walk(reader, found),
                Operation::Binary(left, _, _, right) => {
                    right.walk(reader, left.walk(reader, found))
                }
                Operation::TypeTest(tested, _, target) => {
                    target.walk(reader, tested.walk(reader, found))
                }
            },
            Taken::Operand(operand) => match operand {
                Operand::Lambda(lambda, rest) => rest.walk(reader, lambda.walk(reader, found)),
                Operand::Cast(cast) => {
                    let found = cast.ty.as_ref().walk(reader, found);
                    let found = cast.bounds.iter().fold(found, |found, (_, bound)| {
                        bound.as_ref().walk(reader, found)
                    });
                    cast.operand.walk(reader, found)
                }
                Operand::Named(named) => named.walk(reader, found),
                Operand::Basic(basic) => basic.walk(reader, found),
                Operand::Parenthesized(parenthesized, rest) => {
                    rest.walk(reader, parenthesized.expression.walk(reader, found))
                }
                Operand::Headed(head, rest) => rest.walk(reader, head.walk(reader, found)),
                Operand::Annotated(.., split) => split.walk(reader, found),
                Operand::AnnotatedName(name) => name.walk(reader, found),
                Operand::Prefix(_, operand) | Operand::Postfix(operand, _) => {
                    operand.walk(reader, found)
                }
            },
            Taken::Continued(first, rest) => std::iter::once(*first)
                .chain(*rest)
                .fold(found, |found, enclosing| enclosing.walk(reader, found)),
        }
    }
}

impl Walk for Lambda {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = match &self.parameters {
            LambdaParameters::Single(_) => found,
            LambdaParameters::Implicit(Enclosed {
                listed: (first, rest),
                ..
            }) => std::iter::once(first)
                .chain(rest.iter().map(|(_, parameter)| parameter))
                .fold(found, |found, parameter| {
                    parameter.dimensions.walk(reader, found)
                }),
            LambdaParameters::Explicit(declarations) => declarations
                .listed
                .iter()
                .flat_map(|(kind, (first, rest))| {
                    std::iter::once(first)
                        .chain(rest.iter().map(|(_, parameter)| parameter))
                        .map(move |parameter| (kind, parameter))
                })
                .fold(found, |found, (kind, parameter)| match kind {
                    Kind::Var => {
                        let found = parameter.modifiers.walk(reader, found);
                        parameter.dimensions.walk(reader, found)
                    }
                    Kind::Explicit | Kind::Implicit => parameter.walk(reader, found),
                }),
        };
        let found = match &self.body {
            LambdaBody::Block(block) => block.walk(reader, found),
            LambdaBody::Expression(expression) => expression.walk(reader, found),
        };
        reader.read(Construct::Lambda(self), found)
    }
}

impl Walk for ExplicitParameter {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = self.modifiers.walk(reader, found);
        let found = self.declared.walk(reader, found);
        let found = self.rest.walk(reader, found);
        let found = self.varargs.iter().fold(found, |found, (annotations, _)| {
            annotations.walk(reader, found)
        });
        self.dimensions.walk(reader, found)
    }
}

impl Walk for Named {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = reader.read(Construct::Name(&self.name), found);
        let found = match &self.read {
            Read::Typed { typed, .. } => typed.walk(reader, found),
            Read::ClassLiteral { .. } | Read::Referenced { .. } => found,
            Read::Qualified(qualident) => qualident.walk(reader, found),
        };
        self.rest.walk(reader, found)
    }
}

impl Walk for Typed {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            Typed::Array(arrayed) => std::iter::once(&arrayed.first)
                .chain(&arrayed.dimensions)
                .fold(found, |found, dimension| dimension.walk(reader, found)),
            Typed::Generic(generic) => {
                let found = generic.arguments.walk(reader, found);
                let found = generic
                    .members
                    .iter()
                    .flat_map(|(_, (_, arguments))| arguments)
                    .fold(found, |found, arguments| arguments.walk(reader, found));
                generic
                    .dimensions
                    .iter()
                    .fold(found, |found, dimension| dimension.walk(reader, found))
            }
        }
    }
}

impl Walk for BasicTerm {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            BasicTerm::Primitive {
                dimensions, rest, ..
            } => rest.walk(
                reader,
                dimensions
                    .iter()
                    .fold(found, |found, dimension| dimension.walk(reader, found)),
            ),
            BasicTerm::Void { rest, .. } => rest.walk(reader, found),
        }
    }
}

impl Walk for Head {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            Head::Literal(_) | Head::Negative(..) => found,
            Head::This(_, call) => call
                .iter()
                .fold(found, |found, call| call.walk(reader, found)),
            Head::Super(_, suffix) => suffix.walk(reader, found),
            Head::Created(creator) => creator.walk(reader, found),
            Head::Invocation {
                arguments, call, ..
            } => call.walk(reader, arguments.walk(reader, found)),
            Head::Switch(switch) => switch.walk(reader, found),
        }
    }
}

impl Walk for Rest {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            Rest::Index(index) => index.index.walk(reader, found),
            Rest::Reference(reference) => reference.walk(reader, found),
            Rest::Dotted(_, Dotted::Super(_, call)) => call.walk(reader, found),
            Rest::Dotted(_, Dotted::Created(inner)) => inner.walk(reader, found),
            Rest::Dotted(_, Dotted::Select(select)) => select.walk(reader, found),
        }
    }
}

impl Walk for Reference {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.arguments
            .iter()
            .fold(found, |found, arguments| arguments.walk(reader, found))
    }
}

impl Walk for Select {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            Select::Field(_) => found,
            Select::Invoked(invoked) => invoked.walk(reader, found),
        }
    }
}

impl Walk for Invoked {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.call.walk(
            reader,
            self.arguments
                .iter()
                .fold(found, |found, arguments| arguments.walk(reader, found)),
        )
    }
}

impl Walk for SuperSuffix {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            SuperSuffix::Call(call) => call.walk(reader, found),
            SuperSuffix::Reference(reference) => reference.walk(reader, found),
            SuperSuffix::Select(_, select) => select.walk(reader, found),
        }
    }
}

impl<A: Walk> Walk for Call<A> {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.listed
            .iter()
            .flat_map(|(first, rest)| {
                std::iter::once(first.as_ref()).chain(rest.iter().map(|(_, argument)| argument))
            })
            .fold(found, |found, argument| argument.walk(reader, found))
    }
}

impl Walk for Qualident {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = self
            .segments
            .iter()
            .fold(found, |found, (_, segment)| match segment {
                Segment::Field(_) => found,
                Segment::Typed(arguments, _) => arguments.walk(reader, found),
            });
        match &self.end {
            None => found,
            Some(End::Call(call)) => call.walk(reader, found),
            Some(End::Index(index)) => index.index.walk(reader, found),
            Some(End::Dotted(_, qualified)) => match qualified.as_ref() {
                Qualified::Class(_) | Qualified::This(_) => found,
                Qualified::Super(_, suffix) => suffix.walk(reader, found),
                Qualified::Created(inner) => inner.walk(reader, found),
                Qualified::Invoked(invoked) => invoked.walk(reader, found),
            },
        }
    }
}

impl Walk for Creator {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = self
            .arguments
            .iter()
            .fold(found, |found, arguments| arguments.walk(reader, found));
        match &self.created {
            Created::Class(instance) => instance.walk(reader, found),
            Created::Initialized {
                base,
                first,
                more,
                initializer,
            } => {
                let found = std::iter::once(first)
                    .chain(more)
                    .fold(base.walk(reader, found), |found, dimension| {
                        dimension.walk(reader, found)
                    });
                initializer.walk(reader, found)
            }
            Created::Sized {
                base,
                first,
                more,
                empty,
            } => {
                let found = std::iter::once(first)
                    .chain(more)
                    .fold(base.walk(reader, found), |found, sized| {
                        sized.walk(reader, found)
                    });
                empty
                    .iter()
                    .fold(found, |found, dimension| dimension.walk(reader, found))
            }
        }
    }
}

impl<A: Walk> Walk for Instance<A> {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = self.body.iter().fold(found, |found, body| {
            reader.read(Construct::Anonymous(body), found)
        });
        let found = self
            .annotations
            .iter()
            .fold(found, |found, annotation| annotation.walk(reader, found));
        let found = self.class.walk(reader, found);
        let found = self.call.walk(reader, found);
        self.body
            .iter()
            .fold(found, |found, body| body.walk(reader, found))
    }
}

impl Walk for Inner {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.instance.walk(
            reader,
            self.arguments
                .iter()
                .fold(found, |found, arguments| arguments.walk(reader, found)),
        )
    }
}

impl Walk for Sized {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.size.walk(
            reader,
            self.annotations
                .iter()
                .fold(found, |found, annotation| annotation.walk(reader, found)),
        )
    }
}

impl Walk for AnnotatedReference {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let (first, rest) = &self.annotations;
        let found = std::iter::once(first)
            .chain(rest)
            .fold(found, |found, annotation| annotation.walk(reader, found));
        let found = match &self.qualifier {
            Qualifier::Names { name, .. } => reader.read(Construct::Name(name), found),
            Qualifier::Super(_) => found,
            Qualifier::QualifiedSuper { name, segments, .. } => segments.iter().fold(
                reader.read(Construct::Name(name), found),
                |found, (_, segment)| match segment {
                    Segment::Field(_) => found,
                    Segment::Typed(arguments, _) => arguments.walk(reader, found),
                },
            ),
            Qualifier::Selected(selected) => selected.walk(reader, found),
        };
        self.reference.walk(reader, found)
    }
}

impl Walk for Selected {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            Selected::Lambda(lambda, rest) => rest.walk(reader, lambda.walk(reader, found)),
            Selected::Named { name, read, rest } => {
                let found = reader.read(Construct::Name(name), found);
                let found = match read.as_ref() {
                    Unreferenced::Typed { typed, .. } => typed.walk(reader, found),
                    Unreferenced::ClassLiteral { .. } => found,
                    Unreferenced::Qualified(qualident) => qualident.walk(reader, found),
                };
                rest.walk(reader, found)
            }
            Selected::Referenced {
                name,
                reference,
                rest,
                ..
            } => {
                let found = reader.read(Construct::Name(name), found);
                let found = reference.walk(reader, found);
                rest.walk(reader, found)
            }
            Selected::Basic(basic) => basic.walk(reader, found),
            Selected::Parenthesized(parenthesized, rest) => {
                rest.walk(reader, parenthesized.expression.walk(reader, found))
            }
            Selected::Headed(head, rest) => rest.walk(reader, head.walk(reader, found)),
        }
    }
}

impl Walk for AnnotatedName {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = reader.read(Construct::Name(&self.name), found);
        let found = self
            .class
            .iter()
            .flat_map(|(_, (annotations, _))| annotations)
            .fold(found, |found, annotation| annotation.walk(reader, found));
        let found = self.qualident.walk(reader, found);
        self.rest.walk(reader, found)
    }
}

impl Walk for TypeOrVoid {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            TypeOrVoid::Void { annotations, .. } => annotations
                .iter()
                .fold(found, |found, annotation| annotation.walk(reader, found)),
            TypeOrVoid::Type(ty) => ty.walk(reader, found),
        }
    }
}

impl<A: Walk> Walk for Type<A> {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.dimensions
            .iter()
            .fold(self.base.walk(reader, found), |found, dimension| {
                dimension.walk(reader, found)
            })
    }
}

impl<A: Walk> Walk for Base<A> {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = self
            .annotations
            .iter()
            .fold(found, |found, annotation| annotation.walk(reader, found));
        match &self.kind {
            BaseKind::Primitive(_) => found,
            BaseKind::Class(class) => class.walk(reader, found),
        }
    }
}

impl<A: Walk> Walk for ClassType<A> {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = reader.read(Construct::Name(&self.name.lexeme), found);
        let found = self
            .arguments
            .iter()
            .fold(found, |found, arguments| arguments.walk(reader, found));
        self.members.iter().fold(found, |found, member| {
            let found = member
                .annotations
                .iter()
                .fold(found, |found, annotation| annotation.walk(reader, found));
            member
                .arguments
                .iter()
                .fold(found, |found, arguments| arguments.walk(reader, found))
        })
    }
}

impl<A: Walk> Walk for TypeArguments<A> {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        std::iter::once(self.first.as_ref())
            .chain(self.rest.iter().map(|(_, argument)| argument))
            .fold(found, |found, argument| argument.walk(reader, found))
    }
}

impl<A: Walk> Walk for CreatorArguments<A> {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            CreatorArguments::Diamond { .. } => found,
            CreatorArguments::Arguments(arguments) => arguments.walk(reader, found),
        }
    }
}

impl Walk for Argument {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        match self {
            Argument::Type(ty) => ty.walk(reader, found),
            Argument::Wildcard {
                annotations, bound, ..
            } => {
                let found = annotations
                    .iter()
                    .fold(found, |found, annotation| annotation.walk(reader, found));
                bound
                    .iter()
                    .fold(found, |found, (_, ty)| ty.walk(reader, found))
            }
        }
    }
}

impl Walk for ArgumentType {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.rest.walk(reader, self.ty.walk(reader, found))
    }
}

impl Walk for TypeRest {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = self
            .selected
            .iter()
            .fold(found, |found, selected| selected.walk(reader, found));
        self.bracketed
            .iter()
            .fold(found, |found, bracketed| bracketed.walk(reader, found))
    }
}

impl Walk for TypeSelected {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        let found = self
            .type_annotations
            .iter()
            .fold(found, |found, annotation| annotation.walk(reader, found));
        self.arguments
            .iter()
            .fold(found, |found, arguments| arguments.walk(reader, found))
    }
}

impl Walk for Bracketed {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        std::iter::once(&self.first)
            .chain(&self.dimensions)
            .fold(found, |found, dimension| dimension.walk(reader, found))
    }
}

impl Walk for Dimension {
    fn walk<R: Reader>(&self, reader: &R, found: Vec<R::Found>) -> Vec<R::Found> {
        self.annotations
            .iter()
            .fold(found, |found, annotation| annotation.walk(reader, found))
    }
}
