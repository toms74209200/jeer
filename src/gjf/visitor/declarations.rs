use super::super::builder::{Op, Unformatted};
use super::super::doc::{BreakMode, HeaderMark, Indent};
use super::super::input::{CommentKind, TokKind};
use super::super::output::BlankLine;
use super::declared::{Declared, DeclaredHead, DeclaredTree, DeclaredType};
use super::expressions::{Argued, operation_start};
use super::primaries::Class;
use super::statements::Collapse;
use super::types::{ANNOTATION, TypeAnnotations, annotated_start, base_start};
use super::{
    BREAK, CLOSE, Direction, FILL, FILL_SPACE, FORCED, MINUS_FOUR, MINUS_TWO, Marked,
    OPEN_PLUS_FOUR, OPEN_PLUS_TWO, OPEN_ZERO, PLUS_FOUR, PLUS_TWO, SPACE, SPACE_BREAK, Visitor,
    ZERO,
};
use crate::lexer::token::{Punct, Token, TokenKind};
use crate::parser::blocks::{
    Block, BlockStatement, EmbeddedStatement, Executable, ForInit, ForUpdate, LocalVariable,
    Modifiers as LocalModifiers, Resource, Statement, StatementExpression, StatementExpressions,
};
use crate::parser::case_labels::CaseLabel;
use crate::parser::compilation_unit::{CompilationUnit, Item, Module, Package};
use crate::parser::control::{Catch, Handled, If, Resources, Simple};
use crate::parser::creators::ArrayInitializer;
use crate::parser::declarations::{
    Body, Declarator as TypedDeclarator, Field, Initializer, LocalDeclarators, Member, Method,
    Parameter, Returns,
};
use crate::parser::grammar::Lexeme;
use crate::parser::modifiers::{
    Annotation, AnnotationArguments, Arguments, ElementValue, Modifier,
};
use crate::parser::operators::Assigned as Expression;
use crate::parser::switch::{Entry, Label, RuleBody, Switch};
use crate::parser::syntax::{Element, Node, NodeKind};
use crate::parser::type_declarations::{
    ClassBody, Clause, Component, EnumBody, EnumConstant, EnumItem, Form, TypeDeclaration,
    TypeParameters,
};
use crate::parser::types::{
    Base, BaseKind, ClassType, Dimension, NameKind, Type, TypeName, TypeOrVoid,
};
use crate::parser::units::{Directive, Import, ImportTail, QualifiedName};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Declaration {
    Local,
    Parameter,
}

#[derive(Clone, Copy)]
enum ReturnType<'a> {
    Void(&'a Lexeme),
    Value(&'a Type),
}

pub(super) const NODE: for<'n> fn(&'n Element) -> Option<&'n Node> = |item| match item {
    Element::Node(node) => Some(node),
    Element::Token(_) => None,
};

pub(super) fn field_annotation_direction(modifiers: &[Modifier]) -> Direction {
    let vertical = modifiers.iter().any(|modifier| match modifier {
        Modifier::Keyword(_) => false,
        Modifier::Annotation(annotation) => match &annotation.arguments {
            AnnotationArguments::Bare
            | AnnotationArguments::Closed(Arguments { listed: None, .. }) => false,
            AnnotationArguments::Closed(Arguments {
                listed: Some(_), ..
            })
            | AnnotationArguments::Unclosed(_) => true,
        },
    });
    match vertical {
        true => Direction::Vertical,
        false => Direction::Horizontal,
    }
}

#[derive(Clone, Copy)]
enum Value<'a> {
    Array(&'a ArrayInitializer, &'a Node),
    Expression(&'a Expression, &'a Node),
}

#[derive(Clone, Copy)]
struct Fragment<'a> {
    comma: Option<&'a Lexeme>,
    declarator: &'a TypedDeclarator,
    node: &'a Node,
    initializer: Option<(&'a Lexeme, Value<'a>)>,
}

fn local_fragments<'a>(variable: &'a LocalVariable, node: &'a Node) -> Vec<Fragment<'a>> {
    let value = |fragment: &'a Node, skipped: usize| {
        fragment
            .children
            .iter()
            .filter_map(NODE)
            .skip(skipped)
            .find(|child| child.kind != NodeKind::Dimension)
    };
    let declared: Vec<(
        Option<&'a Lexeme>,
        &'a TypedDeclarator,
        &'a Node,
        Option<&'a Node>,
    )> = match &variable.declarators {
        LocalDeclarators::Listed(declarators) => std::iter::once((None, &declarators.first))
            .chain(
                declarators
                    .rest
                    .iter()
                    .map(|(comma, declarator)| (Some(comma), declarator)),
            )
            .zip(node.children.iter().filter_map(NODE).skip(2))
            .map(|((comma, declarator), fragment)| {
                (comma, declarator, fragment, value(fragment, 0))
            })
            .collect(),
        LocalDeclarators::Bare(declarator) => vec![(None, declarator, node, value(node, 2))],
    };
    declared
        .into_iter()
        .map(|(comma, declarator, fragment, value)| Fragment {
            comma,
            declarator,
            node: fragment,
            initializer: declarator.initializer.as_ref().zip(value).map(
                |((equals, initializer), value)| {
                    let assigned = match initializer {
                        Initializer::Array(array) => Value::Array(array, value),
                        Initializer::Expression(expression) => Value::Expression(expression, value),
                    };
                    (equals, assigned)
                },
            ),
        })
        .collect()
}

struct Formal<'a> {
    modifiers: &'a [Modifier],
    ty: DeclaredType<'a>,
    named: Named<'a>,
}

#[derive(Clone, Copy)]
enum Named<'a> {
    Name {
        start: &'a Token,
        varargs: Option<(&'a [Annotation], &'a Lexeme)>,
        name: &'a Lexeme,
        dimensions: &'a [Dimension],
    },
    Receiver(Option<&'a (Lexeme, Lexeme)>, &'a Lexeme),
}

impl<'a> From<&'a Parameter> for Formal<'a> {
    fn from(parameter: &'a Parameter) -> Self {
        match parameter {
            Parameter::Formal {
                modifiers,
                ty,
                rest,
                annotations,
                ellipsis,
                name,
                dimensions,
            } => Formal {
                modifiers: &modifiers.modifiers,
                ty: DeclaredType::selected(ty, rest),
                named: Named::Name {
                    start: declared_start(&modifiers.modifiers, ty.into()),
                    varargs: ellipsis
                        .as_ref()
                        .map(|ellipsis| (annotations.as_slice(), ellipsis)),
                    name,
                    dimensions,
                },
            },
            Parameter::Receiver {
                modifiers,
                ty,
                rest,
                qualifier,
                this,
            } => Formal {
                modifiers: &modifiers.modifiers,
                ty: DeclaredType::selected(ty, rest),
                named: Named::Receiver(qualifier.as_ref(), this),
            },
        }
    }
}

impl<'a> From<&'a Component> for Formal<'a> {
    fn from(component: &'a Component) -> Self {
        Formal {
            modifiers: &component.modifiers.modifiers,
            ty: DeclaredType::selected(&component.ty, &component.rest),
            named: Named::Name {
                start: declared_start(&component.modifiers.modifiers, (&component.ty).into()),
                varargs: component
                    .ellipsis
                    .as_ref()
                    .map(|ellipsis| (component.annotations.as_slice(), ellipsis)),
                name: &component.name,
                dimensions: &[],
            },
        }
    }
}

pub(super) fn declared_start<'t>(modifiers: &'t [Modifier], ty: DeclaredType<'t>) -> &'t Token {
    match modifiers.first() {
        Some(Modifier::Keyword(keyword)) => &keyword.token,
        Some(Modifier::Annotation(annotation)) => &annotation.at.token,
        None => ty.start(),
    }
}

fn initializer_start<'t>(static_: Option<&'t Lexeme>, block: &'t Block) -> &'t Token {
    match static_ {
        Some(keyword) => &keyword.token,
        None => &block.open.token,
    }
}

fn headed_start<'t>(
    modifiers: &'t [Modifier],
    parameters: Option<&'t TypeParameters>,
    rest: &'t Token,
) -> &'t Token {
    match (modifiers.first(), parameters) {
        (Some(Modifier::Keyword(keyword)), _) => &keyword.token,
        (Some(Modifier::Annotation(annotation)), None) => &annotation.at.token,
        (Some(Modifier::Annotation(annotation)), Some(parameters))
            if annotation.at.token.start < parameters.open.token.start =>
        {
            &annotation.at.token
        }
        (_, Some(parameters)) => &parameters.open.token,
        (None, None) => rest,
    }
}

fn type_declaration_start(declaration: &TypeDeclaration) -> &Token {
    let keyword = match &declaration.form {
        Form::Interface { at: Some(at), .. } => at,
        Form::Class { .. }
        | Form::Interface { at: None, .. }
        | Form::Enum { .. }
        | Form::Record { .. } => &declaration.keyword,
    };
    headed_start(&declaration.modifiers.modifiers, None, &keyword.token)
}

fn module_start(module: &Module) -> &Token {
    let keyword = module.open.as_ref().unwrap_or(&module.keyword);
    headed_start(&module.modifiers.modifiers, None, &keyword.token)
}

fn method_start(method: &Method) -> &Token {
    let returned = match &method.returns {
        Returns::Constructor => &method.name.token,
        Returns::Void {
            annotations,
            keyword,
        } => annotated_start(annotations, keyword),
        Returns::Value(ty) => base_start(&ty.base),
    };
    headed_start(
        &method.modifiers.modifiers,
        method.parameters.as_ref(),
        returned,
    )
}

fn member_start(member: &Member) -> &Token {
    match member {
        Member::Empty(semicolon) => &semicolon.token,
        Member::Type(declaration) => type_declaration_start(declaration),
        Member::Initializer { static_, block } => initializer_start(static_.as_ref(), block),
        Member::Compact {
            modifiers,
            parameters,
            name,
            ..
        } => headed_start(&modifiers.modifiers, parameters.as_deref(), &name.token),
        Member::Method(method) => method_start(method),
        Member::Field(field) => {
            headed_start(&field.modifiers.modifiers, None, base_start(&field.ty.base))
        }
    }
}

fn unit_start(unit: &CompilationUnit) -> Option<&Token> {
    let package = unit
        .package
        .iter()
        .map(|package| headed_start(&package.modifiers.modifiers, None, &package.keyword.token));
    let items = unit.items.iter().map(|item| match item {
        Item::Import { keyword, .. } => &keyword.token,
        Item::Empty(semicolon) => &semicolon.token,
        Item::Module(module) => module_start(module),
        Item::Declaration(declaration) => type_declaration_start(declaration),
        Item::Member(member) => member_start(member),
    });
    package.chain(items).next()
}

fn leading_modifiers<'t>(
    modifiers: &'t [Modifier],
    parameters: Option<&TypeParameters>,
) -> &'t [Modifier] {
    let leading = match parameters {
        Some(parameters) => modifiers.partition_point(|modifier| {
            let start = match modifier {
                Modifier::Keyword(keyword) => keyword.token.start,
                Modifier::Annotation(annotation) => annotation.at.token.start,
            };
            start < parameters.open.token.start
        }),
        None => modifiers.len(),
    };
    &modifiers[..leading]
}

#[derive(Clone, Copy)]
enum Appended {
    Once,
    Twice,
}

#[derive(Clone, Copy)]
enum BodyMember<'a> {
    Empty(&'a Lexeme),
    Type(&'a TypeDeclaration),
    Field(&'a Field),
    Method(&'a Method, Appended),
    Initializer(Option<&'a Lexeme>, &'a Block),
    Compact(
        &'a [Modifier],
        Option<&'a TypeParameters>,
        &'a Lexeme,
        &'a Block,
    ),
}

impl<'a> From<&'a Member> for BodyMember<'a> {
    fn from(member: &'a Member) -> Self {
        match member {
            Member::Empty(semicolon) => BodyMember::Empty(semicolon),
            Member::Type(declaration) => BodyMember::Type(declaration),
            Member::Field(field) => BodyMember::Field(field),
            Member::Method(method) => BodyMember::Method(method, Appended::Once),
            Member::Initializer { static_, block } => {
                BodyMember::Initializer(static_.as_ref(), block)
            }
            Member::Compact {
                modifiers,
                parameters,
                name,
                block,
            } => BodyMember::Compact(&modifiers.modifiers, parameters.as_deref(), name, block),
        }
    }
}

enum UnitItem<'a> {
    Member(BodyMember<'a>),
    Emitted(Emitted<'a>),
}

enum Emitted<'a> {
    Import(&'a Lexeme, &'a Import),
    Declaration(&'a TypeDeclaration),
    Module(&'a Module),
}

fn unit_item(implicit: bool, item: &Item) -> Option<UnitItem<'_>> {
    match (implicit, item) {
        (true, Item::Empty(semicolon)) => Some(UnitItem::Member(BodyMember::Empty(semicolon))),
        (false, Item::Empty(_)) => None,
        (true, Item::Declaration(declaration)) => {
            Some(UnitItem::Member(BodyMember::Type(declaration)))
        }
        (false, Item::Declaration(declaration)) => {
            Some(UnitItem::Emitted(Emitted::Declaration(declaration)))
        }
        (_, Item::Member(member)) => Some(UnitItem::Member(match &**member {
            Member::Method(method) => BodyMember::Method(method, Appended::Twice),
            member => BodyMember::from(member),
        })),
        (_, Item::Import { keyword, body }) => {
            Some(UnitItem::Emitted(Emitted::Import(keyword, body)))
        }
        (_, Item::Module(module)) => Some(UnitItem::Emitted(Emitted::Module(module))),
    }
}

impl<'a> Visitor<'a> {
    pub fn compilation_unit(
        &mut self,
        typed: &'a CompilationUnit,
        unit: &'a Node,
    ) -> Result<(), Unformatted> {
        unit_start(typed)
            .map(|start| self.markdown_javadoc(start))
            .transpose()?;
        let nodes: Vec<&'a Node> = unit.children.iter().filter_map(NODE).collect();
        let packaged = typed.package.iter().count();
        let implicit = typed
            .items
            .iter()
            .any(|item| matches!(item, Item::Member(_)));
        for (package, node) in typed.package.iter().zip(&nodes) {
            self.package(package, node)?;
            self.builder.add(FORCED)?;
        }
        let items: Vec<(usize, &'a Item, &'a Node)> = typed
            .items
            .iter()
            .zip(nodes.iter().skip(packaged).copied())
            .enumerate()
            .map(|(index, (item, node))| (index, item, node))
            .collect();
        let mut members: Vec<(BodyMember<'a>, &'a Node)> = Vec::new();
        let mut emitted: Vec<(usize, Emitted<'a>, &'a Node)> = Vec::new();
        let classified = items.iter().filter_map(|&(index, item, node)| {
            unit_item(implicit, item).map(|classified| (index, classified, node))
        });
        for (index, classified, node) in classified {
            match classified {
                UnitItem::Member(member) => members.push((member, node)),
                UnitItem::Emitted(item) => emitted.push((index, item, node)),
            }
        }
        for (index, item, node) in emitted {
            let after_first = packaged > 0 || index > 0;
            match item {
                Emitted::Import(keyword, body) => {
                    let after_import =
                        index > 0 && matches!(typed.items[index - 1], Item::Import { .. });
                    if after_first && !after_import {
                        self.builder.add(Op::BlankLine(BlankLine::Yes))?;
                    }
                    self.builder.add(Op::BlankLine(BlankLine::Preserve))?;
                    self.import(keyword, body)?;
                }
                Emitted::Declaration(declaration) => {
                    if after_first {
                        self.builder.add(Op::BlankLine(BlankLine::Yes))?;
                    }
                    self.type_declaration(declaration, node)?;
                }
                Emitted::Module(module) => {
                    if after_first {
                        self.builder.add(Op::BlankLine(BlankLine::Yes))?;
                    }
                    self.markdown_javadoc(module_start(module))?;
                    for (annotation, annotation_node) in
                        module
                            .modifiers
                            .modifiers
                            .iter()
                            .filter_map(ANNOTATION)
                            .zip(
                                node.children.iter().filter_map(NODE).take(1).flat_map(
                                    |modifiers| modifiers.children.iter().filter_map(NODE),
                                ),
                            )
                    {
                        self.typed_annotation(annotation, annotation_node)?;
                        self.builder.add(FORCED)?;
                    }
                    self.module_declaration(module)?;
                }
            }
            self.builder.add(FORCED)?;
        }
        if !members.is_empty() {
            if packaged > 0 || items.len() > members.len() {
                self.builder.add(Op::BlankLine(BlankLine::Yes))?;
            }
            self.builder.add(Op::Open(MINUS_TWO))?;
            self.typed_members(&members, |_| Some(BlankLine::Preserve))?;
            self.builder.add(CLOSE)?;
            self.builder.add(FORCED)?;
        }
        Ok(())
    }

    fn package(&mut self, package: &'a Package, node: &'a Node) -> Result<(), Unformatted> {
        for (modifier, annotation_node) in package.modifiers.modifiers.iter().zip(
            node.children
                .iter()
                .filter_map(NODE)
                .take(1)
                .flat_map(|modifiers| modifiers.children.iter().filter_map(NODE)),
        ) {
            let Modifier::Annotation(annotation) = modifier else {
                return Err(Unformatted::Deferred);
            };
            self.builder.add(FORCED)?;
            self.typed_annotation(annotation, annotation_node)?;
        }
        if !package.modifiers.modifiers.is_empty() {
            self.builder.add(FORCED)?;
        }
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.token(&package.keyword.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        let name = &package.body.name;
        for part in
            std::iter::once(&name.first).chain(name.rest.iter().flat_map(|(dot, part)| [dot, part]))
        {
            self.token(&part.token, ZERO, None)?;
        }
        self.builder.add(CLOSE)?;
        self.token(&package.body.semicolon.token, ZERO, None)
    }

    fn import(&mut self, keyword: &'a Lexeme, body: &'a Import) -> Result<(), Unformatted> {
        self.builder.add(Op::Sync(keyword.token.start))?;
        self.token(&keyword.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        let (qualifier, name, semicolon): (Option<&'a Lexeme>, Vec<&'a Lexeme>, &'a Lexeme) =
            match body {
                Import::Module {
                    module,
                    name,
                    semicolon,
                } => (
                    Some(module),
                    std::iter::once(&name.first)
                        .chain(name.rest.iter().flat_map(|(dot, part)| [dot, part]))
                        .collect(),
                    semicolon,
                ),
                Import::Type {
                    static_,
                    first,
                    dot,
                    tail,
                    semicolon,
                } => (
                    static_.as_ref(),
                    [first, dot]
                        .into_iter()
                        .chain(match tail {
                            ImportTail::Star(star) => vec![star],
                            ImportTail::Names { name, more, star } => std::iter::once(name)
                                .chain(more.iter().flat_map(|(dot, part)| [dot, part]))
                                .chain(star.iter().flat_map(|(dot, star)| [dot, star]))
                                .collect(),
                        })
                        .collect(),
                    semicolon,
                ),
            };
        if let Some(qualifier) = qualifier {
            self.token(&qualifier.token, ZERO, None)?;
            self.builder.add(SPACE)?;
        }
        let qualified: String = name
            .iter()
            .map(|part| &self.source[part.token.start..part.token.end])
            .collect();
        let type_annotations = [
            "org.jspecify.annotations.NonNull",
            "org.jspecify.annotations.Nullable",
            "org.checkerframework.checker.nullness.qual.NonNull",
            "org.checkerframework.checker.nullness.qual.Nullable",
        ];
        if type_annotations.contains(&qualified.as_str()) {
            let simple = qualified.rsplit('.').next().unwrap_or_default();
            self.type_annotations.insert(simple.to_owned());
        }
        for part in name {
            self.token(&part.token, ZERO, None)?;
        }
        self.token(&semicolon.token, ZERO, None)
    }

    fn markdown_javadoc(&mut self, start: &Token) -> Result<(), Unformatted> {
        let tokens = &self.builder.input.tokens;
        let index = tokens.partition_point(|token| token.tok.position < start.start);
        let javadoc = tokens
            .get(index)
            .filter(|token| token.tok.position == start.start)
            .and_then(|token| {
                token
                    .before
                    .iter()
                    .rev()
                    .find(|tok| tok.text.starts_with("/**") || tok.text.starts_with("///"))
            });
        match javadoc.map(|tok| (tok.kind, tok.position, tok.text.as_str())) {
            Some((TokKind::Comment(CommentKind::MarkdownDoc, _), position, comment)) => {
                let text = crate::gjf::javadoc::text::markdown_comment_text(comment);
                let marked = match crate::gjf::javadoc::markdown::parse(&text)
                    .ok_or(Unformatted::Deferred)?
                {
                    Ok(positions) => Marked::Javadoc { text, positions },
                    Err(crate::gjf::javadoc::markdown::Unsupported) => Marked::Unsupported,
                };
                self.markdown_positions.insert(position, marked);
                Ok(())
            }
            Some((TokKind::Comment(CommentKind::Line, _), position, _)) => {
                self.markdown_positions
                    .insert(position, Marked::LineComment);
                Ok(())
            }
            Some(_) | None => Ok(()),
        }
    }

    pub(super) fn split_modifiers(
        &self,
        modifiers: &'a [Modifier],
    ) -> (&'a [Modifier], Vec<&'a Annotation>) {
        let suffix: Vec<&'a Annotation> = modifiers
            .iter()
            .rev()
            .map_while(|modifier| match modifier {
                Modifier::Annotation(annotation)
                    if annotation.name.rest.is_empty()
                        && self.type_annotations.contains(
                            &self.source[annotation.name.first.token.start
                                ..annotation.name.first.token.end],
                        ) =>
                {
                    Some(annotation.as_ref())
                }
                Modifier::Annotation(_) | Modifier::Keyword(_) => None,
            })
            .collect();
        let (declaration, _) = modifiers.split_at(modifiers.len() - suffix.len());
        (declaration, suffix.into_iter().rev().collect())
    }

    pub(super) fn inline_annotations(
        &mut self,
        annotations: &[(&'a Annotation, &'a Node)],
    ) -> Result<(), Unformatted> {
        for (index, &(annotation, node)) in annotations.iter().enumerate() {
            if index > 0 {
                self.builder.add(FILL_SPACE)?;
            }
            self.typed_annotation(annotation, node)?;
        }
        Ok(())
    }

    fn vertical_annotations(
        &mut self,
        annotations: &[(&'a Annotation, &'a Node)],
    ) -> Result<(), Unformatted> {
        for &(annotation, node) in annotations {
            self.builder.add(FORCED)?;
            self.typed_annotation(annotation, node)?;
            self.builder.add(FORCED)?;
        }
        Ok(())
    }

    pub(super) fn typed_modifiers(
        &mut self,
        typed: &'a [Modifier],
        modifiers: &'a Node,
        direction: Direction,
        tag: Option<super::super::doc::BreakTag>,
    ) -> Result<Vec<(&'a Annotation, &'a Node)>, Unformatted> {
        let (declaration, annotations) = self.split_modifiers(typed);
        let (elements, annotation_elements) = modifiers
            .children
            .split_at_checked(declaration.len())
            .ok_or(Unformatted::Deferred)?;
        let paired: Vec<(&'a Annotation, &'a Node)> = annotations
            .into_iter()
            .zip(annotation_elements.iter().filter_map(NODE))
            .collect();
        self.declaration_modifiers(declaration, elements, direction, tag)?;
        Ok(paired)
    }

    fn declaration_modifiers(
        &mut self,
        items: &'a [Modifier],
        elements: &'a [Element],
        direction: Direction,
        tag: Option<super::super::doc::BreakTag>,
    ) -> Result<(), Unformatted> {
        if items.is_empty() {
            return Ok(());
        }
        let separator = match direction {
            Direction::Vertical => Op::Break {
                mode: BreakMode::Forced,
                flat: "",
                plus_indent: ZERO,
                tag,
            },
            Direction::Horizontal => Op::Break {
                mode: BreakMode::Unified,
                flat: " ",
                plus_indent: ZERO,
                tag,
            },
        };
        self.builder.add(OPEN_ZERO)?;
        let mut index = 0;
        while let Some(Modifier::Annotation(annotation)) = items.get(index) {
            if index > 0 {
                self.builder.add(separator.clone())?;
            }
            let node = elements
                .get(index)
                .and_then(NODE)
                .ok_or(Unformatted::Deferred)?;
            self.typed_annotation(annotation, node)?;
            index += 1;
        }
        self.builder.add(CLOSE)?;
        if index == items.len() {
            self.builder.add(separator)?;
            return Ok(());
        }
        if index > 0 {
            self.builder.add(separator)?;
        }
        self.builder.add(OPEN_ZERO)?;
        let mut first = true;
        while let Some(item) = items.get(index) {
            if !first {
                self.builder.add(OPEN_ZERO)?;
                self.builder.add(FILL_SPACE)?;
                self.builder.add(CLOSE)?;
            }
            match item {
                Modifier::Keyword(keyword)
                    if &self.source[keyword.token.start..keyword.token.end] == "non" =>
                {
                    for part in items.get(index..index + 3).ok_or(Unformatted::Deferred)? {
                        let Modifier::Keyword(part) = part else {
                            return Err(Unformatted::Deferred);
                        };
                        self.token(&part.token, ZERO, None)?;
                    }
                    index += 3;
                }
                Modifier::Keyword(keyword) => {
                    self.token(&keyword.token, ZERO, None)?;
                    index += 1;
                }
                Modifier::Annotation(annotation) => {
                    let node = elements
                        .get(index)
                        .and_then(NODE)
                        .ok_or(Unformatted::Deferred)?;
                    self.typed_annotation(annotation, node)?;
                    index += 1;
                }
            }
            first = false;
        }
        self.builder.add(CLOSE)?;
        self.builder.add(OPEN_ZERO)?;
        self.builder.add(FILL_SPACE)?;
        self.builder.add(CLOSE)?;
        Ok(())
    }

    fn type_declaration(
        &mut self,
        typed: &'a TypeDeclaration,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        self.markdown_javadoc(type_declaration_start(typed))?;
        let children: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
        let of = |kind: NodeKind| {
            children
                .iter()
                .copied()
                .filter(move |child| child.kind == kind)
        };
        match &typed.form {
            Form::Interface {
                at: Some(at), body, ..
            } => {
                self.builder.add(OPEN_ZERO)?;
                self.modifier_annotations(&typed.modifiers.modifiers, &children)?;
                self.builder.add(OPEN_ZERO)?;
                self.token(&at.token, ZERO, None)?;
                self.token(&typed.keyword.token, ZERO, None)?;
                self.builder.add(SPACE_BREAK)?;
                self.token(&typed.name.token, ZERO, None)?;
                self.builder.add(CLOSE)?;
                self.builder.add(CLOSE)?;
                for body_node in of(NodeKind::ClassBody) {
                    self.typed_class_body(body, body_node)?;
                }
                Ok(())
            }
            Form::Class {
                parameters,
                extends,
                implements,
                permits,
                body,
            } => {
                self.modifier_annotations(&typed.modifiers.modifiers, &children)?;
                self.type_name(typed, parameters)?;
                let indent = match (extends, implements, permits) {
                    (None, None, None) => ZERO,
                    (_, _, _) => PLUS_FOUR,
                };
                for (typed, type_parameters) in parameters.iter().zip(of(NodeKind::TypeParameters))
                {
                    self.typed_type_parameters(typed, type_parameters, indent.clone())?;
                }
                for (superclass, clause) in extends.iter().zip(of(NodeKind::ExtendsClause)) {
                    self.builder.add(FILL_SPACE)?;
                    self.token(&superclass.keyword.token, ZERO, None)?;
                    self.builder.add(SPACE)?;
                    for ty in clause.children.iter().filter_map(NODE) {
                        self.typed_type_or_void(&superclass.ty, ty)?;
                    }
                }
                for (clause, clause_node) in implements.iter().zip(of(NodeKind::ImplementsClause)) {
                    self.typed_clause(clause, clause_node, Self::typed_type_or_void)?;
                }
                for (clause, clause_node) in permits.iter().zip(of(NodeKind::PermitsClause)) {
                    self.typed_clause(clause, clause_node, |visitor, name, _| {
                        visitor.builder.add(Op::Sync(name.first.token.start))?;
                        visitor.typed_names(
                            &name.first.token,
                            name.rest.iter().map(|(dot, part)| (dot, part)),
                        )
                    })?;
                }
                self.builder.add(CLOSE)?;
                for body_node in of(NodeKind::ClassBody) {
                    self.typed_class_body(body, body_node)?;
                }
                Ok(())
            }
            Form::Interface {
                at: None,
                parameters,
                extends,
                permits,
                body,
            } => {
                self.modifier_annotations(&typed.modifiers.modifiers, &children)?;
                self.type_name(typed, parameters)?;
                let indent = match (extends, permits) {
                    (None, None) => ZERO,
                    (_, _) => PLUS_FOUR,
                };
                for (typed, type_parameters) in parameters.iter().zip(of(NodeKind::TypeParameters))
                {
                    self.typed_type_parameters(typed, type_parameters, indent.clone())?;
                }
                for (clause, clause_node) in extends.iter().zip(of(NodeKind::ExtendsClause)) {
                    self.typed_clause(clause, clause_node, Self::typed_type_or_void)?;
                }
                for (clause, clause_node) in permits.iter().zip(of(NodeKind::PermitsClause)) {
                    self.typed_clause(clause, clause_node, |visitor, name, _| {
                        visitor.builder.add(Op::Sync(name.first.token.start))?;
                        visitor.typed_names(
                            &name.first.token,
                            name.rest.iter().map(|(dot, part)| (dot, part)),
                        )
                    })?;
                }
                self.builder.add(CLOSE)?;
                for body_node in of(NodeKind::ClassBody) {
                    self.typed_class_body(body, body_node)?;
                }
                Ok(())
            }
            Form::Record {
                parameters,
                header,
                implements,
                body,
            } => {
                self.modifier_annotations(&typed.modifiers.modifiers, &children)?;
                self.type_name(typed, parameters)?;
                let indent = match implements {
                    Some(_) => PLUS_FOUR,
                    None => ZERO,
                };
                for (typed, type_parameters) in parameters.iter().zip(of(NodeKind::TypeParameters))
                {
                    self.typed_type_parameters(typed, type_parameters, indent.clone())?;
                }
                self.token(&header.open.token, ZERO, None)?;
                for header_node in
                    of(NodeKind::RecordHeader).filter(|_| header.components.is_some())
                {
                    self.builder.add(FILL)?;
                    self.typed_formals(&header.components, header_node)?;
                }
                self.token(&header.close.token, ZERO, None)?;
                for (clause, clause_node) in implements.iter().zip(of(NodeKind::ImplementsClause)) {
                    self.typed_clause(clause, clause_node, Self::typed_type_or_void)?;
                }
                self.builder.add(CLOSE)?;
                for body_node in of(NodeKind::ClassBody) {
                    self.typed_class_body(body, body_node)?;
                }
                Ok(())
            }
            Form::Enum { implements, body } => self.typed_enum(typed, implements, body, &children),
        }
    }

    fn typed_enum(
        &mut self,
        typed: &'a TypeDeclaration,
        implements: &'a Option<Clause<TypeOrVoid>>,
        body: &'a EnumBody,
        children: &[&'a Node],
    ) -> Result<(), Unformatted> {
        let of = |kind: NodeKind| {
            children
                .iter()
                .copied()
                .filter(move |child| child.kind == kind)
        };
        let entries: Vec<&'a Node> = of(NodeKind::EnumBody)
            .flat_map(|body| body.children.iter().filter_map(NODE))
            .collect();
        let constants: Vec<(&'a EnumConstant, &'a Node)> = body
            .items
            .iter()
            .filter_map(|item| match item {
                EnumItem::Constant(constant) => Some(constant),
                EnumItem::Member(_) | EnumItem::Separator(_) => None,
            })
            .zip(entries.iter().copied())
            .collect();
        let members: Vec<(BodyMember<'a>, &'a Node)> = body
            .items
            .iter()
            .filter_map(|item| match item {
                EnumItem::Member(member) => Some(BodyMember::from(member)),
                EnumItem::Constant(_) | EnumItem::Separator(_) => None,
            })
            .zip(entries.iter().copied().skip(constants.len()))
            .collect();
        let (commas, semicolons): (Vec<&'a Lexeme>, Vec<&'a Lexeme>) = body
            .items
            .iter()
            .filter_map(|item| match item {
                EnumItem::Separator(separator) => Some(separator),
                EnumItem::Constant(_) | EnumItem::Member(_) => None,
            })
            .partition(|separator| separator.token.kind == TokenKind::Punct(Punct::Comma));
        self.builder.add(OPEN_ZERO)?;
        self.modifier_annotations(&typed.modifiers.modifiers, children)?;
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.token(&typed.keyword.token, ZERO, None)?;
        self.builder.add(SPACE_BREAK)?;
        self.token(&typed.name.token, ZERO, None)?;
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        for (clause, clause_node) in implements.iter().zip(of(NodeKind::ImplementsClause)) {
            let types: Vec<&'a Node> = clause_node.children.iter().filter_map(NODE).collect();
            self.builder.add(OPEN_PLUS_FOUR)?;
            self.builder.add(SPACE_BREAK)?;
            self.builder.add(OPEN_PLUS_FOUR)?;
            self.token(&clause.keyword.token, ZERO, None)?;
            self.builder.add(SPACE_BREAK)?;
            self.builder.add(OPEN_ZERO)?;
            for ty in types.iter().take(1) {
                self.typed_type_or_void(&clause.first, ty)?;
            }
            for ((comma, typed), ty) in clause.rest.iter().zip(types.iter().skip(1)) {
                self.token(&comma.token, ZERO, None)?;
                self.builder.add(FILL_SPACE)?;
                self.typed_type_or_void(typed, ty)?;
            }
            self.builder.add(CLOSE)?;
            self.builder.add(CLOSE)?;
            self.builder.add(CLOSE)?;
        }
        self.builder.add(SPACE)?;
        self.token(&body.open.token, ZERO, Some(PLUS_TWO))?;
        match constants.is_empty() && members.is_empty() {
            true => {
                self.builder.add(OPEN_ZERO)?;
                self.builder.add(Op::BlankLine(BlankLine::No))?;
                self.token(&body.close.token, ZERO, None)?;
                self.builder.add(CLOSE)
            }
            false => {
                self.builder.add(OPEN_PLUS_TWO)?;
                self.builder.add(Op::BlankLine(BlankLine::No))?;
                self.builder.add(FORCED)?;
                self.builder.add(OPEN_ZERO)?;
                for (index, &(constant, constant_node)) in constants.iter().enumerate() {
                    if let Some(comma) = index.checked_sub(1).and_then(|i| commas.get(i)) {
                        self.token(&comma.token, ZERO, None)?;
                        self.builder.add(FORCED)?;
                        self.builder.add(Op::BlankLine(BlankLine::Preserve))?;
                    }
                    self.typed_enum_constant(constant, constant_node)?;
                }
                let trailing = match constants.len() {
                    0 => commas.first(),
                    count => commas.get(count - 1),
                };
                if let Some(comma) = trailing {
                    self.token(&comma.token, ZERO, None)?;
                    self.builder.add(FORCED)?;
                }
                self.builder.add(CLOSE)?;
                self.builder.add(CLOSE)?;
                for semicolon in semicolons.iter().take(1) {
                    self.builder.add(OPEN_PLUS_TWO)?;
                    self.builder.add(Op::Fence)?;
                    self.token(&semicolon.token, ZERO, None)?;
                    self.builder.add(FORCED)?;
                    self.builder.add(CLOSE)?;
                }
                self.builder.add(OPEN_ZERO)?;
                if !members.is_empty() {
                    self.typed_members(&members, |gets_blank| {
                        gets_blank.then_some(BlankLine::Yes)
                    })?;
                }
                self.builder.add(FORCED)?;
                self.builder.add(Op::BlankLine(BlankLine::No))?;
                self.token(&body.close.token, PLUS_TWO, None)?;
                self.builder.add(CLOSE)
            }
        }
    }

    fn typed_enum_constant(
        &mut self,
        constant: &'a EnumConstant,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        self.markdown_javadoc(annotated_start(&constant.annotations, &constant.name))?;
        let children: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
        for (annotation, annotation_node) in constant.annotations.iter().zip(
            children
                .iter()
                .take(1)
                .flat_map(|modifiers| modifiers.children.iter().filter_map(NODE)),
        ) {
            self.typed_annotation(annotation, annotation_node)?;
            self.builder.add(FORCED)?;
        }
        self.token(&constant.name.token, ZERO, None)?;
        for (call, arguments) in constant.arguments.iter().zip(
            children
                .iter()
                .copied()
                .filter(|child| child.kind == NodeKind::Arguments),
        ) {
            match &call.listed {
                None => {
                    self.token(&call.open.token, ZERO, None)?;
                    self.token(&call.close.token, ZERO, None)?;
                }
                Some(_) => {
                    let argued = Argued::Typed(call, arguments);
                    if constant.body.is_some() {
                        self.do_not_hug(&argued)?;
                    }
                    self.arguments(&argued, PLUS_FOUR, ZERO)?;
                }
            }
        }
        for (body, body_node) in constant.body.iter().zip(
            children
                .iter()
                .copied()
                .filter(|child| child.kind == NodeKind::ClassBody),
        ) {
            self.typed_class_body(body, body_node)?;
        }
        Ok(())
    }

    fn typed_type_parameters(
        &mut self,
        parameters: &'a TypeParameters,
        node: &'a Node,
        plus_indent: Indent,
    ) -> Result<(), Unformatted> {
        self.builder.add(Op::Open(plus_indent))?;
        self.builder.add(BREAK)?;
        self.builder.add(OPEN_ZERO)?;
        let listed = std::iter::once((None, &parameters.first)).chain(
            parameters
                .rest
                .iter()
                .map(|(comma, parameter)| (Some(comma), parameter)),
        );
        for ((comma, parameter), parameter_node) in
            listed.zip(node.children.iter().filter_map(NODE))
        {
            if let Some(comma) = comma {
                self.token(&comma.token, ZERO, None)?;
                self.builder.add(SPACE_BREAK)?;
            }
            self.builder.add(Op::Sync(
                annotated_start(&parameter.annotations, &parameter.name).start,
            ))?;
            let parts: Vec<&'a Node> = parameter_node.children.iter().filter_map(NODE).collect();
            self.builder.add(OPEN_ZERO)?;
            for (index, (annotation, annotation_node)) in parameter
                .annotations
                .iter()
                .zip(
                    parts
                        .iter()
                        .take(1)
                        .flat_map(|modifiers| modifiers.children.iter().filter_map(NODE)),
                )
                .enumerate()
            {
                if index > 0 {
                    self.builder.add(FILL_SPACE)?;
                }
                self.typed_annotation(annotation, annotation_node)?;
            }
            if !parameter.annotations.is_empty() {
                self.builder.add(FILL_SPACE)?;
            }
            self.token(&parameter.name.token, ZERO, None)?;
            for (bound, bound_node) in parameter.bound.iter().zip(parts.iter().skip(1)) {
                let types: Vec<&'a Node> = bound_node.children.iter().filter_map(NODE).collect();
                self.builder.add(SPACE)?;
                self.token(&bound.extends.token, ZERO, None)?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.builder.add(SPACE_BREAK)?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                for ty in types.iter().take(1) {
                    self.typed_type_or_void(&bound.first, ty)?;
                }
                for ((amp, typed), ty) in bound.rest.iter().zip(types.iter().skip(1)) {
                    self.builder.add(FILL_SPACE)?;
                    self.token(&amp.token, ZERO, None)?;
                    self.builder.add(SPACE)?;
                    self.typed_type_or_void(typed, ty)?;
                }
                self.builder.add(CLOSE)?;
                self.builder.add(CLOSE)?;
            }
            self.builder.add(CLOSE)?;
        }
        self.token(&parameters.close.token, ZERO, None)?;
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)
    }

    fn typed_clause<T, V>(
        &mut self,
        clause: &'a Clause<T>,
        node: &'a Node,
        visit: V,
    ) -> Result<(), Unformatted>
    where
        V: Fn(&mut Self, &'a T, &'a Node) -> Result<(), Unformatted>,
    {
        let types: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
        self.builder.add(FILL_SPACE)?;
        match clause.rest.is_empty() {
            true => self.builder.add(OPEN_ZERO)?,
            false => self.builder.add(OPEN_PLUS_FOUR)?,
        }
        self.token(&clause.keyword.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        for ty in types.iter().take(1) {
            visit(self, &clause.first, ty)?;
        }
        for ((comma, typed), ty) in clause.rest.iter().zip(types.iter().skip(1)) {
            self.token(&comma.token, ZERO, None)?;
            self.builder.add(SPACE_BREAK)?;
            visit(self, typed, ty)?;
        }
        self.builder.add(CLOSE)
    }

    fn modifier_annotations(
        &mut self,
        typed: &'a [Modifier],
        children: &[&'a Node],
    ) -> Result<(), Unformatted> {
        for modifiers in children.iter().take(1) {
            let annotations = self.typed_modifiers(typed, modifiers, Direction::Vertical, None)?;
            self.vertical_annotations(&annotations)?;
        }
        Ok(())
    }

    fn type_name(
        &mut self,
        typed: &'a TypeDeclaration,
        parameters: &'a Option<TypeParameters>,
    ) -> Result<(), Unformatted> {
        self.token(&typed.keyword.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        self.token(&typed.name.token, ZERO, None)?;
        if let Some(parameters) = parameters {
            self.token(&parameters.open.token, ZERO, None)?;
        }
        self.builder.add(OPEN_PLUS_FOUR)
    }

    pub(super) fn typed_class_body(
        &mut self,
        body: &'a ClassBody,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        let members: Vec<(BodyMember<'a>, &'a Node)> = body
            .members
            .iter()
            .map(BodyMember::from)
            .zip(node.children.iter().filter_map(NODE))
            .collect();
        self.builder.add(SPACE)?;
        self.token(&body.open.token, ZERO, Some(PLUS_TWO))?;
        match members.is_empty() {
            true => {
                self.builder.add(Op::BlankLine(BlankLine::No))?;
                self.builder.add(OPEN_ZERO)?;
            }
            false => {
                self.builder.add(OPEN_ZERO)?;
                self.typed_members(&members, |_| Some(BlankLine::Preserve))?;
                self.builder.add(Op::BlankLine(BlankLine::No))?;
            }
        }
        self.token(&body.close.token, PLUS_TWO, None)?;
        self.builder.add(CLOSE)
    }

    fn member_blank_line(
        &mut self,
        field: bool,
        last: Option<bool>,
        first_blank_line: fn(bool) -> Option<BlankLine>,
    ) -> Result<bool, Unformatted> {
        self.builder.add(FORCED)?;
        let javadoc = self
            .builder
            .input
            .tokens
            .get(self.builder.next)
            .is_some_and(|token| {
                token
                    .before
                    .iter()
                    .any(|tok| tok.text.starts_with("/**") || tok.text.starts_with("///"))
            });
        let gets_blank = !field || javadoc;
        let blank_line = match last {
            None => first_blank_line(gets_blank),
            Some(last_got_blank) => (gets_blank || last_got_blank).then_some(BlankLine::Yes),
        };
        if let Some(blank_line) = blank_line {
            self.builder.add(Op::BlankLine(blank_line))?;
        }
        Ok(gets_blank)
    }

    fn typed_members(
        &mut self,
        members: &[(BodyMember<'a>, &'a Node)],
        first_blank_line: fn(bool) -> Option<BlankLine>,
    ) -> Result<(), Unformatted> {
        self.builder.add(OPEN_PLUS_TWO)?;
        members
            .iter()
            .try_fold(None, |last, &(member, node)| match member {
                BodyMember::Empty(semicolon) => {
                    self.builder.add(FORCED)?;
                    self.token(&semicolon.token, ZERO, None)?;
                    Ok::<_, Unformatted>(last)
                }
                BodyMember::Type(declaration) => {
                    let gets_blank = self.member_blank_line(false, last, first_blank_line)?;
                    self.type_declaration(declaration, node)?;
                    Ok(Some(gets_blank))
                }
                BodyMember::Field(field) => {
                    let gets_blank = self.member_blank_line(true, last, first_blank_line)?;
                    self.typed_field(field, node)?;
                    Ok(Some(gets_blank))
                }
                BodyMember::Method(method, appended) => {
                    let gets_blank = self.member_blank_line(false, last, first_blank_line)?;
                    self.typed_method(method, appended, node)?;
                    Ok(Some(gets_blank))
                }
                BodyMember::Initializer(static_, block) => {
                    let gets_blank = self.member_blank_line(false, last, first_blank_line)?;
                    self.builder
                        .add(Op::Sync(initializer_start(static_, block).start))?;
                    if let Some(keyword) = static_ {
                        self.token(&keyword.token, ZERO, None)?;
                        self.builder.add(SPACE)?;
                    }
                    self.builder.add(OPEN_ZERO)?;
                    self.builder.add(OPEN_PLUS_TWO)?;
                    self.token(&block.open.token, ZERO, Some(PLUS_TWO))?;
                    self.builder.add(Op::BlankLine(BlankLine::No))?;
                    for body in node
                        .children
                        .iter()
                        .filter_map(NODE)
                        .filter(|child| child.kind == NodeKind::Block)
                    {
                        self.typed_statements(
                            &block.statements,
                            body.children.iter().filter_map(NODE),
                        )?;
                    }
                    self.builder.add(CLOSE)?;
                    self.builder.add(FORCED)?;
                    self.builder.add(CLOSE)?;
                    self.builder.add(Op::BlankLine(BlankLine::No))?;
                    self.token(&block.close.token, PLUS_TWO, None)?;
                    Ok(Some(gets_blank))
                }
                BodyMember::Compact(modifiers, parameters, name, block) => {
                    let gets_blank = self.member_blank_line(false, last, first_blank_line)?;
                    let start = headed_start(modifiers, parameters, &name.token);
                    self.builder.add(Op::Sync(start.start))?;
                    self.markdown_javadoc(start)?;
                    self.typed_compact(modifiers, parameters, block, node)?;
                    Ok(Some(gets_blank))
                }
            })?;
        self.builder.add(FORCED)?;
        self.builder.add(CLOSE)?;
        self.builder.add(FORCED)
    }

    fn module_declaration(&mut self, module: &'a Module) -> Result<(), Unformatted> {
        if let Some(open) = &module.open {
            self.token(&open.token, ZERO, None)?;
            self.builder.add(SPACE)?;
        }
        self.token(&module.keyword.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        let body = &module.body;
        self.typed_names(
            &body.name.first.token,
            body.name.rest.iter().map(|(dot, part)| (dot, part)),
        )?;
        self.builder.add(SPACE)?;
        if body.directives.is_empty() {
            self.token(&body.left.token, ZERO, Some(PLUS_TWO))?;
            self.builder.add(Op::BlankLine(BlankLine::No))?;
            return self.token(&body.right.token, PLUS_TWO, None);
        }
        self.builder.add(OPEN_PLUS_TWO)?;
        self.token(&body.left.token, ZERO, None)?;
        self.builder.add(FORCED)?;
        body.directives
            .iter()
            .try_fold(None, |previous, directive| {
                self.directive(directive, previous).map(Some)
            })?;
        self.builder.add(CLOSE)?;
        self.builder.add(FORCED)?;
        self.token(&body.right.token, ZERO, None)
    }

    fn directive(
        &mut self,
        directive: &'a Directive,
        previous: Option<&'a str>,
    ) -> Result<&'a str, Unformatted> {
        type Listed<'l> = Option<(&'l Lexeme, &'l QualifiedName, &'l [(Lexeme, QualifiedName)])>;
        let (word, modifiers, name, listed, semicolon): (_, &'a [Lexeme], _, Listed<'a>, _) =
            match directive {
                Directive::Requires {
                    word,
                    modifiers,
                    name,
                    semicolon,
                } => (word, modifiers, name, None, semicolon),
                Directive::Exports {
                    word,
                    name,
                    targets,
                    semicolon,
                } => (
                    word,
                    &[],
                    name,
                    targets
                        .as_ref()
                        .map(|targets| (&targets.to, &targets.first, targets.rest.as_slice())),
                    semicolon,
                ),
                Directive::Provides {
                    word,
                    name,
                    with,
                    first,
                    rest,
                    semicolon,
                } => (word, &[], name, Some((with, first, rest)), semicolon),
                Directive::Uses {
                    word,
                    name,
                    semicolon,
                } => (word, &[], name, None, semicolon),
            };
        let source: &'a str = self.source;
        let kind = &source[word.token.start..word.token.end];
        let blank = match previous {
            Some(previous) if previous != kind => BlankLine::Yes,
            Some(_) | None => BlankLine::No,
        };
        self.builder.add(Op::BlankLine(blank))?;
        self.builder.add(FORCED)?;
        self.token(&word.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        for modifier in modifiers {
            self.token(&modifier.token, ZERO, None)?;
            self.builder.add(SPACE)?;
        }
        self.typed_names(
            &name.first.token,
            name.rest.iter().map(|(dot, part)| (dot, part)),
        )?;
        let Some((separator, first, rest)) = listed else {
            self.token(&semicolon.token, ZERO, None)?;
            return Ok(kind);
        };
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.builder.add(SPACE)?;
        self.token(&separator.token, ZERO, None)?;
        self.builder.add(FORCED)?;
        self.typed_names(
            &first.first.token,
            first.rest.iter().map(|(dot, part)| (dot, part)),
        )?;
        for (comma, name) in rest {
            self.token(&comma.token, ZERO, None)?;
            self.builder.add(FORCED)?;
            self.typed_names(
                &name.first.token,
                name.rest.iter().map(|(dot, part)| (dot, part)),
            )?;
        }
        self.token(&semicolon.token, ZERO, None)?;
        self.builder.add(CLOSE)?;
        Ok(kind)
    }

    fn typed_formals<P>(
        &mut self,
        parameters: &'a Option<(P, Vec<(Lexeme, P)>)>,
        node: &'a Node,
    ) -> Result<(), Unformatted>
    where
        &'a P: Into<Formal<'a>>,
    {
        self.builder.add(OPEN_ZERO)?;
        let listed = parameters.iter().flat_map(|(first, rest)| {
            std::iter::once(first)
                .chain(rest.iter().map(|(_, parameter)| parameter))
                .zip(
                    rest.iter()
                        .map(|(comma, _)| Some(comma))
                        .chain(std::iter::once(None)),
                )
        });
        for (index, ((parameter, comma), parameter_node)) in listed
            .zip(node.children.iter().filter_map(NODE))
            .enumerate()
        {
            if index > 0 {
                self.builder.add(SPACE_BREAK)?;
            }
            let formal: Formal<'a> = parameter.into();
            if let Named::Name { start, .. } = formal.named {
                self.builder.add(Op::Sync(start.start))?;
            }
            self.typed_parameter(formal, parameter_node, comma)?;
        }
        self.builder.add(CLOSE)
    }

    fn typed_parameter(
        &mut self,
        formal: Formal<'a>,
        node: &'a Node,
        comma: Option<&'a Lexeme>,
    ) -> Result<(), Unformatted> {
        let nodes: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
        let ty = formal.ty;
        for (modifiers, ty_node) in nodes
            .iter()
            .copied()
            .zip(nodes.iter().copied().skip(1))
            .take(1)
        {
            let type_break = self.builder.tag();
            let annotation_break = self.builder.tag();
            match self
                .split_modifiers(formal.modifiers)
                .0
                .iter()
                .filter(|modifier| matches!(modifier, Modifier::Annotation(_)))
                .count()
            {
                0 => self.builder.add(OPEN_ZERO)?,
                _ => self.builder.add(OPEN_PLUS_FOUR)?,
            }
            let annotations = self.typed_modifiers(
                formal.modifiers,
                modifiers,
                Direction::Horizontal,
                Some(annotation_break),
            )?;
            self.builder.add(OPEN_PLUS_FOUR)?;
            self.builder.add(OPEN_ZERO)?;
            self.builder.add(OPEN_ZERO)?;
            self.inline_annotations(&annotations)?;
            if !annotations.is_empty() {
                self.builder.add(FILL_SPACE)?;
            }
            let (varargs, name) = match formal.named {
                Named::Name { varargs, name, .. } => (varargs, name),
                Named::Receiver(_, this) => (None, this),
            };
            let varargs = match (ty, formal.named) {
                (
                    DeclaredType::Selected(
                        DeclaredHead::Type(Type {
                            base:
                                Base {
                                    kind:
                                        BaseKind::Class(ClassType {
                                            name:
                                                TypeName {
                                                    lexeme: var,
                                                    kind: NameKind::Var,
                                                },
                                            ..
                                        }),
                                    ..
                                },
                            ..
                        })
                        | DeclaredHead::Tested {
                            ty:
                                Type {
                                    base:
                                        Base {
                                            kind:
                                                BaseKind::Class(ClassType {
                                                    name:
                                                        TypeName {
                                                            lexeme: var,
                                                            kind: NameKind::Var,
                                                        },
                                                    ..
                                                }),
                                            ..
                                        },
                                    ..
                                },
                            ..
                        },
                    ),
                    _,
                ) if &self.source[name.token.start..name.token.end] != "var" => {
                    self.token(&var.token, ZERO, None)?;
                    self.builder.add(OPEN_PLUS_FOUR)?;
                    None
                }
                (DeclaredType::Selected(DeclaredHead::Type(ty)), _) => {
                    for base in ty_node
                        .children
                        .iter()
                        .filter_map(NODE)
                        .take(1)
                        .filter(|_| !ty.dimensions.is_empty())
                        .chain(std::iter::once(ty_node).filter(|_| ty.dimensions.is_empty()))
                    {
                        self.typed_base(&ty.base, base)?;
                    }
                    self.builder.add(OPEN_PLUS_FOUR)?;
                    self.typed_dimensions(&ty.dimensions, ty_node)?;
                    varargs
                }
                (ty, _) => {
                    self.typed_type_or_void(ty, ty_node)?;
                    self.builder.add(OPEN_PLUS_FOUR)?;
                    varargs
                }
            };
            if let Some((annotations, ellipsis)) = varargs {
                match annotations.is_empty() {
                    true => self.builder.add(FILL)?,
                    false => {
                        self.builder.add(FILL_SPACE)?;
                        for (index, (annotation, annotation_node)) in annotations
                            .iter()
                            .zip(
                                nodes
                                    .iter()
                                    .skip(2)
                                    .filter(|child| child.kind == NodeKind::Annotation),
                            )
                            .enumerate()
                        {
                            if index > 0 {
                                self.builder.add(FILL_SPACE)?;
                            }
                            self.typed_annotation(annotation, annotation_node)?;
                        }
                        self.builder.add(FILL_SPACE)?;
                    }
                }
                self.token(&ellipsis.token, ZERO, None)?;
            }
            self.builder.add(CLOSE)?;
            self.builder.add(CLOSE)?;
            self.builder.add(Op::Break {
                mode: BreakMode::Fill,
                flat: " ",
                plus_indent: ZERO,
                tag: Some(type_break),
            })?;
            self.builder.add(Op::Open(Indent::If(
                type_break,
                Box::new(PLUS_FOUR),
                Box::new(ZERO),
            )))?;
            match formal.named {
                Named::Name {
                    name, dimensions, ..
                } => {
                    self.token(&name.token, ZERO, None)?;
                    self.typed_dimensions(dimensions, node)?;
                }
                Named::Receiver(qualifier, this) => {
                    self.builder.add(Op::Sync(
                        qualifier.map_or(this, |(name, _)| name).token.start,
                    ))?;
                    if let Some((name, dot)) = qualifier {
                        self.token(&name.token, ZERO, None)?;
                        self.token(&dot.token, ZERO, None)?;
                    }
                    self.token(&this.token, ZERO, None)?;
                }
            }
            self.builder.add(CLOSE)?;
            self.builder.add(CLOSE)?;
            if let Some(comma) = comma {
                self.token(&comma.token, ZERO, None)?;
            }
            self.builder.add(CLOSE)?;
            self.builder.add(CLOSE)?;
        }
        Ok(())
    }

    fn typed_field(&mut self, field: &'a Field, node: &'a Node) -> Result<(), Unformatted> {
        let nodes: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
        let declarators = std::iter::once((None, &field.declarators.first)).chain(
            field
                .declarators
                .rest
                .iter()
                .map(|(comma, declarator)| (Some(comma), declarator)),
        );
        let fragments: Vec<(Option<&'a Lexeme>, &'a TypedDeclarator, &'a Node)> = declarators
            .zip(nodes.iter().copied().skip(2))
            .map(|((comma, declarator), fragment)| (comma, declarator, fragment))
            .collect();
        if field.declarators.rest.is_empty() {
            self.markdown_javadoc(headed_start(
                &field.modifiers.modifiers,
                None,
                base_start(&field.ty.base),
            ))?;
        }
        for (modifiers, ty) in nodes
            .iter()
            .copied()
            .zip(nodes.iter().copied().skip(1))
            .take(1)
        {
            let direction = field_annotation_direction(&field.modifiers.modifiers);
            match fragments.as_slice() {
                [(_, declarator, fragment)] => {
                    let type_break = self.builder.tag();
                    let annotation_break = self.builder.tag();
                    let blank_line = BlankLine::Conditional(vec![annotation_break]);
                    self.builder.add(Op::BlankLine(blank_line.clone()))?;
                    self.builder.add(OPEN_ZERO)?;
                    let annotations = self.typed_modifiers(
                        &field.modifiers.modifiers,
                        modifiers,
                        direction,
                        Some(annotation_break),
                    )?;
                    self.builder.add(OPEN_PLUS_FOUR)?;
                    self.builder.add(OPEN_ZERO)?;
                    self.builder.add(OPEN_ZERO)?;
                    self.inline_annotations(&annotations)?;
                    if !annotations.is_empty() {
                        self.builder.add(FILL_SPACE)?;
                    }
                    match &field.ty {
                        Type {
                            base:
                                Base {
                                    kind:
                                        BaseKind::Class(ClassType {
                                            name:
                                                TypeName {
                                                    lexeme,
                                                    kind: NameKind::Var,
                                                },
                                            ..
                                        }),
                                    ..
                                },
                            ..
                        } if &self.source
                            [declarator.name.token.start..declarator.name.token.end]
                            != "var" =>
                        {
                            self.token(&lexeme.token, ZERO, None)?;
                        }
                        field_ty => self.field_type(field_ty, ty)?,
                    }
                    self.builder.add(CLOSE)?;
                    self.builder.add(Op::Break {
                        mode: BreakMode::Fill,
                        flat: " ",
                        plus_indent: ZERO,
                        tag: Some(type_break),
                    })?;
                    self.builder.add(Op::Open(Indent::If(
                        type_break,
                        Box::new(PLUS_FOUR),
                        Box::new(ZERO),
                    )))?;
                    self.token(&declarator.name.token, ZERO, None)?;
                    self.typed_dimensions(&declarator.dimensions, fragment)?;
                    self.builder.add(CLOSE)?;
                    self.builder.add(CLOSE)?;
                    for ((equals, value), value_node) in declarator.initializer.iter().zip(
                        fragment
                            .children
                            .iter()
                            .filter_map(NODE)
                            .filter(|child| child.kind != NodeKind::Dimension),
                    ) {
                        self.builder.add(SPACE)?;
                        self.token(&equals.token, ZERO, None)?;
                        match value {
                            Initializer::Array(array) => {
                                self.builder.add(Op::Open(MINUS_FOUR))?;
                                self.builder.add(SPACE)?;
                                self.typed_array_initializer(array, value_node, None)?;
                            }
                            Initializer::Expression(expression) => {
                                self.builder.add(Op::Open(Indent::If(
                                    type_break,
                                    Box::new(PLUS_FOUR),
                                    Box::new(ZERO),
                                )))?;
                                self.builder.add(FILL_SPACE)?;
                                self.typed_expression(expression, value_node)?;
                            }
                        }
                        self.builder.add(CLOSE)?;
                    }
                    self.token(&field.semicolon.token, ZERO, None)?;
                    self.builder.add(CLOSE)?;
                    self.builder.add(CLOSE)?;
                    self.builder.add(Op::BlankLine(blank_line))?;
                }
                _ => {
                    self.builder.add(OPEN_ZERO)?;
                    let annotations = self.typed_modifiers(
                        &field.modifiers.modifiers,
                        modifiers,
                        direction,
                        None,
                    )?;
                    self.inline_annotations(&annotations)?;
                    if !annotations.is_empty() {
                        self.builder.add(FILL_SPACE)?;
                    }
                    self.builder.add(OPEN_PLUS_FOUR)?;
                    self.builder.add(OPEN_ZERO)?;
                    self.field_type(&field.ty, ty)?;
                    for (index, &(comma, declarator, fragment)) in fragments.iter().enumerate() {
                        if let Some(comma) = comma {
                            self.token(&comma.token, ZERO, None)?;
                        }
                        self.builder.add(SPACE_BREAK)?;
                        self.builder.add(OPEN_ZERO)?;
                        self.token(&declarator.name.token, ZERO, None)?;
                        self.typed_dimensions(&declarator.dimensions, fragment)?;
                        for ((equals, initializer), value) in declarator.initializer.iter().zip(
                            fragment
                                .children
                                .iter()
                                .filter_map(NODE)
                                .filter(|child| child.kind != NodeKind::Dimension),
                        ) {
                            self.builder.add(SPACE)?;
                            self.token(&equals.token, ZERO, None)?;
                            self.builder.add(OPEN_PLUS_FOUR)?;
                            self.builder.add(SPACE_BREAK)?;
                            match initializer {
                                Initializer::Array(array) => {
                                    self.typed_array_initializer(array, value, None)?;
                                }
                                Initializer::Expression(expression) => {
                                    self.typed_expression(expression, value)?;
                                }
                            }
                            self.builder.add(CLOSE)?;
                        }
                        self.builder.add(CLOSE)?;
                        if index == 0 {
                            self.builder.add(CLOSE)?;
                        }
                    }
                    self.builder.add(CLOSE)?;
                    self.token(&field.semicolon.token, ZERO, None)?;
                    self.builder.add(CLOSE)?;
                }
            }
        }
        Ok(())
    }

    fn field_type(&mut self, ty: &'a Type, node: &'a Node) -> Result<(), Unformatted> {
        match ty.dimensions.is_empty() {
            true => self.typed_base(&ty.base, node)?,
            false => {
                for base in node.children.iter().filter_map(NODE).take(1) {
                    self.typed_base(&ty.base, base)?;
                }
            }
        }
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.typed_dimensions(&ty.dimensions, node)?;
        self.builder.add(CLOSE)
    }

    pub(super) fn typed_dimensions(
        &mut self,
        dimensions: impl IntoIterator<Item = &'a Dimension>,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        let dimension_nodes = node
            .children
            .iter()
            .filter_map(NODE)
            .filter(|child| child.kind == NodeKind::Dimension);
        self.dimension_tokens(
            FILL,
            dimensions
                .into_iter()
                .zip(dimension_nodes)
                .filter(|(dimension, _)| !dimension.annotations.is_empty()),
        )
    }

    fn dimension_tokens(
        &mut self,
        bracket_break: Op<'static>,
        mut annotated: impl Iterator<Item = (&'a Dimension, &'a Node)>,
    ) -> Result<(), Unformatted> {
        let input = self.builder.input;
        match input
            .tokens
            .get(self.builder.next)
            .map(|next| next.tok.text.as_str())
        {
            Some("@") => match annotated.next() {
                Some((dimension, dimension_node)) => {
                    self.builder.add(FILL_SPACE)?;
                    for (index, (annotation, annotation_node)) in dimension
                        .annotations
                        .iter()
                        .zip(
                            dimension_node
                                .children
                                .iter()
                                .filter_map(NODE)
                                .filter(|child| child.kind == NodeKind::Annotation),
                        )
                        .enumerate()
                    {
                        if index > 0 {
                            self.builder.add(FILL_SPACE)?;
                        }
                        self.typed_annotation(annotation, annotation_node)?;
                    }
                    self.dimension_tokens(FILL_SPACE, annotated)
                }
                None => Ok(()),
            },
            Some("[") => {
                self.builder.add(bracket_break)?;
                for bracket in ["[", "]"] {
                    self.builder.add(Op::Token {
                        text: bracket,
                        comments_indent: ZERO,
                        trailing: None,
                    })?;
                }
                self.dimension_tokens(FILL, annotated)
            }
            _ => Ok(()),
        }
    }

    pub(super) fn bracket_annotations(
        &mut self,
        annotations: &'a [Annotation],
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        match annotations.is_empty() {
            true => self.builder.add(FILL),
            false => {
                self.builder.add(FILL_SPACE)?;
                for (index, (annotation, annotation_node)) in annotations
                    .iter()
                    .zip(
                        node.children
                            .iter()
                            .filter_map(NODE)
                            .filter(|child| child.kind == NodeKind::Annotation),
                    )
                    .enumerate()
                {
                    if index > 0 {
                        self.builder.add(FILL_SPACE)?;
                    }
                    self.typed_annotation(annotation, annotation_node)?;
                }
                self.builder.add(FILL_SPACE)
            }
        }
    }

    fn typed_statements(
        &mut self,
        statements: &'a [BlockStatement],
        nodes: impl Iterator<Item = &'a Node>,
    ) -> Result<(), Unformatted> {
        for (index, (statement, node)) in statements.iter().zip(nodes).enumerate() {
            self.builder.add(FORCED)?;
            if index > 0 {
                self.builder.add(Op::BlankLine(BlankLine::Preserve))?;
            }
            match statement {
                BlockStatement::Read(Statement::Class { declaration, .. }) => {
                    for inner in node.children.iter().filter_map(NODE) {
                        self.type_declaration(declaration, inner)?;
                    }
                }
                BlockStatement::Read(Statement::Executable(executable)) => {
                    self.typed_executable(executable, node)?;
                }
                BlockStatement::Read(Statement::Variable {
                    variable,
                    semicolon,
                    ..
                }) => {
                    let annotations: Vec<&'a Node> = node
                        .children
                        .iter()
                        .filter_map(NODE)
                        .take(1)
                        .flat_map(|modifiers| modifiers.children.iter().filter_map(NODE))
                        .collect();
                    let parameterless = annotations
                        .iter()
                        .filter(|annotation| {
                            !annotation
                                .children
                                .iter()
                                .filter_map(NODE)
                                .any(|arguments| {
                                    arguments.kind == NodeKind::AnnotationArguments
                                        && arguments
                                            .children
                                            .iter()
                                            .any(|value| matches!(value, Element::Node(_)))
                                })
                        })
                        .count();
                    let direction = match parameterless <= 1 && parameterless == annotations.len() {
                        true => Direction::Horizontal,
                        false => Direction::Vertical,
                    };
                    self.typed_variables(direction, variable, node, semicolon)?;
                }
                BlockStatement::Simple(simple) => self.typed_simple(simple, node)?,
            }
        }
        Ok(())
    }

    fn typed_simple(&mut self, simple: &'a Simple, node: &'a Node) -> Result<(), Unformatted> {
        let parts: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
        let start = match simple {
            Simple::Block(block) => &block.open,
            Simple::If(statement) => &statement.keyword,
            Simple::Do(statement) => &statement.keyword,
            Simple::For(statement) => &statement.keyword,
            Simple::ForEach(statement) => &statement.keyword,
            Simple::Try(statement) => &statement.keyword,
            Simple::Throw(thrown) => &thrown.keyword,
            Simple::Switch(switch) => &switch.keyword,
            Simple::Yield(yielded) => &yielded.keyword,
            Simple::While { keyword, .. }
            | Simple::Synchronized { keyword, .. }
            | Simple::Return { keyword, .. }
            | Simple::Break { keyword, .. }
            | Simple::Continue { keyword, .. }
            | Simple::Assert { keyword, .. } => keyword,
            Simple::Empty(semicolon) => semicolon,
        };
        self.builder.add(Op::Sync(start.token.start))?;
        match simple {
            Simple::Block(block) => {
                self.typed_block(block, node, Collapse::Never, BlankLine::No, BlankLine::No)
            }
            Simple::Synchronized {
                keyword,
                lock,
                body,
                ..
            } => {
                self.token(&keyword.token, ZERO, None)?;
                self.builder.add(SPACE)?;
                self.token(&lock.open.token, ZERO, None)?;
                self.builder.add(Op::Header(HeaderMark::Start))?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.builder.add(BREAK)?;
                for inner in parts
                    .iter()
                    .take(1)
                    .flat_map(|condition| condition.children.iter().filter_map(NODE))
                {
                    self.typed_expression(&lock.expression, inner)?;
                }
                self.builder.add(CLOSE)?;
                self.builder.add(Op::Header(HeaderMark::End))?;
                self.token(&lock.close.token, ZERO, None)?;
                self.builder.add(SPACE)?;
                for block in parts.iter().skip(1) {
                    self.builder.add(Op::Sync(body.open.token.start))?;
                    self.typed_block(body, block, Collapse::Never, BlankLine::No, BlankLine::No)?;
                }
                Ok(())
            }
            Simple::Return {
                keyword,
                value,
                semicolon,
            } => {
                self.token(&keyword.token, ZERO, None)?;
                for (value, value_node) in value.iter().zip(&parts) {
                    self.builder.add(SPACE)?;
                    self.typed_expression(value, value_node)?;
                }
                self.token(&semicolon.token, ZERO, None)
            }
            Simple::Throw(thrown) => {
                self.token(&thrown.keyword.token, ZERO, None)?;
                self.builder.add(SPACE)?;
                for value in parts.iter().take(1) {
                    self.typed_expression(&thrown.value, value)?;
                }
                self.token(&thrown.semicolon.token, ZERO, None)
            }
            Simple::Break {
                keyword,
                label,
                semicolon,
            } => {
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.token(&keyword.token, ZERO, None)?;
                if let Some(label) = label {
                    self.builder.add(SPACE_BREAK)?;
                    self.token(&label.token, ZERO, None)?;
                }
                self.builder.add(CLOSE)?;
                self.token(&semicolon.token, ZERO, None)
            }
            Simple::Continue {
                keyword,
                label,
                semicolon,
            } => {
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.token(&keyword.token, ZERO, None)?;
                if let Some(label) = label {
                    self.builder.add(SPACE_BREAK)?;
                    self.token(&label.token, ZERO, None)?;
                }
                self.token(&semicolon.token, ZERO, None)?;
                self.builder.add(CLOSE)
            }
            Simple::Assert {
                keyword,
                condition,
                message,
                semicolon,
            } => {
                self.builder.add(OPEN_ZERO)?;
                self.token(&keyword.token, ZERO, None)?;
                self.builder.add(SPACE)?;
                match message {
                    Some(_) => self.builder.add(OPEN_PLUS_FOUR)?,
                    None => self.builder.add(OPEN_ZERO)?,
                }
                self.builder.add(Op::Fence)?;
                for condition_node in parts.iter().take(1) {
                    self.typed_expression(condition, condition_node)?;
                }
                for ((colon, detail), detail_node) in message.iter().zip(parts.iter().skip(1)) {
                    self.builder.add(SPACE_BREAK)?;
                    self.token(&colon.token, ZERO, None)?;
                    self.builder.add(SPACE)?;
                    self.typed_expression(detail, detail_node)?;
                }
                self.builder.add(CLOSE)?;
                self.builder.add(CLOSE)?;
                self.token(&semicolon.token, ZERO, None)
            }
            Simple::If(typed) => {
                let (chained, last) = Self::typed_clauses(typed, node);
                let count = 1 + chained.len();
                let collapse = match count == 1 && last.is_none() {
                    true => Collapse::Empty,
                    false => Collapse::Never,
                };
                let trailing = |position: usize| match position + 1 < count || last.is_some() {
                    true => BlankLine::Preserve,
                    false => BlankLine::No,
                };
                let separator = |previous: &If| match &previous.then {
                    EmbeddedStatement::Simple(then)
                        if matches!(then.as_ref(), Simple::Block(_)) =>
                    {
                        SPACE
                    }
                    EmbeddedStatement::Simple(_) | EmbeddedStatement::Executable(_) => FORCED,
                };
                self.builder.add(OPEN_ZERO)?;
                let previous = std::iter::once(typed.as_ref())
                    .chain(chained.iter().map(|(_, clause, _)| *clause));
                let clauses = std::iter::once((None, typed.as_ref(), node)).chain(
                    chained
                        .iter()
                        .zip(previous)
                        .map(|(&(word, clause, clause_node), previous)| {
                            (Some((word, previous)), clause, clause_node)
                        }),
                );
                for (position, (before, clause, clause_node)) in clauses.enumerate() {
                    if let Some((word, previous)) = before {
                        self.builder.add(separator(previous))?;
                        self.token(&word.token, ZERO, None)?;
                        self.builder.add(SPACE)?;
                    }
                    let parts: Vec<&'a Node> =
                        clause_node.children.iter().filter_map(NODE).collect();
                    self.token(&clause.keyword.token, ZERO, None)?;
                    self.builder.add(SPACE)?;
                    self.token(&clause.condition.open.token, ZERO, None)?;
                    self.builder.add(Op::Header(HeaderMark::Start))?;
                    for inner in parts
                        .iter()
                        .take(1)
                        .flat_map(|condition| condition.children.iter().filter_map(NODE))
                    {
                        self.typed_expression(&clause.condition.expression, inner)?;
                    }
                    self.builder.add(Op::Header(HeaderMark::End))?;
                    self.token(&clause.condition.close.token, ZERO, None)?;
                    for then in parts.iter().skip(1).take(1) {
                        self.typed_embedded(&clause.then, then, collapse, trailing(position))?;
                    }
                }
                if let Some((word, otherwise, otherwise_node)) = last {
                    let previous = chained
                        .last()
                        .map_or(typed.as_ref(), |(_, clause, _)| *clause);
                    self.builder.add(separator(previous))?;
                    self.token(&word.token, ZERO, None)?;
                    self.typed_embedded(otherwise, otherwise_node, Collapse::Never, BlankLine::No)?;
                }
                self.builder.add(CLOSE)
            }
            Simple::While {
                keyword,
                condition,
                body,
            } => {
                self.token(&keyword.token, ZERO, None)?;
                self.builder.add(SPACE)?;
                self.token(&condition.open.token, ZERO, None)?;
                self.builder.add(Op::Header(HeaderMark::Start))?;
                for inner in parts
                    .iter()
                    .take(1)
                    .flat_map(|condition| condition.children.iter().filter_map(NODE))
                {
                    self.typed_expression(&condition.expression, inner)?;
                }
                self.builder.add(Op::Header(HeaderMark::End))?;
                self.token(&condition.close.token, ZERO, None)?;
                for body_node in parts.iter().skip(1) {
                    self.typed_embedded(body, body_node, Collapse::Empty, BlankLine::No)?;
                }
                Ok(())
            }
            Simple::Do(typed) => {
                self.token(&typed.keyword.token, ZERO, None)?;
                for body in parts.iter().take(1) {
                    self.typed_embedded(&typed.body, body, Collapse::Empty, BlankLine::Preserve)?;
                }
                match &typed.body {
                    EmbeddedStatement::Simple(body)
                        if matches!(body.as_ref(), Simple::Block(_)) =>
                    {
                        self.builder.add(SPACE)?;
                    }
                    EmbeddedStatement::Simple(_) | EmbeddedStatement::Executable(_) => {
                        self.builder.add(SPACE_BREAK)?;
                    }
                }
                self.token(&typed.until.token, ZERO, None)?;
                self.builder.add(SPACE)?;
                self.token(&typed.condition.open.token, ZERO, None)?;
                for inner in parts
                    .iter()
                    .skip(1)
                    .flat_map(|condition| condition.children.iter().filter_map(NODE))
                {
                    self.typed_expression(&typed.condition.expression, inner)?;
                }
                self.token(&typed.condition.close.token, ZERO, None)?;
                self.token(&typed.semicolon.token, ZERO, None)
            }
            Simple::For(typed) => {
                let conditioned = typed.condition.iter().count();
                let init = parts.iter().take(1);
                let condition = parts.iter().skip(1).take(conditioned);
                let update = parts.iter().skip(1 + conditioned).take(1);
                let body = parts.iter().skip(2 + conditioned).take(1);
                self.token(&typed.keyword.token, ZERO, None)?;
                self.builder.add(SPACE)?;
                self.token(&typed.open.token, ZERO, None)?;
                self.builder.add(Op::Header(HeaderMark::Start))?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.builder.add(Op::Fence)?;
                match &typed.init {
                    ForInit::Expressions(expressions) if !expressions.rest.is_empty() => {
                        self.builder.add(OPEN_PLUS_FOUR)?;
                    }
                    ForInit::Empty | ForInit::Variable(_) | ForInit::Expressions(_) => {
                        self.builder.add(OPEN_ZERO)?;
                    }
                }
                for init in init {
                    match &typed.init {
                        ForInit::Empty => self.token(&typed.first.token, ZERO, None)?,
                        ForInit::Variable(variable) => {
                            for variable_node in init.children.iter().filter_map(NODE) {
                                self.typed_variables(
                                    Direction::Horizontal,
                                    variable,
                                    variable_node,
                                    &typed.first,
                                )?;
                            }
                        }
                        ForInit::Expressions(expressions) => {
                            self.builder.add(OPEN_ZERO)?;
                            self.typed_expressions(expressions, init, SPACE_BREAK)?;
                            self.token(&typed.first.token, ZERO, None)?;
                            self.builder.add(CLOSE)?;
                        }
                    }
                }
                self.builder.add(CLOSE)?;
                self.builder.add(SPACE_BREAK)?;
                for (typed_condition, condition) in typed.condition.iter().zip(condition) {
                    self.typed_expression(typed_condition, condition)?;
                }
                self.token(&typed.second.token, ZERO, None)?;
                for update in update {
                    match &typed.update {
                        ForUpdate::Empty => self.builder.add(SPACE)?,
                        ForUpdate::Expressions(expressions) => {
                            self.builder.add(SPACE_BREAK)?;
                            match expressions.rest.is_empty() {
                                true => self.builder.add(OPEN_ZERO)?,
                                false => self.builder.add(OPEN_PLUS_FOUR)?,
                            }
                            self.typed_expressions(expressions, update, FILL_SPACE)?;
                            self.builder.add(CLOSE)?;
                        }
                    }
                }
                self.builder.add(CLOSE)?;
                self.builder.add(Op::Header(HeaderMark::End))?;
                self.token(&typed.close.token, ZERO, None)?;
                for body in body {
                    self.typed_embedded(&typed.body, body, Collapse::Empty, BlankLine::No)?;
                }
                Ok(())
            }
            Simple::Try(typed) => {
                let (catches, finally): (Vec<&'a Catch>, Option<&'a (Lexeme, Block)>) =
                    match &typed.handled {
                        Handled::Resources {
                            catches, finally, ..
                        } => (catches.iter().collect(), finally.as_ref()),
                        Handled::Caught {
                            first,
                            rest,
                            finally,
                        } => (
                            std::iter::once(first.as_ref()).chain(rest).collect(),
                            finally.as_ref(),
                        ),
                        Handled::Finally(finally) => (Vec::new(), Some(finally)),
                    };
                let clauses = catches.len() + finally.iter().count();
                let resourced = match &typed.handled {
                    Handled::Resources { .. } => 1,
                    Handled::Caught { .. } | Handled::Finally(_) => 0,
                };
                self.builder.add(OPEN_ZERO)?;
                self.token(&typed.keyword.token, ZERO, None)?;
                self.builder.add(SPACE)?;
                if let Handled::Resources { resources, .. } = &typed.handled {
                    for spec in parts.iter().take(1) {
                        self.typed_resources(resources, spec)?;
                    }
                }
                let (collapse, trailing) = match clauses {
                    0 => (Collapse::Empty, BlankLine::No),
                    _ => (Collapse::Never, BlankLine::Preserve),
                };
                for body in parts.iter().skip(resourced).take(1) {
                    self.typed_block(
                        &typed.body,
                        body,
                        collapse,
                        BlankLine::Preserve,
                        trailing.clone(),
                    )?;
                }
                let clause_nodes = parts.iter().skip(resourced + 1);
                for (index, (catch, clause)) in catches.iter().zip(clause_nodes.clone()).enumerate()
                {
                    let trailing = match index + 1 < clauses {
                        true => BlankLine::Preserve,
                        false => BlankLine::No,
                    };
                    self.typed_catch(catch, clause, trailing)?;
                }
                for ((word, block), clause) in finally.iter().zip(clause_nodes.skip(catches.len()))
                {
                    self.builder.add(SPACE)?;
                    self.token(&word.token, ZERO, None)?;
                    self.builder.add(SPACE)?;
                    for block_node in clause.children.iter().filter_map(NODE) {
                        self.typed_block(
                            block,
                            block_node,
                            Collapse::Never,
                            BlankLine::Preserve,
                            BlankLine::No,
                        )?;
                    }
                }
                self.builder.add(CLOSE)
            }
            Simple::Switch(switch) => {
                for (selector, block) in parts
                    .iter()
                    .take(1)
                    .flat_map(|condition| condition.children.iter().filter_map(NODE))
                    .zip(parts.iter().skip(1))
                {
                    self.typed_switch(switch, selector, block)?;
                }
                Ok(())
            }
            Simple::Yield(yielded) => {
                self.token(&yielded.keyword.token, ZERO, None)?;
                self.builder.add(SPACE)?;
                for value in parts.iter().take(1) {
                    self.typed_expression(&yielded.value, value)?;
                }
                self.token(&yielded.semicolon.token, ZERO, None)
            }
            Simple::ForEach(each) => {
                self.builder.add(OPEN_ZERO)?;
                self.token(&each.keyword.token, ZERO, None)?;
                self.builder.add(SPACE)?;
                self.token(&each.open.token, ZERO, None)?;
                self.builder.add(Op::Header(HeaderMark::Start))?;
                self.builder.add(OPEN_ZERO)?;
                for ((variable, iterable), body) in parts
                    .iter()
                    .zip(parts.iter().skip(1))
                    .zip(parts.iter().skip(2))
                    .take(1)
                {
                    let modifiers: &[Modifier] = match &each.variable.modifiers {
                        LocalModifiers::Absent => &[],
                        LocalModifiers::Read(modifiers) => &modifiers.modifiers,
                    };
                    self.builder.add(Op::Sync(
                        declared_start(modifiers, (&each.variable.ty).into()).start,
                    ))?;
                    for fragment in local_fragments(&each.variable, variable) {
                        self.typed_declare_one(
                            Declaration::Local,
                            Direction::Horizontal,
                            &each.variable,
                            variable,
                            Fragment {
                                initializer: Some((
                                    &each.colon,
                                    Value::Expression(&each.expression, iterable),
                                )),
                                ..fragment
                            },
                            None,
                        )?;
                    }
                    self.builder.add(CLOSE)?;
                    self.builder.add(Op::Header(HeaderMark::End))?;
                    self.token(&each.close.token, ZERO, None)?;
                    self.builder.add(CLOSE)?;
                    self.typed_embedded(&each.body, body, Collapse::Empty, BlankLine::No)?;
                }
                Ok(())
            }
            Simple::Empty(semicolon) => {
                self.builder.add(FORCED)?;
                self.token(&semicolon.token, ZERO, None)
            }
        }
    }

    pub(super) fn typed_block(
        &mut self,
        block: &'a Block,
        node: &'a Node,
        collapse: Collapse,
        leading: BlankLine,
        trailing: BlankLine,
    ) -> Result<(), Unformatted> {
        match (collapse, block.statements.is_empty()) {
            (Collapse::Empty, true) => {
                self.token(&block.open.token, ZERO, Some(PLUS_TWO))?;
                self.builder.add(Op::BlankLine(BlankLine::No))?;
                self.token(&block.close.token, PLUS_TWO, None)
            }
            (Collapse::Empty, false) | (Collapse::Never, _) => {
                self.builder.add(OPEN_ZERO)?;
                self.builder.add(OPEN_PLUS_TWO)?;
                self.token(&block.open.token, ZERO, Some(PLUS_TWO))?;
                self.builder.add(Op::BlankLine(leading))?;
                self.typed_statements(&block.statements, node.children.iter().filter_map(NODE))?;
                self.builder.add(CLOSE)?;
                self.builder.add(FORCED)?;
                self.builder.add(CLOSE)?;
                self.builder.add(Op::BlankLine(trailing))?;
                self.token(&block.close.token, PLUS_TWO, None)
            }
        }
    }

    fn typed_catch(
        &mut self,
        catch: &'a Catch,
        clause: &'a Node,
        trailing: BlankLine,
    ) -> Result<(), Unformatted> {
        let start = declared_start(&catch.modifiers.modifiers, catch.first.as_ref().into()).start;
        let nodes: Vec<&'a Node> = clause.children.iter().filter_map(NODE).collect();
        self.builder.add(SPACE)?;
        self.token(&catch.keyword.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        self.token(&catch.open.token, ZERO, None)?;
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.builder.add(Op::Fence)?;
        for (modifiers, types) in nodes
            .iter()
            .copied()
            .zip(nodes.iter().copied().skip(1))
            .take(1)
        {
            let alternatives: Vec<&'a Node> = types.children.iter().filter_map(NODE).collect();
            match catch.rest.split_last() {
                None => {
                    for ty in alternatives.iter().take(1) {
                        self.builder.add(FILL)?;
                        self.builder.add(OPEN_ZERO)?;
                        self.builder.add(Op::Sync(start))?;
                        self.typed_declared(Declared {
                            kind: Declaration::Local,
                            modifiers: Some((
                                &catch.modifiers.modifiers,
                                modifiers,
                                field_annotation_direction(&catch.modifiers.modifiers),
                            )),
                            ty: DeclaredTree::Kept(catch.first.as_ref().into()),
                            ty_node: ty,
                            varargs: None,
                            name: Some(&catch.name),
                            dimensions: &catch.dimensions,
                            node: clause,
                        })?;
                        self.builder.add(CLOSE)?;
                    }
                }
                Some(((last_bar, last_type), middle)) => {
                    self.builder.add(OPEN_ZERO)?;
                    self.builder.add(OPEN_ZERO)?;
                    self.builder.add(Op::Sync(start))?;
                    let annotations = self.typed_modifiers(
                        &catch.modifiers.modifiers,
                        modifiers,
                        Direction::Horizontal,
                        None,
                    )?;
                    self.inline_annotations(&annotations)?;
                    if !annotations.is_empty() {
                        self.builder.add(FILL_SPACE)?;
                    }
                    for first in alternatives.iter().take(1) {
                        self.typed_type_or_void(catch.first.as_ref(), first)?;
                    }
                    for ((bar, alternative), ty) in middle.iter().zip(alternatives.iter().skip(1)) {
                        self.builder.add(SPACE_BREAK)?;
                        self.token(&bar.token, ZERO, None)?;
                        self.builder.add(SPACE)?;
                        self.typed_type_or_void(alternative.as_ref(), ty)?;
                    }
                    self.builder.add(SPACE_BREAK)?;
                    self.token(&last_bar.token, ZERO, None)?;
                    self.builder.add(SPACE)?;
                    for last in alternatives.iter().skip(catch.rest.len()) {
                        self.typed_declared(Declared {
                            kind: Declaration::Local,
                            modifiers: None,
                            ty: DeclaredTree::Kept(last_type.as_ref().into()),
                            ty_node: last,
                            varargs: None,
                            name: Some(&catch.name),
                            dimensions: &catch.dimensions,
                            node: clause,
                        })?;
                    }
                    self.builder.add(CLOSE)?;
                    self.builder.add(CLOSE)?;
                }
            }
        }
        self.builder.add(CLOSE)?;
        self.token(&catch.close.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        for block in nodes.iter().skip(2 + catch.dimensions.len()) {
            self.typed_block(
                &catch.body,
                block,
                Collapse::Never,
                BlankLine::Preserve,
                trailing.clone(),
            )?;
        }
        Ok(())
    }

    pub(super) fn typed_switch(
        &mut self,
        switch: &'a Switch,
        selector: &'a Node,
        block: &'a Node,
    ) -> Result<(), Unformatted> {
        self.token(&switch.keyword.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        self.token(&switch.selector.open.token, ZERO, None)?;
        self.builder.add(Op::Header(HeaderMark::Start))?;
        self.typed_expression(&switch.selector.expression, selector)?;
        self.builder.add(Op::Header(HeaderMark::End))?;
        self.token(&switch.selector.close.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        self.token(&switch.block.open.token, ZERO, Some(PLUS_TWO))?;
        self.builder.add(Op::BlankLine(BlankLine::No))?;
        self.builder.add(OPEN_PLUS_TWO)?;
        let entries = block.children.iter().filter_map(NODE);
        for (index, (entry, entry_node)) in switch.block.entries.iter().zip(entries).enumerate() {
            if index > 0 {
                self.builder.add(Op::BlankLine(BlankLine::Preserve))?;
            }
            self.typed_case(entry, entry_node)?;
        }
        self.builder.add(CLOSE)?;
        self.builder.add(FORCED)?;
        self.builder.add(Op::BlankLine(BlankLine::No))?;
        self.token(&switch.block.close.token, PLUS_FOUR, None)
    }

    fn typed_case(&mut self, entry: &'a Entry, node: &'a Node) -> Result<(), Unformatted> {
        let parts: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
        let label = match entry {
            Entry::Rule { label, .. } | Entry::Group { label, .. } => label,
        };
        let keyword = match label {
            Label::Default(keyword) | Label::Case { keyword, .. } => keyword,
        };
        self.builder.add(Op::Sync(keyword.token.start))?;
        self.builder.add(FORCED)?;
        match entry {
            Entry::Rule { .. } => self.builder.add(OPEN_PLUS_FOUR)?,
            Entry::Group { .. } => self.builder.add(OPEN_ZERO)?,
        }
        for label_node in parts.iter().take(1) {
            let mut nodes = label_node
                .children
                .iter()
                .filter_map(NODE)
                .filter(|child| child.kind != NodeKind::Guard);
            match label {
                Label::Default(keyword) => self.token(&keyword.token, ZERO, None)?,
                Label::Case {
                    keyword,
                    labels,
                    guard,
                } => {
                    self.token(&keyword.token, ZERO, None)?;
                    self.builder.add(OPEN_ZERO)?;
                    self.builder.add(SPACE)?;
                    let listed = std::iter::once((None, &labels.first)).chain(
                        labels
                            .rest
                            .iter()
                            .map(|(comma, label)| (Some(comma), label)),
                    );
                    for (comma, case) in listed {
                        if let Some(comma) = comma {
                            self.token(&comma.token, ZERO, None)?;
                            self.builder.add(SPACE_BREAK)?;
                        }
                        match case {
                            CaseLabel::Default(keyword) => {
                                self.token(&keyword.token, ZERO, None)?
                            }
                            CaseLabel::Null(constant) | CaseLabel::Constant(constant) => {
                                for label in nodes.by_ref().take(1) {
                                    self.typed_expression(constant, label)?;
                                }
                            }
                            CaseLabel::Pattern(pattern) => {
                                for label in nodes.by_ref().take(1) {
                                    self.typed_pattern(pattern, label)?;
                                }
                            }
                        }
                    }
                    self.builder.add(CLOSE)?;
                    for (guard, guard_node) in guard.iter().zip(
                        label_node
                            .children
                            .iter()
                            .filter_map(NODE)
                            .filter(|child| child.kind == NodeKind::Guard),
                    ) {
                        self.builder.add(FILL_SPACE)?;
                        self.token(&guard.keyword.token, ZERO, None)?;
                        self.builder.add(SPACE)?;
                        for condition in guard_node.children.iter().filter_map(NODE) {
                            self.typed_expression(&guard.condition, condition)?;
                        }
                    }
                }
            }
        }
        match entry {
            Entry::Group {
                colon, statements, ..
            } => {
                self.token(&colon.token, ZERO, None)?;
                self.builder.add(OPEN_PLUS_TWO)?;
                self.typed_statements(statements, parts.iter().copied().skip(1))?;
                self.builder.add(CLOSE)?;
                self.builder.add(CLOSE)
            }
            Entry::Rule { arrow, body, .. } => {
                self.builder.add(SPACE)?;
                self.token(&arrow.token, ZERO, None)?;
                for body_node in parts.iter().skip(1).take(1) {
                    match body {
                        RuleBody::Block(block) => {
                            self.builder.add(CLOSE)?;
                            self.builder.add(SPACE)?;
                            self.typed_block(
                                block,
                                body_node,
                                Collapse::Empty,
                                BlankLine::No,
                                BlankLine::No,
                            )?;
                        }
                        RuleBody::Expression {
                            expression: StatementExpression(value),
                            semicolon,
                        }
                        | RuleBody::Value { value, semicolon } => {
                            self.builder.add(SPACE_BREAK)?;
                            for expression in body_node.children.iter().filter_map(NODE) {
                                self.typed_expression(value, expression)?;
                            }
                            self.builder.add(CLOSE)?;
                            self.token(&semicolon.token, ZERO, None)?;
                        }
                        RuleBody::Throw(thrown) => {
                            self.builder.add(SPACE_BREAK)?;
                            self.builder.add(Op::Sync(thrown.keyword.token.start))?;
                            self.token(&thrown.keyword.token, ZERO, None)?;
                            self.builder.add(SPACE)?;
                            for value in body_node.children.iter().filter_map(NODE) {
                                self.typed_expression(&thrown.value, value)?;
                            }
                            self.token(&thrown.semicolon.token, ZERO, None)?;
                            self.builder.add(CLOSE)?;
                        }
                    }
                }
                Ok(())
            }
        }
    }

    fn typed_variables(
        &mut self,
        direction: Direction,
        variable: &'a LocalVariable,
        node: &'a Node,
        trailing: &'a Lexeme,
    ) -> Result<(), Unformatted> {
        let fragments = local_fragments(variable, node);
        match fragments.as_slice() {
            [fragment] => self.typed_declare_one(
                Declaration::Local,
                direction,
                variable,
                node,
                *fragment,
                Some(trailing),
            ),
            _ => {
                let typed_modifiers: &'a [Modifier] = match &variable.modifiers {
                    LocalModifiers::Absent => &[],
                    LocalModifiers::Read(modifiers) => &modifiers.modifiers,
                };
                for (modifiers, ty) in node
                    .children
                    .iter()
                    .filter_map(NODE)
                    .zip(node.children.iter().filter_map(NODE).skip(1))
                    .take(1)
                {
                    self.builder.add(OPEN_ZERO)?;
                    let annotations =
                        self.typed_modifiers(typed_modifiers, modifiers, direction, None)?;
                    self.inline_annotations(&annotations)?;
                    if !annotations.is_empty() {
                        self.builder.add(FILL_SPACE)?;
                    }
                    self.builder.add(OPEN_PLUS_FOUR)?;
                    self.builder.add(OPEN_ZERO)?;
                    self.local_type(&variable.ty, ty)?;
                    for (index, fragment) in fragments.iter().enumerate() {
                        if let Some(comma) = fragment.comma {
                            self.token(&comma.token, ZERO, None)?;
                        }
                        self.builder.add(SPACE_BREAK)?;
                        self.builder.add(OPEN_ZERO)?;
                        self.token(&fragment.declarator.name.token, ZERO, None)?;
                        self.typed_dimensions(&fragment.declarator.dimensions, fragment.node)?;
                        if let Some((equals, value)) = fragment.initializer {
                            self.builder.add(SPACE)?;
                            self.token(&equals.token, ZERO, None)?;
                            self.builder.add(OPEN_PLUS_FOUR)?;
                            self.builder.add(SPACE_BREAK)?;
                            match value {
                                Value::Array(array, value) => {
                                    self.typed_array_initializer(array, value, None)?;
                                }
                                Value::Expression(expression, value) => {
                                    self.typed_expression(expression, value)?;
                                }
                            }
                            self.builder.add(CLOSE)?;
                        }
                        self.builder.add(CLOSE)?;
                        if index == 0 {
                            self.builder.add(CLOSE)?;
                        }
                    }
                    self.builder.add(CLOSE)?;
                    self.token(&trailing.token, ZERO, None)?;
                    self.builder.add(CLOSE)?;
                }
                Ok(())
            }
        }
    }

    fn typed_declare_one(
        &mut self,
        declaration: Declaration,
        direction: Direction,
        variable: &'a LocalVariable,
        node: &'a Node,
        fragment: Fragment<'a>,
        trailing: Option<&'a Lexeme>,
    ) -> Result<(), Unformatted> {
        let typed_modifiers: &'a [Modifier] = match &variable.modifiers {
            LocalModifiers::Absent => &[],
            LocalModifiers::Read(modifiers) => &modifiers.modifiers,
        };
        for (modifiers, ty) in node
            .children
            .iter()
            .filter_map(NODE)
            .zip(node.children.iter().filter_map(NODE).skip(1))
            .take(1)
        {
            let type_break = self.builder.tag();
            let annotation_break = self.builder.tag();
            let annotated = self
                .split_modifiers(typed_modifiers)
                .0
                .iter()
                .filter(|modifier| matches!(modifier, Modifier::Annotation(_)))
                .count()
                > 0;
            match (declaration, annotated) {
                (Declaration::Parameter, true) => self.builder.add(OPEN_PLUS_FOUR)?,
                (Declaration::Parameter | Declaration::Local, _) => {
                    self.builder.add(OPEN_ZERO)?;
                }
            }
            let annotations = self.typed_modifiers(
                typed_modifiers,
                modifiers,
                direction,
                Some(annotation_break),
            )?;
            self.builder.add(OPEN_PLUS_FOUR)?;
            self.builder.add(OPEN_ZERO)?;
            self.builder.add(OPEN_ZERO)?;
            self.inline_annotations(&annotations)?;
            if !annotations.is_empty() {
                self.builder.add(FILL_SPACE)?;
            }
            match &variable.ty {
                TypeOrVoid::Type(Type {
                    base:
                        Base {
                            kind:
                                BaseKind::Class(ClassType {
                                    name:
                                        TypeName {
                                            lexeme,
                                            kind: NameKind::Var,
                                        },
                                    ..
                                }),
                            ..
                        },
                    ..
                }) if &self.source
                    [fragment.declarator.name.token.start..fragment.declarator.name.token.end]
                    != "var" =>
                {
                    self.token(&lexeme.token, ZERO, None)?;
                }
                local => self.local_type(local, ty)?,
            }
            self.builder.add(CLOSE)?;
            self.builder.add(Op::Break {
                mode: BreakMode::Fill,
                flat: " ",
                plus_indent: ZERO,
                tag: Some(type_break),
            })?;
            self.builder.add(Op::Open(Indent::If(
                type_break,
                Box::new(PLUS_FOUR),
                Box::new(ZERO),
            )))?;
            self.token(&fragment.declarator.name.token, ZERO, None)?;
            self.typed_dimensions(&fragment.declarator.dimensions, fragment.node)?;
            self.builder.add(CLOSE)?;
            self.builder.add(CLOSE)?;
            if let Some((equals, value)) = fragment.initializer {
                self.builder.add(SPACE)?;
                self.token(&equals.token, ZERO, None)?;
                match value {
                    Value::Array(array, value) => {
                        self.builder.add(Op::Open(MINUS_FOUR))?;
                        self.builder.add(SPACE)?;
                        self.typed_array_initializer(array, value, None)?;
                    }
                    Value::Expression(expression, value) => {
                        self.builder.add(Op::Open(Indent::If(
                            type_break,
                            Box::new(PLUS_FOUR),
                            Box::new(ZERO),
                        )))?;
                        self.builder.add(FILL_SPACE)?;
                        self.typed_expression(expression, value)?;
                    }
                }
                self.builder.add(CLOSE)?;
            }
            if let Some(trailing) = trailing {
                self.token(&trailing.token, ZERO, None)?;
            }
            self.builder.add(CLOSE)?;
            self.builder.add(CLOSE)?;
        }
        Ok(())
    }

    fn local_type(&mut self, ty: &'a TypeOrVoid, node: &'a Node) -> Result<(), Unformatted> {
        match ty {
            TypeOrVoid::Type(Type {
                base:
                    Base {
                        annotations,
                        kind:
                            BaseKind::Class(ClassType {
                                name:
                                    TypeName {
                                        lexeme,
                                        kind: NameKind::Var,
                                    },
                                arguments: None,
                                members,
                            }),
                    },
                ..
            }) if annotations.is_empty() && members.is_empty() => {
                self.token(&lexeme.token, ZERO, None)
            }
            TypeOrVoid::Type(ty) => self.field_type(ty, node),
            void @ TypeOrVoid::Void { .. } => self.typed_type_or_void(void, node),
        }
    }

    fn typed_resources(
        &mut self,
        resources: &'a Resources,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        let listed: Vec<(Option<&'a Lexeme>, &'a Resource)> =
            std::iter::once((None, &resources.first))
                .chain(
                    resources
                        .rest
                        .iter()
                        .map(|(semicolon, resource)| (Some(semicolon), resource)),
                )
                .collect();
        self.token(&resources.open.token, ZERO, None)?;
        self.builder.add(Op::Header(HeaderMark::Start))?;
        match listed.len() > 1 {
            true => self.builder.add(OPEN_PLUS_FOUR)?,
            false => self.builder.add(OPEN_ZERO)?,
        }
        self.builder.add(Op::Fence)?;
        for (index, ((semicolon, resource), resource_node)) in listed
            .iter()
            .zip(node.children.iter().filter_map(NODE))
            .enumerate()
        {
            if let Some(semicolon) = semicolon {
                self.token(&semicolon.token, ZERO, None)?;
                self.builder.add(SPACE)?;
            }
            if index > 0 {
                self.builder.add(FORCED)?;
            }
            match resource {
                Resource::Variable(variable) => {
                    let modifiers: &[Modifier] = match &variable.modifiers {
                        LocalModifiers::Absent => &[],
                        LocalModifiers::Read(modifiers) => &modifiers.modifiers,
                    };
                    for (_, fragment) in resource_node
                        .children
                        .iter()
                        .filter_map(NODE)
                        .zip(local_fragments(variable, resource_node))
                    {
                        self.typed_declare_one(
                            Declaration::Parameter,
                            field_annotation_direction(modifiers),
                            variable,
                            resource_node,
                            fragment,
                            None,
                        )?;
                    }
                }
                Resource::Expression(expression) => {
                    for expression_node in resource_node.children.iter().filter_map(NODE) {
                        self.typed_expression(expression, expression_node)?;
                    }
                }
                Resource::Type(class) => {
                    for expression in resource_node.children.iter().filter_map(NODE) {
                        self.builder.add(Op::Sync(class.name.lexeme.token.start))?;
                        self.typed_class(TypeAnnotations::Own(&[]), class, expression)?;
                    }
                }
            }
        }
        if let Some(trailing) = &resources.trailing {
            self.token(&trailing.token, ZERO, None)?;
            self.builder.add(SPACE)?;
        }
        self.token(&resources.close.token, ZERO, None)?;
        self.builder.add(CLOSE)?;
        self.builder.add(Op::Header(HeaderMark::End))?;
        self.builder.add(SPACE)
    }

    fn typed_expressions(
        &mut self,
        expressions: &'a StatementExpressions,
        node: &'a Node,
        separator: Op<'static>,
    ) -> Result<(), Unformatted> {
        let nodes: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
        for first in nodes.iter().take(1) {
            self.typed_expression(&expressions.first.0, first)?;
        }
        for ((comma, expression), expression_node) in
            expressions.rest.iter().zip(nodes.iter().skip(1))
        {
            self.token(&comma.token, ZERO, None)?;
            self.builder.add(separator.clone())?;
            self.typed_expression(&expression.0, expression_node)?;
        }
        Ok(())
    }

    fn typed_embedded(
        &mut self,
        statement: &'a EmbeddedStatement,
        node: &'a Node,
        collapse: Collapse,
        trailing: BlankLine,
    ) -> Result<(), Unformatted> {
        match statement {
            EmbeddedStatement::Simple(simple) => match simple.as_ref() {
                Simple::Block(block) => {
                    self.builder.add(Op::Sync(block.open.token.start))?;
                    self.builder.add(SPACE)?;
                    self.typed_block(block, node, collapse, BlankLine::Preserve, trailing)
                }
                other => {
                    self.builder.add(OPEN_PLUS_TWO)?;
                    self.builder.add(SPACE_BREAK)?;
                    self.typed_simple(other, node)?;
                    self.builder.add(CLOSE)
                }
            },
            EmbeddedStatement::Executable(executable) => {
                self.builder.add(OPEN_PLUS_TWO)?;
                self.builder.add(SPACE_BREAK)?;
                self.typed_executable(executable, node)?;
                self.builder.add(CLOSE)
            }
        }
    }

    fn typed_executable(
        &mut self,
        executable: &'a Executable,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        match executable {
            Executable::Expression {
                expression,
                semicolon,
            } => {
                self.builder.add(Op::Sync(
                    operation_start(&expression.0.target.condition).start,
                ))?;
                for expression_node in node.children.iter().filter_map(NODE) {
                    self.typed_expression(&expression.0, expression_node)?;
                }
                self.token(&semicolon.token, ZERO, None)
            }
            Executable::Labeled(labeled) => {
                self.builder.add(Op::Sync(labeled.label.token.start))?;
                self.builder.add(OPEN_ZERO)?;
                self.token(&labeled.label.token, ZERO, None)?;
                self.token(&labeled.colon.token, ZERO, None)?;
                self.builder.add(FORCED)?;
                self.builder.add(CLOSE)?;
                for embedded in node.children.iter().filter_map(NODE).take(1) {
                    match &labeled.statement {
                        EmbeddedStatement::Simple(simple) => self.typed_simple(simple, embedded)?,
                        EmbeddedStatement::Executable(executable) => {
                            self.typed_executable(executable, embedded)?;
                        }
                    }
                }
                Ok(())
            }
        }
    }

    #[expect(
        clippy::type_complexity,
        reason = "an if chain's else-if clauses and its last else"
    )]
    fn typed_clauses(
        typed: &'a If,
        node: &'a Node,
    ) -> (
        Vec<(&'a Lexeme, &'a If, &'a Node)>,
        Option<(&'a Lexeme, &'a EmbeddedStatement, &'a Node)>,
    ) {
        let otherwise = typed
            .otherwise
            .iter()
            .zip(node.children.iter().filter_map(NODE).skip(2))
            .next();
        match otherwise {
            Some(((word, EmbeddedStatement::Simple(chained)), chained_node))
                if let Simple::If(chained) = chained.as_ref() =>
            {
                let (rest, last) = Self::typed_clauses(chained, chained_node);
                (
                    std::iter::once((word, chained.as_ref(), chained_node))
                        .chain(rest)
                        .collect(),
                    last,
                )
            }
            Some(((word, otherwise), otherwise_node)) => {
                (Vec::new(), Some((word, otherwise, otherwise_node)))
            }
            None => (Vec::new(), None),
        }
    }

    fn typed_compact(
        &mut self,
        typed_modifiers: &'a [Modifier],
        parameters: Option<&'a TypeParameters>,
        block: &'a Block,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        let nodes: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
        for modifiers in nodes.iter().take(1) {
            let annotations = self.typed_modifiers(
                leading_modifiers(typed_modifiers, parameters),
                modifiers,
                Direction::Vertical,
                None,
            )?;
            self.vertical_annotations(&annotations)?;
        }
        self.builder.add(OPEN_PLUS_FOUR)?;
        let before_name = self.builder.tag();
        let before_type = self.builder.tag();
        self.builder.add(OPEN_ZERO)?;
        for (parameters, parameters_node) in parameters.iter().zip(
            nodes
                .iter()
                .filter(|child| child.kind == NodeKind::TypeParameters),
        ) {
            self.token(&parameters.open.token, ZERO, None)?;
            self.typed_type_parameters(parameters, parameters_node, PLUS_FOUR)?;
            self.builder.add(Op::Break {
                mode: BreakMode::Fill,
                flat: " ",
                plus_indent: ZERO,
                tag: Some(before_name),
            })?;
        }
        self.builder.add(OPEN_ZERO)?;
        let input = self.builder.input;
        let next = input
            .tokens
            .get(self.builder.next)
            .map_or("", |token| token.tok.text.as_str());
        self.builder.add(Op::Token {
            text: next,
            comments_indent: ZERO,
            trailing: None,
        })?;
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        self.builder.add(Op::Open(Indent::If(
            before_name,
            Box::new(PLUS_FOUR),
            Box::new(ZERO),
        )))?;
        self.builder.add(Op::Open(Indent::If(
            before_type,
            Box::new(PLUS_FOUR),
            Box::new(ZERO),
        )))?;
        self.builder.add(OPEN_ZERO)?;
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        self.builder.add(SPACE)?;
        self.token(&block.open.token, PLUS_TWO, Some(PLUS_TWO))?;
        self.builder.add(CLOSE)?;
        match block.statements.is_empty() {
            true => self.builder.add(Op::BlankLine(BlankLine::No))?,
            false => {
                self.builder.add(OPEN_PLUS_TWO)?;
                self.builder.add(FORCED)?;
                self.builder.add(Op::BlankLine(BlankLine::Preserve))?;
                for body in nodes.iter().filter(|child| child.kind == NodeKind::Block) {
                    self.typed_statements(
                        &block.statements,
                        body.children.iter().filter_map(NODE),
                    )?;
                }
                self.builder.add(CLOSE)?;
                self.builder.add(FORCED)?;
                self.builder.add(Op::BlankLine(BlankLine::No))?;
            }
        }
        self.token(&block.close.token, PLUS_TWO, None)
    }

    fn typed_method(
        &mut self,
        method: &'a Method,
        appended: Appended,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        self.markdown_javadoc(method_start(method))?;
        let nodes: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
        let of = |kind: NodeKind| {
            nodes
                .iter()
                .copied()
                .filter(move |child| child.kind == kind)
        };
        let return_type = match &method.returns {
            Returns::Constructor => None,
            Returns::Void { keyword, .. } => Some(ReturnType::Void(keyword)),
            Returns::Value(ty) => Some(ReturnType::Value(ty)),
        };
        let returned: Vec<(ReturnType<'a>, &'a Node)> = return_type
            .into_iter()
            .zip(
                nodes
                    .iter()
                    .copied()
                    .skip(1 + method.parameters.iter().count()),
            )
            .collect();
        let own_typed: &'a [Annotation] = match &method.returns {
            Returns::Void { annotations, .. } => annotations,
            Returns::Value(ty) => &ty.base.annotations,
            Returns::Constructor => &[],
        };
        let own = own_typed.len();
        let type_annotations: Vec<(&'a Annotation, &'a Node)> = nodes
            .iter()
            .take(1)
            .map(|modifiers| {
                self.typed_modifiers(
                    leading_modifiers(&method.modifiers.modifiers, method.parameters.as_ref()),
                    modifiers,
                    Direction::Vertical,
                    None,
                )
            })
            .collect::<Result<Vec<_>, _>>()?
            .concat();
        let arrayed = match &method.returns {
            Returns::Value(ty) => !ty.dimensions.is_empty(),
            Returns::Constructor | Returns::Void { .. } => false,
        };
        let bases: Vec<&'a Node> = returned
            .iter()
            .map(|&(_, ty)| {
                ty.children
                    .iter()
                    .filter_map(NODE)
                    .next()
                    .filter(|_| arrayed)
                    .unwrap_or(ty)
            })
            .collect();
        let own_annotations: Vec<(&'a Annotation, &'a Node)> = bases
            .iter()
            .flat_map(|base| {
                own_typed
                    .iter()
                    .zip(base.children.iter().take(own).filter_map(NODE))
            })
            .collect();
        let (leading, return_annotations) = match (&method.parameters, &method.returns, own) {
            (_, Returns::Constructor, _) => {
                self.vertical_annotations(&type_annotations)?;
                (Vec::new(), Vec::new())
            }
            (None, Returns::Void { .. } | Returns::Value(_), _) => (Vec::new(), type_annotations),
            (Some(_), Returns::Void { .. } | Returns::Value(_), 0) => {
                (type_annotations, Vec::new())
            }
            (Some(_), Returns::Void { .. } | Returns::Value(_), _) => (
                type_annotations,
                match appended {
                    Appended::Once => own_annotations,
                    Appended::Twice => own_annotations.repeat(2),
                },
            ),
        };
        self.builder.add(OPEN_PLUS_FOUR)?;
        let before_name = self.builder.tag();
        let before_type = self.builder.tag();
        self.builder.add(OPEN_ZERO)?;
        self.inline_annotations(&leading)?;
        let after_parameters = !leading.is_empty() || method.parameters.is_some();
        for (parameters, parameters_node) in
            method.parameters.iter().zip(of(NodeKind::TypeParameters))
        {
            if !leading.is_empty() {
                self.builder.add(FILL_SPACE)?;
            }
            self.token(&parameters.open.token, ZERO, None)?;
            self.typed_type_parameters(parameters, parameters_node, PLUS_FOUR)?;
        }
        for (&(returns, ty), &base) in returned.iter().zip(&bases) {
            if after_parameters {
                self.builder.add(Op::Break {
                    mode: BreakMode::Fill,
                    flat: " ",
                    plus_indent: ZERO,
                    tag: Some(before_type),
                })?;
            }
            self.builder.add(Op::Open(Indent::If(
                before_type,
                Box::new(PLUS_FOUR),
                Box::new(ZERO),
            )))?;
            self.builder.add(OPEN_ZERO)?;
            if !return_annotations.is_empty() {
                self.inline_annotations(&return_annotations)?;
                self.builder.add(SPACE_BREAK)?;
            }
            match (returns, own) {
                (ReturnType::Void(keyword), 1..) => self.token(&keyword.token, ZERO, None)?,
                (
                    ReturnType::Value(Type {
                        base:
                            Base {
                                kind: BaseKind::Primitive(keyword),
                                ..
                            },
                        dimensions,
                    }),
                    1..,
                ) => {
                    self.token(&keyword.token, ZERO, None)?;
                    self.typed_dimensions(dimensions, ty)?;
                }
                (
                    ReturnType::Value(Type {
                        base:
                            Base {
                                kind: BaseKind::Class(class),
                                ..
                            },
                        dimensions,
                    }),
                    1..,
                ) => {
                    let name = &class.name.lexeme.token;
                    self.class_members(
                        Class::Names(name, Vec::new()),
                        class,
                        base.children.iter().filter_map(NODE).skip(own),
                        base,
                        name.start,
                    )?;
                    self.typed_dimensions(dimensions, ty)?;
                }
                (ReturnType::Value(value), _) => match value.dimensions.is_empty() {
                    true => self.typed_base(&value.base, ty)?,
                    false => {
                        for base in ty.children.iter().filter_map(NODE).take(1) {
                            self.typed_base(&value.base, base)?;
                        }
                        self.typed_dimensions(&value.dimensions, ty)?;
                    }
                },
                (ReturnType::Void(keyword), 0) => {
                    self.builder.add(Op::Sync(keyword.token.start))?;
                    self.token(&keyword.token, ZERO, None)?;
                }
            }
            self.builder.add(CLOSE)?;
        }
        if after_parameters || !returned.is_empty() {
            self.builder.add(Op::Break {
                mode: BreakMode::Fill,
                flat: " ",
                plus_indent: ZERO,
                tag: Some(before_name),
            })?;
        }
        if returned.is_empty() {
            self.builder.add(OPEN_ZERO)?;
        }
        match method.returns {
            Returns::Constructor => {
                let input = self.builder.input;
                let next = input
                    .tokens
                    .get(self.builder.next)
                    .map_or("", |token| token.tok.text.as_str());
                self.builder.add(Op::Token {
                    text: next,
                    comments_indent: ZERO,
                    trailing: None,
                })?;
            }
            Returns::Void { .. } | Returns::Value(_) => {
                self.token(&method.name.token, ZERO, None)?;
            }
        }
        self.token(&method.formals.open.token, ZERO, None)?;
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        self.builder.add(Op::Open(Indent::If(
            before_name,
            Box::new(PLUS_FOUR),
            Box::new(ZERO),
        )))?;
        self.builder.add(Op::Open(Indent::If(
            before_type,
            Box::new(PLUS_FOUR),
            Box::new(ZERO),
        )))?;
        self.builder.add(OPEN_ZERO)?;
        for formals in
            of(NodeKind::FormalParameters).filter(|_| method.formals.parameters.is_some())
        {
            self.builder.add(FILL)?;
            self.typed_formals(&method.formals.parameters, formals)?;
        }
        self.token(&method.formals.close.token, ZERO, None)?;
        let dimensions = node
            .children
            .iter()
            .position(|child| matches!(child, Element::Node(dimension) if dimension.kind == NodeKind::Dimension))
            .map_or(&node.children[..0], |start| {
                &node.children[start..start + method.dimensions.len()]
            });
        self.dimensions(dimensions)?;
        for ((keyword, first, rest), clause) in method.throws.iter().zip(of(NodeKind::ThrowsClause))
        {
            let types: Vec<&'a Node> = clause.children.iter().filter_map(NODE).collect();
            self.builder.add(FILL_SPACE)?;
            self.builder.add(OPEN_PLUS_FOUR)?;
            self.token(&keyword.token, ZERO, None)?;
            self.builder.add(FILL_SPACE)?;
            for ty in types.iter().take(1) {
                self.typed_type(first, ty)?;
            }
            for ((comma, typed), ty) in rest.iter().zip(types.iter().skip(1)) {
                self.token(&comma.token, ZERO, None)?;
                self.builder.add(SPACE_BREAK)?;
                self.typed_type(typed, ty)?;
            }
            self.builder.add(CLOSE)?;
        }
        if let Body::Default { keyword, value, .. } = &method.body {
            for default in of(NodeKind::DefaultValue) {
                for element in default.children.iter().filter_map(NODE) {
                    self.builder.add(SPACE)?;
                    self.token(&keyword.token, ZERO, None)?;
                    match value {
                        ElementValue::Array { .. } => {
                            self.builder.add(Op::Open(MINUS_FOUR))?;
                            self.builder.add(SPACE)?;
                        }
                        ElementValue::Annotation(_) | ElementValue::Expression(_) => {
                            self.builder.add(OPEN_ZERO)?;
                            self.builder.add(FILL_SPACE)?;
                        }
                    }
                    self.typed_element_value(value, element, None)?;
                    self.builder.add(CLOSE)?;
                }
            }
        }
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        match &method.body {
            Body::Block(block) => {
                self.builder.add(SPACE)?;
                self.token(&block.open.token, PLUS_TWO, Some(PLUS_TWO))?;
                self.builder.add(CLOSE)?;
                match block.statements.is_empty() {
                    true => self.builder.add(Op::BlankLine(BlankLine::No))?,
                    false => {
                        self.builder.add(OPEN_PLUS_TWO)?;
                        self.builder.add(FORCED)?;
                        self.builder.add(Op::BlankLine(BlankLine::Preserve))?;
                        for body in of(NodeKind::Block) {
                            self.typed_statements(
                                &block.statements,
                                body.children.iter().filter_map(NODE),
                            )?;
                        }
                        self.builder.add(CLOSE)?;
                        self.builder.add(FORCED)?;
                        self.builder.add(Op::BlankLine(BlankLine::No))?;
                    }
                }
                self.token(&block.close.token, PLUS_TWO, None)
            }
            Body::Default { semicolon, .. } | Body::Abstract(semicolon) => {
                self.token(&semicolon.token, ZERO, None)?;
                self.builder.add(CLOSE)
            }
        }
    }

    pub(super) fn dimensions(&mut self, dims: &'a [Element]) -> Result<(), Unformatted> {
        for dim in dims {
            let Element::Node(dim) = dim else {
                return Err(Unformatted::Deferred);
            };
            let [Element::Token(open), Element::Token(close)] = dim.children.as_slice() else {
                return Err(Unformatted::Deferred);
            };
            self.builder.add(FILL)?;
            self.token(open, ZERO, None)?;
            self.token(close, ZERO, None)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        declared_start, field_annotation_direction, headed_start, initializer_start,
        leading_modifiers, member_start, unit_item, unit_start,
    };
    use crate::gjf::visitor::Direction;
    use crate::parser::compilation_unit::Item;
    use crate::parser::declarations::{Member, Parameter};
    use crate::parser::modifiers::Modifier;
    use crate::parser::type_declarations::Form;

    #[test]
    fn when_unit_start_with_each_first_item_then_returns_its_first_token() {
        let cases = [
            ("", None),
            ("// c\n", None),
            ("package a;", Some("package")),
            ("@A package a;", Some("@")),
            ("import a.B;", Some("import")),
            (";", Some(";")),
            ("module m {}", Some("module")),
            ("open module m {}", Some("open")),
            ("@A module m {}", Some("@")),
            ("class A {}", Some("class")),
            ("public class A {}", Some("public")),
            ("@interface A {}", Some("@")),
            ("@A @interface B {}", Some("@")),
            ("enum E {}", Some("enum")),
            ("record R() {}", Some("record")),
            ("interface I {}", Some("interface")),
            ("void m() {}", Some("void")),
            ("int x;", Some("int")),
        ];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).expect("the source parses");

            let start = unit_start(&unit.unit);

            assert_eq!(
                start.map(|start| &source[start.start..start.end]),
                expected,
                "{source}"
            );
        }
    }

    #[test]
    fn when_member_start_with_each_member_shape_then_returns_its_first_token() {
        let cases = [
            ("class A { ; }", ";"),
            ("class A { class B {} }", "class"),
            ("class A { @interface B {} }", "@"),
            ("class A { {} }", "{"),
            ("class A { static {} }", "static"),
            ("record R() { R {} }", "R"),
            ("record R() { <T> R {} }", "<"),
            ("class A { A() {} }", "A"),
            ("class A { void m() {} }", "void"),
            ("class A { @B void m() {} }", "@"),
            ("class A { <T> void m() {} }", "<"),
            ("class A { java.util.List<String> m() {} }", "java"),
            ("class A { int x; }", "int"),
            ("class A { private int x; }", "private"),
        ];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).expect("the source parses");
            let [Item::Declaration(declaration)] = unit.unit.items.as_slice() else {
                panic!("{source}");
            };
            let members = match &declaration.form {
                Form::Class { body, .. } | Form::Record { body, .. } => &body.members,
                Form::Interface { .. } | Form::Enum { .. } => panic!("{source}"),
            };
            let [member] = members.as_slice() else {
                panic!("{source}");
            };

            let start = member_start(member);

            assert_eq!(&source[start.start..start.end], expected, "{source}");
        }
    }

    #[test]
    fn when_field_annotation_direction_with_each_annotation_shape_then_returns_its_direction() {
        let cases = [
            ("int x;", Direction::Horizontal),
            ("public int x;", Direction::Horizontal),
            ("@A int x;", Direction::Horizontal),
            ("@A() int x;", Direction::Horizontal),
            ("@A(1) int x;", Direction::Vertical),
            ("public @A(b = 1) int x;", Direction::Vertical),
        ];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).expect("the source parses");
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{source}");
            };
            let Member::Field(field) = member.as_ref() else {
                panic!("{source}");
            };

            let direction = field_annotation_direction(&field.modifiers.modifiers);

            assert_eq!(direction, expected, "{source}");
        }
    }

    #[test]
    fn when_leading_modifiers_with_and_without_type_parameters_then_returns_those_before_them() {
        let cases: [(&str, &[&str]); 5] = [
            ("void m() {}", &[]),
            ("public @A void m() {}", &["public", "@"]),
            ("public <T> void m() {}", &["public"]),
            ("@A <T> B() {}", &["@"]),
            ("<T>\n@Q B() {}", &[]),
        ];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).expect("the source parses");
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{source}");
            };
            let Member::Method(method) = member.as_ref() else {
                panic!("{source}");
            };

            let leading =
                leading_modifiers(&method.modifiers.modifiers, method.parameters.as_ref());

            let starts: Vec<&str> = leading
                .iter()
                .map(|modifier| match modifier {
                    Modifier::Keyword(keyword) => &source[keyword.token.start..keyword.token.end],
                    Modifier::Annotation(annotation) => {
                        &source[annotation.at.token.start..annotation.at.token.end]
                    }
                })
                .collect();
            assert_eq!(starts, expected, "{source}");
        }
    }

    #[test]
    fn when_declared_start_with_each_parameter_shape_then_returns_its_first_token() {
        let cases = [
            ("void m(int a) {}", "int"),
            ("void m(String a) {}", "String"),
            ("void m(java.util.List<String> a) {}", "java"),
            ("void m(void a) {}", "void"),
            ("void m(final int a) {}", "final"),
            ("void m(@A int a) {}", "@"),
            ("void m(@A final String a) {}", "@"),
            ("void m(final @A void a) {}", "final"),
        ];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).expect("the source parses");
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{source}");
            };
            let Member::Method(method) = member.as_ref() else {
                panic!("{source}");
            };
            let Some((Parameter::Formal { modifiers, ty, .. }, _)) = &method.formals.parameters
            else {
                panic!("{source}");
            };

            let start = declared_start(&modifiers.modifiers, ty.into());

            assert_eq!(&source[start.start..start.end], expected, "{source}");
        }
    }

    #[test]
    fn when_initializer_start_with_and_without_static_then_returns_its_first_token() {
        let cases = [("class A { {} }", "{"), ("class A { static {} }", "static")];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).expect("the source parses");
            let [Item::Declaration(declaration)] = unit.unit.items.as_slice() else {
                panic!("{source}");
            };
            let Form::Class { body, .. } = &declaration.form else {
                panic!("{source}");
            };
            let [Member::Initializer { static_, block }] = body.members.as_slice() else {
                panic!("{source}");
            };

            let start = initializer_start(static_.as_ref(), block);

            assert_eq!(&source[start.start..start.end], expected, "{source}");
        }
    }

    #[test]
    fn when_headed_start_with_each_compact_head_shape_then_returns_its_first_token() {
        let cases = [
            ("record R() { R {} }", "R {"),
            ("record R() { public R {} }", "public"),
            ("record R() { @A R {} }", "@A"),
            ("record R() { <T> R {} }", "<"),
            ("record R() { @A <T> R {} }", "@A"),
            ("record R() { <T> @A B {} }", "<"),
            ("record R() { public <T> R {} }", "public"),
        ];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).expect("the source parses");
            let [Item::Declaration(declaration)] = unit.unit.items.as_slice() else {
                panic!("{source}");
            };
            let Form::Record { body, .. } = &declaration.form else {
                panic!("{source}");
            };
            let [
                Member::Compact {
                    modifiers,
                    parameters,
                    name,
                    ..
                },
            ] = body.members.as_slice()
            else {
                panic!("{source}");
            };

            let start = headed_start(&modifiers.modifiers, parameters.as_deref(), &name.token);

            assert_eq!(
                &source[start.start..start.start + expected.len()],
                expected,
                "{source}"
            );
        }
    }

    #[test]
    fn when_unit_item_with_a_semicolon_beside_declarations_then_returns_nothing() {
        let sources = [
            "class A {}\n;\n",
            ";\nclass A {}\n",
            "import a.B;\n;\nclass A {}\n",
        ];
        for source in sources {
            let unit = crate::parser::parse(source).expect("the source parses");

            let classified: Vec<&str> = unit
                .unit
                .items
                .iter()
                .filter(|item| matches!(item, Item::Empty(_)))
                .map(|item| unit_item(false, item).map_or("dropped", |_| "kept"))
                .collect();

            assert_eq!(classified, ["dropped"], "{source}");
        }
    }
}
