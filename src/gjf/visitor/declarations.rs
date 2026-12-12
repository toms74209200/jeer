use super::super::builder::{Op, Unformatted};
use super::super::doc::{BreakMode, HeaderMark, Indent};
use super::super::input::{CommentKind, TokKind};
use super::super::output::BlankLine;
use super::declared::{Declared, DeclaredHead, DeclaredTree, DeclaredType};
use super::expressions::Argued;
use super::statements::Collapse;
use super::{
    BREAK, CLOSE, Direction, FILL, FILL_SPACE, FORCED, MINUS_FOUR, MINUS_TWO, Marked,
    OPEN_PLUS_FOUR, OPEN_PLUS_TWO, OPEN_ZERO, PLUS_FOUR, PLUS_TWO, SPACE, SPACE_BREAK, Visitor,
    ZERO,
};
use crate::lexer::token::{Keyword, Punct, Token, TokenKind};
use crate::parser::blocks::{
    Block, BlockStatement, EmbeddedStatement, Executable, ForInit, ForUpdate, LocalVariable,
    Modifiers as LocalModifiers, Resource, Statement, StatementExpression, StatementExpressions,
};
use crate::parser::case_labels::CaseLabel;
use crate::parser::compilation_unit::{CompilationUnit, Item, Package};
use crate::parser::control::{Catch, Handled, If, Resources, Simple};
use crate::parser::creators::ArrayInitializer;
use crate::parser::declarations::{
    Body, Declarator as TypedDeclarator, Field, Initializer, LocalDeclarators, Member, Method,
    Parameter, Returns,
};
use crate::parser::grammar::Lexeme;
use crate::parser::modifiers::{Annotation, ElementValue, Modifier};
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
use crate::parser::units::{Import, ImportTail};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Declaration {
    Local,
    Field,
    Parameter,
}

#[derive(Clone, Copy)]
pub(super) enum Annotated<'a> {
    Node(&'a Node),
    Typed(&'a Annotation, &'a Node),
}

impl<'a> From<&'a Node> for Annotated<'a> {
    fn from(annotation: &'a Node) -> Self {
        Annotated::Node(annotation)
    }
}

impl<'a> From<(&'a Annotation, &'a Node)> for Annotated<'a> {
    fn from((annotation, node): (&'a Annotation, &'a Node)) -> Self {
        Annotated::Typed(annotation, node)
    }
}

#[derive(Clone, Copy)]
enum ModifierItem<'a> {
    Token(&'a Token),
    Annotation(Annotated<'a>),
}

pub(super) const NODE: for<'n> fn(&'n Element) -> Option<&'n Node> = |item| match item {
    Element::Node(node) => Some(node),
    Element::Token(_) => None,
};

pub(super) fn field_annotation_direction(modifiers: &Node) -> Direction {
    let vertical = modifiers.children.iter().any(|modifier| {
        matches!(modifier, Element::Node(annotation) if annotation.children.iter().any(|child| {
                matches!(child, Element::Node(arguments) if arguments.kind == NodeKind::AnnotationArguments
                    && arguments.children.iter().any(|value| matches!(value, Element::Node(_))))
            }))
    });
    match vertical {
        true => Direction::Vertical,
        false => Direction::Horizontal,
    }
}

fn optional(rest: &[Element], kind: NodeKind) -> (Option<&Node>, &[Element]) {
    match rest {
        [Element::Node(node), tail @ ..] if node.kind == kind => (Some(node), tail),
        rest => (None, rest),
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
    Compact(&'a [Modifier], Option<&'a TypeParameters>, &'a Block),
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
                block,
                ..
            } => BodyMember::Compact(&modifiers.modifiers, parameters.as_deref(), block),
        }
    }
}

enum UnitItem<'a> {
    Member(BodyMember<'a>),
    Emitted(&'a Item),
}

fn unit_item(implicit: bool, item: &Item) -> UnitItem<'_> {
    match (implicit, item) {
        (true, Item::Empty(semicolon)) => UnitItem::Member(BodyMember::Empty(semicolon)),
        (true, Item::Declaration(declaration)) => UnitItem::Member(BodyMember::Type(declaration)),
        (_, Item::Member(member)) => UnitItem::Member(match &**member {
            Member::Method(method) => BodyMember::Method(method, Appended::Twice),
            member => BodyMember::from(member),
        }),
        (_, _) => UnitItem::Emitted(item),
    }
}

struct Declarator<'a> {
    name: &'a Token,
    dims: &'a [Element],
    initializer: Option<(&'a Token, &'a Node)>,
}

fn declarator(node: &Node) -> Result<Declarator<'_>, Unformatted> {
    let [Element::Token(name), rest @ ..] = node.children.as_slice() else {
        return Err(Unformatted::Deferred);
    };
    let (dims, initializer) = match rest {
        [dims @ .., Element::Token(equals), Element::Node(value)] => (dims, Some((equals, value))),
        dims => (dims, None),
    };
    Ok(Declarator {
        name,
        dims,
        initializer,
    })
}

impl<'a> Visitor<'a> {
    pub fn compilation_unit(
        &mut self,
        typed: &'a CompilationUnit,
        unit: &'a Node,
    ) -> Result<(), Unformatted> {
        self.markdown_javadoc(unit)?;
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
        let mut emitted: Vec<(usize, &'a Item, &'a Node)> = Vec::new();
        for &(index, item, node) in &items {
            match unit_item(implicit, item) {
                UnitItem::Member(member) => members.push((member, node)),
                UnitItem::Emitted(item) => emitted.push((index, item, node)),
            }
        }
        for (index, item, node) in emitted {
            let after_first = packaged > 0 || index > 0;
            match item {
                Item::Import { keyword, body } => {
                    let after_import =
                        index > 0 && matches!(typed.items[index - 1], Item::Import { .. });
                    if after_first && !after_import {
                        self.builder.add(Op::BlankLine(BlankLine::Yes))?;
                    }
                    self.builder.add(Op::BlankLine(BlankLine::Preserve))?;
                    self.import(keyword, body)?;
                }
                Item::Declaration(declaration) => {
                    if after_first {
                        self.builder.add(Op::BlankLine(BlankLine::Yes))?;
                    }
                    self.type_declaration(declaration, node)?;
                }
                Item::Empty(_) | Item::Module(_) | Item::Member(_) => {
                    if after_first {
                        self.builder.add(Op::BlankLine(BlankLine::Yes))?;
                    }
                    self.scan(node)?;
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

    fn markdown_javadoc(&mut self, node: &Node) -> Result<(), Unformatted> {
        let mut pending: Vec<&Element> = node.children.iter().rev().collect();
        let mut start = None;
        while let (None, Some(element)) = (start, pending.pop()) {
            match element {
                Element::Token(token) => start = Some(token.start),
                Element::Node(child) => pending.extend(child.children.iter().rev()),
            }
        }
        let tokens = &self.builder.input.tokens;
        let javadoc = start
            .and_then(|start| {
                let index = tokens.partition_point(|token| token.tok.position < start);
                tokens
                    .get(index)
                    .filter(|token| token.tok.position == start)
            })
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

    pub(super) fn split_modifiers(&self, modifiers: &'a Node) -> (&'a [Element], Vec<&'a Node>) {
        let items = modifiers.children.as_slice();
        let suffix = items
            .iter()
            .rev()
            .take_while(|item| {
                if let Element::Node(annotation) = item
                    && annotation.kind == NodeKind::Annotation
                    && let Some(Element::Node(name)) = annotation.children.get(1)
                    && let [Element::Token(simple)] = name.children.as_slice()
                {
                    self.type_annotations
                        .contains(&self.source[simple.start..simple.end])
                } else {
                    false
                }
            })
            .count();
        let (declaration, annotations) = items.split_at(items.len() - suffix);
        let annotations = annotations.iter().filter_map(NODE).collect();
        (declaration, annotations)
    }

    pub(super) fn inline_annotations<A>(&mut self, annotations: &[A]) -> Result<(), Unformatted>
    where
        A: Copy + Into<Annotated<'a>>,
    {
        for (index, annotation) in annotations.iter().enumerate() {
            if index > 0 {
                self.builder.add(FILL_SPACE)?;
            }
            self.annotated((*annotation).into())?;
        }
        Ok(())
    }

    fn vertical_annotations<A>(&mut self, annotations: &[A]) -> Result<(), Unformatted>
    where
        A: Copy + Into<Annotated<'a>>,
    {
        for annotation in annotations {
            self.builder.add(FORCED)?;
            self.annotated((*annotation).into())?;
            self.builder.add(FORCED)?;
        }
        Ok(())
    }

    fn annotated(&mut self, annotation: Annotated<'a>) -> Result<(), Unformatted> {
        match annotation {
            Annotated::Node(node) => self.annotation(node),
            Annotated::Typed(annotation, node) => self.typed_annotation(annotation, node),
        }
    }

    pub(super) fn modifiers(
        &mut self,
        modifiers: &'a Node,
        direction: Direction,
        tag: Option<super::super::doc::BreakTag>,
    ) -> Result<Vec<&'a Node>, Unformatted> {
        let (declaration, annotations) = self.split_modifiers(modifiers);
        let items: Vec<ModifierItem<'a>> = declaration
            .iter()
            .map(|child| match child {
                Element::Token(token) => ModifierItem::Token(token),
                Element::Node(annotation) => ModifierItem::Annotation(annotation.into()),
            })
            .collect();
        self.declaration_modifiers(&items, direction, tag)?;
        Ok(annotations)
    }

    pub(super) fn typed_modifiers(
        &mut self,
        typed: &'a [Modifier],
        modifiers: &'a Node,
        direction: Direction,
        tag: Option<super::super::doc::BreakTag>,
    ) -> Result<Vec<(&'a Annotation, &'a Node)>, Unformatted> {
        let (declaration, annotations) = self.split_modifiers(modifiers);
        let (typed_declaration, typed_annotations) = typed
            .get(..modifiers.children.len())
            .ok_or(Unformatted::Deferred)?
            .split_at(declaration.len());
        let items: Vec<ModifierItem<'a>> = typed_declaration
            .iter()
            .zip(declaration)
            .map(|pair| match pair {
                (Modifier::Keyword(keyword), Element::Token(_)) => {
                    Ok(ModifierItem::Token(&keyword.token))
                }
                (Modifier::Annotation(annotation), Element::Node(node)) => {
                    Ok(ModifierItem::Annotation((annotation.as_ref(), node).into()))
                }
                _ => Err(Unformatted::Deferred),
            })
            .collect::<Result<_, _>>()?;
        let paired: Vec<(&'a Annotation, &'a Node)> = typed_annotations
            .iter()
            .zip(annotations)
            .map(|pair| match pair {
                (Modifier::Annotation(annotation), node) => Ok((annotation.as_ref(), node)),
                (Modifier::Keyword(_), _) => Err(Unformatted::Deferred),
            })
            .collect::<Result<_, _>>()?;
        self.declaration_modifiers(&items, direction, tag)?;
        Ok(paired)
    }

    fn declaration_modifiers(
        &mut self,
        items: &[ModifierItem<'a>],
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
        while let Some(ModifierItem::Annotation(annotation)) = items.get(index) {
            if index > 0 {
                self.builder.add(separator.clone())?;
            }
            self.annotated(*annotation)?;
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
                ModifierItem::Token(token) if &self.source[token.start..token.end] == "non" => {
                    for part in items.get(index..index + 3).ok_or(Unformatted::Deferred)? {
                        let ModifierItem::Token(part) = part else {
                            return Err(Unformatted::Deferred);
                        };
                        self.token(part, ZERO, None)?;
                    }
                    index += 3;
                }
                ModifierItem::Token(token) => {
                    self.token(token, ZERO, None)?;
                    index += 1;
                }
                ModifierItem::Annotation(annotation) => {
                    self.annotated(*annotation)?;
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

    pub(super) fn annotation(&mut self, annotation: &'a Node) -> Result<(), Unformatted> {
        self.sync(annotation)?;
        match annotation.children.as_slice() {
            [Element::Token(at), Element::Node(name)] => {
                self.builder.add(OPEN_ZERO)?;
                self.token(at, ZERO, None)?;
                self.qualified_name(name)?;
                self.builder.add(CLOSE)
            }
            [
                Element::Token(at),
                Element::Node(name),
                Element::Node(arguments),
            ] => {
                let values: Vec<&Node> = arguments
                    .children
                    .iter()
                    .filter_map(|child| match child {
                        Element::Node(node) => Some(node),
                        Element::Token(_) => None,
                    })
                    .collect();
                let (Some(Element::Token(open)), Some(Element::Token(close))) =
                    (arguments.children.first(), arguments.children.last())
                else {
                    return Err(Unformatted::Deferred);
                };
                match values.as_slice() {
                    [] => {
                        self.builder.add(OPEN_ZERO)?;
                        self.token(at, ZERO, None)?;
                        self.qualified_name(name)?;
                        self.token(open, ZERO, None)?;
                        self.token(close, ZERO, None)?;
                        self.builder.add(CLOSE)
                    }
                    [value] if value.kind != NodeKind::ElementValuePair => {
                        let array = value.kind == NodeKind::ElementValueArray;
                        match array {
                            true => self.builder.add(OPEN_ZERO)?,
                            false => self.builder.add(OPEN_PLUS_FOUR)?,
                        }
                        self.token(at, ZERO, None)?;
                        self.qualified_name(name)?;
                        self.token(open, ZERO, None)?;
                        if !array {
                            self.builder.add(BREAK)?;
                        }
                        self.element(value, Some(1))?;
                        self.builder.add(CLOSE)?;
                        self.token(close, ZERO, None)
                    }
                    _ => {
                        let has_array = values.iter().any(|value| {
                            value.kind == NodeKind::ElementValuePair
                                && matches!(
                                    value.children.last(),
                                    Some(Element::Node(Node {
                                        kind: NodeKind::ElementValueArray,
                                        ..
                                    }))
                                )
                        });
                        self.builder.add(OPEN_ZERO)?;
                        self.token(at, ZERO, None)?;
                        self.qualified_name(name)?;
                        self.builder.add(OPEN_PLUS_FOUR)?;
                        self.token(open, ZERO, None)?;
                        self.builder.add(BREAK)?;
                        for child in &arguments.children[1..arguments.children.len() - 1] {
                            match child {
                                Element::Token(comma) => {
                                    self.token(comma, ZERO, None)?;
                                    match has_array {
                                        true => self.builder.add(FORCED)?,
                                        false => self.builder.add(SPACE_BREAK)?,
                                    }
                                }
                                Element::Node(pair) if pair.kind == NodeKind::ElementValuePair => {
                                    self.sync(pair)?;
                                    let [
                                        Element::Token(key),
                                        Element::Token(equals),
                                        Element::Node(value),
                                    ] = pair.children.as_slice()
                                    else {
                                        return Err(Unformatted::Deferred);
                                    };
                                    let array = value.kind == NodeKind::ElementValueArray;
                                    match array {
                                        true => self.builder.add(OPEN_ZERO)?,
                                        false => self.builder.add(OPEN_PLUS_FOUR)?,
                                    }
                                    self.token(key, ZERO, None)?;
                                    self.builder.add(SPACE)?;
                                    self.token(equals, ZERO, None)?;
                                    match array {
                                        true => self.builder.add(SPACE)?,
                                        false => self.builder.add(SPACE_BREAK)?,
                                    }
                                    self.element(value, Some(1))?;
                                    self.builder.add(CLOSE)?;
                                }
                                Element::Node(value) => self.element(value, Some(1))?,
                            }
                        }
                        self.token(close, ZERO, None)?;
                        self.builder.add(CLOSE)?;
                        self.builder.add(CLOSE)
                    }
                }
            }
            _ => Err(Unformatted::Deferred),
        }
    }

    fn type_declaration(
        &mut self,
        typed: &'a TypeDeclaration,
        node: &'a Node,
    ) -> Result<(), Unformatted> {
        self.markdown_javadoc(node)?;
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
                    self.typed_clause(clause, clause_node, |visitor, _, name| visitor.scan(name))?;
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
                    self.typed_clause(clause, clause_node, |visitor, _, name| visitor.scan(name))?;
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
        self.markdown_javadoc(node)?;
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
            self.sync(parameter_node)?;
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
                    self.sync(node)?;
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
                BodyMember::Compact(modifiers, parameters, block) => {
                    let gets_blank = self.member_blank_line(false, last, first_blank_line)?;
                    self.sync(node)?;
                    self.typed_compact(modifiers, parameters, block, node)?;
                    Ok(Some(gets_blank))
                }
            })?;
        self.builder.add(FORCED)?;
        self.builder.add(CLOSE)?;
        self.builder.add(FORCED)
    }

    pub(super) fn class_declaration(&mut self, node: &'a Node) -> Result<(), Unformatted> {
        self.markdown_javadoc(node)?;
        let [
            Element::Node(modifiers),
            Element::Token(keyword),
            Element::Token(name),
            rest @ ..,
        ] = node.children.as_slice()
        else {
            return Err(Unformatted::Deferred);
        };
        let (type_parameters, rest) = optional(rest, NodeKind::TypeParameters);
        let (extends, rest) = optional(rest, NodeKind::ExtendsClause);
        let (implements, rest) = optional(rest, NodeKind::ImplementsClause);
        let (permits, rest) = optional(rest, NodeKind::PermitsClause);
        let [Element::Node(body)] = rest else {
            return Err(Unformatted::Deferred);
        };
        let (superclass, interfaces) = match keyword.kind == TokenKind::Keyword(Keyword::Interface)
        {
            true => (None, extends),
            false => (extends, implements),
        };
        let annotations = self.modifiers(modifiers, Direction::Vertical, None)?;
        self.vertical_annotations(&annotations)?;
        self.token(keyword, ZERO, None)?;
        self.builder.add(SPACE)?;
        self.token(name, ZERO, None)?;
        if let Some(Element::Token(open)) = type_parameters.and_then(|tp| tp.children.first()) {
            self.token(open, ZERO, None)?;
        }
        self.builder.add(OPEN_PLUS_FOUR)?;
        if let Some(type_parameters) = type_parameters {
            let indent = match (superclass, interfaces, permits) {
                (None, None, None) => ZERO,
                _ => PLUS_FOUR,
            };
            self.type_parameters_rest(type_parameters, indent)?;
        }
        if let Some(clause) = superclass {
            let [Element::Token(keyword), Element::Node(ty)] = clause.children.as_slice() else {
                return Err(Unformatted::Deferred);
            };
            self.builder.add(FILL_SPACE)?;
            self.token(keyword, ZERO, None)?;
            self.builder.add(SPACE)?;
            self.scan(ty)?;
        }
        for clause in [interfaces, permits].into_iter().flatten() {
            self.type_clause(clause)?;
        }
        self.builder.add(CLOSE)?;
        self.class_body(body)
    }

    fn type_clause(&mut self, clause: &'a Node) -> Result<(), Unformatted> {
        let types = clause.children.iter().filter_map(NODE).count();
        self.builder.add(FILL_SPACE)?;
        match types > 1 {
            true => self.builder.add(OPEN_PLUS_FOUR)?,
            false => self.builder.add(OPEN_ZERO)?,
        }
        for (index, child) in clause.children.iter().enumerate() {
            match child {
                Element::Token(keyword) if index == 0 => {
                    self.token(keyword, ZERO, None)?;
                    self.builder.add(SPACE)?;
                }
                Element::Token(comma) => {
                    self.token(comma, ZERO, None)?;
                    self.builder.add(SPACE_BREAK)?;
                }
                Element::Node(ty) => self.scan(ty)?,
            }
        }
        self.builder.add(CLOSE)
    }

    pub(super) fn record_declaration(&mut self, node: &'a Node) -> Result<(), Unformatted> {
        self.markdown_javadoc(node)?;
        let [
            Element::Node(modifiers),
            Element::Token(keyword),
            Element::Token(name),
            rest @ ..,
        ] = node.children.as_slice()
        else {
            return Err(Unformatted::Deferred);
        };
        let (type_parameters, rest) = optional(rest, NodeKind::TypeParameters);
        let [Element::Node(header), rest @ ..] = rest else {
            return Err(Unformatted::Deferred);
        };
        let (implements, rest) = optional(rest, NodeKind::ImplementsClause);
        let [Element::Node(body)] = rest else {
            return Err(Unformatted::Deferred);
        };
        let [Element::Token(open), components @ .., Element::Token(close)] =
            header.children.as_slice()
        else {
            return Err(Unformatted::Deferred);
        };
        let annotations = self.modifiers(modifiers, Direction::Vertical, None)?;
        self.vertical_annotations(&annotations)?;
        self.token(keyword, ZERO, None)?;
        self.builder.add(SPACE)?;
        self.token(name, ZERO, None)?;
        if let Some(Element::Token(angle)) = type_parameters.and_then(|tp| tp.children.first()) {
            self.token(angle, ZERO, None)?;
        }
        self.builder.add(OPEN_PLUS_FOUR)?;
        if let Some(type_parameters) = type_parameters {
            let indent = match implements {
                Some(_) => PLUS_FOUR,
                None => ZERO,
            };
            self.type_parameters_rest(type_parameters, indent)?;
        }
        self.token(open, ZERO, None)?;
        if !components.is_empty() {
            self.builder.add(FILL)?;
            self.formals(components)?;
        }
        self.token(close, ZERO, None)?;
        if let Some(clause) = implements {
            self.type_clause(clause)?;
        }
        self.builder.add(CLOSE)?;
        self.class_body(body)
    }

    pub(super) fn module_declaration(&mut self, node: &'a Node) -> Result<(), Unformatted> {
        self.markdown_javadoc(node)?;
        let [Element::Node(modifiers), rest @ ..] = node.children.as_slice() else {
            return Err(Unformatted::Deferred);
        };
        let (open, rest) = match rest {
            [Element::Token(open), rest @ ..] if &self.source[open.start..open.end] == "open" => {
                (Some(open), rest)
            }
            rest => (None, rest),
        };
        let [
            Element::Token(keyword),
            Element::Node(name),
            Element::Token(left),
            directives @ ..,
            Element::Token(right),
        ] = rest
        else {
            return Err(Unformatted::Deferred);
        };
        for annotation in modifiers.children.iter().filter_map(NODE) {
            self.annotation(annotation)?;
            self.builder.add(FORCED)?;
        }
        if let Some(open) = open {
            self.token(open, ZERO, None)?;
            self.builder.add(SPACE)?;
        }
        self.token(keyword, ZERO, None)?;
        self.builder.add(SPACE)?;
        self.qualified_name(name)?;
        self.builder.add(SPACE)?;
        if directives.is_empty() {
            self.token(left, ZERO, Some(PLUS_TWO))?;
            self.builder.add(Op::BlankLine(BlankLine::No))?;
            return self.token(right, PLUS_TWO, None);
        }
        self.builder.add(OPEN_PLUS_TWO)?;
        self.token(left, ZERO, None)?;
        self.builder.add(FORCED)?;
        let mut previous: Option<&str> = None;
        for directive in directives.iter().filter_map(NODE) {
            let Some(Element::Token(word)) = directive.children.first() else {
                return Err(Unformatted::Deferred);
            };
            let kind = &self.source[word.start..word.end];
            let blank = match previous {
                Some(previous) if previous != kind => BlankLine::Yes,
                Some(_) | None => BlankLine::No,
            };
            self.builder.add(Op::BlankLine(blank))?;
            self.builder.add(FORCED)?;
            self.directive(directive)?;
            previous = Some(kind);
        }
        self.builder.add(CLOSE)?;
        self.builder.add(FORCED)?;
        self.token(right, ZERO, None)
    }

    fn directive(&mut self, directive: &'a Node) -> Result<(), Unformatted> {
        let [Element::Token(word), middle @ .., Element::Token(semicolon)] =
            directive.children.as_slice()
        else {
            return Err(Unformatted::Deferred);
        };
        self.token(word, ZERO, None)?;
        self.builder.add(SPACE)?;
        let separator = middle.iter().position(|element| match element {
            Element::Token(token) => matches!(&self.source[token.start..token.end], "to" | "with"),
            Element::Node(_) => false,
        });
        let (head, items) = middle.split_at(separator.unwrap_or(middle.len()));
        for element in head {
            match element {
                Element::Token(modifier) => {
                    self.token(modifier, ZERO, None)?;
                    self.builder.add(SPACE)?;
                }
                Element::Node(name) => self.qualified_name(name)?,
            }
        }
        let Some((Element::Token(separator), items)) = items.split_first() else {
            return self.token(semicolon, ZERO, None);
        };
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.builder.add(SPACE)?;
        self.token(separator, ZERO, None)?;
        self.builder.add(FORCED)?;
        for item in items {
            match item {
                Element::Token(comma) => {
                    self.token(comma, ZERO, None)?;
                    self.builder.add(FORCED)?;
                }
                Element::Node(name) => self.qualified_name(name)?,
            }
        }
        self.token(semicolon, ZERO, None)?;
        self.builder.add(CLOSE)
    }

    pub(super) fn class_body(&mut self, body: &'a Node) -> Result<(), Unformatted> {
        let [Element::Token(open), members @ .., Element::Token(close)] = body.children.as_slice()
        else {
            return Err(Unformatted::Deferred);
        };
        let mut nodes = Vec::new();
        for member in members {
            let Element::Node(member) = member else {
                return Err(Unformatted::Deferred);
            };
            nodes.push(member);
        }
        self.builder.add(SPACE)?;
        self.token(open, ZERO, Some(PLUS_TWO))?;
        match nodes.is_empty() {
            true => {
                self.builder.add(Op::BlankLine(BlankLine::No))?;
                self.builder.add(OPEN_ZERO)?;
            }
            false => {
                self.builder.add(OPEN_ZERO)?;
                self.members(&nodes, |_| Some(BlankLine::Preserve))?;
                self.builder.add(Op::BlankLine(BlankLine::No))?;
            }
        }
        self.token(close, PLUS_TWO, None)?;
        self.builder.add(CLOSE)
    }

    pub(super) fn type_parameters_rest(
        &mut self,
        type_parameters: &'a Node,
        plus_indent: Indent,
    ) -> Result<(), Unformatted> {
        self.builder.add(Op::Open(plus_indent))?;
        self.builder.add(BREAK)?;
        self.builder.add(OPEN_ZERO)?;
        for child in type_parameters.children.iter().skip(1) {
            match child {
                Element::Token(comma) if comma.kind == TokenKind::Punct(Punct::Comma) => {
                    self.token(comma, ZERO, None)?;
                    self.builder.add(SPACE_BREAK)?;
                }
                Element::Token(close) => self.token(close, ZERO, None)?,
                Element::Node(parameter) => {
                    self.sync(parameter)?;
                    let [Element::Node(modifiers), Element::Token(name), bound @ ..] =
                        parameter.children.as_slice()
                    else {
                        return Err(Unformatted::Deferred);
                    };
                    self.builder.add(OPEN_ZERO)?;
                    for (index, annotation) in modifiers.children.iter().enumerate() {
                        let Element::Node(annotation) = annotation else {
                            return Err(Unformatted::Deferred);
                        };
                        if index > 0 {
                            self.builder.add(FILL_SPACE)?;
                        }
                        self.annotation(annotation)?;
                    }
                    if !modifiers.children.is_empty() {
                        self.builder.add(FILL_SPACE)?;
                    }
                    self.token(name, ZERO, None)?;
                    if let [Element::Node(bound)] = bound {
                        let [Element::Token(extends), types @ ..] = bound.children.as_slice()
                        else {
                            return Err(Unformatted::Deferred);
                        };
                        self.builder.add(SPACE)?;
                        self.token(extends, ZERO, None)?;
                        self.builder.add(OPEN_PLUS_FOUR)?;
                        self.builder.add(SPACE_BREAK)?;
                        self.builder.add(OPEN_PLUS_FOUR)?;
                        for child in types {
                            match child {
                                Element::Token(amp) => {
                                    self.builder.add(FILL_SPACE)?;
                                    self.token(amp, ZERO, None)?;
                                    self.builder.add(SPACE)?;
                                }
                                Element::Node(ty) => self.scan(ty)?,
                            }
                        }
                        self.builder.add(CLOSE)?;
                        self.builder.add(CLOSE)?;
                    }
                    self.builder.add(CLOSE)?;
                }
            }
        }
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)
    }

    fn members(
        &mut self,
        members: &[&'a Node],
        first_blank_line: fn(bool) -> Option<BlankLine>,
    ) -> Result<(), Unformatted> {
        self.builder.add(OPEN_PLUS_TWO)?;
        let mut first = true;
        let mut last_got_blank = false;
        for member in members {
            self.builder.add(FORCED)?;
            if member.kind == NodeKind::EmptyDecl {
                for semicolon in &member.children {
                    let Element::Token(semicolon) = semicolon else {
                        return Err(Unformatted::Deferred);
                    };
                    self.token(semicolon, ZERO, None)?;
                }
                continue;
            }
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
            let gets_blank = member.kind != NodeKind::FieldDecl || javadoc;
            let blank_line = match first {
                true => first_blank_line(gets_blank),
                false => (gets_blank || last_got_blank).then_some(BlankLine::Yes),
            };
            if let Some(blank_line) = blank_line {
                self.builder.add(Op::BlankLine(blank_line))?;
            }
            if member.kind == NodeKind::FieldDecl {
                let Some(Element::Node(modifiers)) = member.children.first() else {
                    return Err(Unformatted::Deferred);
                };
                self.sync(member)?;
                self.variables(
                    member,
                    Declaration::Field,
                    field_annotation_direction(modifiers),
                )?;
            } else {
                self.scan(member)?;
            }
            first = false;
            last_got_blank = gets_blank;
        }
        self.builder.add(FORCED)?;
        self.builder.add(CLOSE)?;
        self.builder.add(FORCED)
    }

    pub(super) fn initializer(&mut self, node: &'a Node) -> Result<(), Unformatted> {
        let [Element::Node(modifiers), Element::Node(block)] = node.children.as_slice() else {
            return Err(Unformatted::Deferred);
        };
        for modifier in &modifiers.children {
            let Element::Token(modifier) = modifier else {
                return Err(Unformatted::Deferred);
            };
            self.token(modifier, ZERO, None)?;
            self.builder.add(SPACE)?;
        }
        self.block(block, Collapse::Never, BlankLine::No, BlankLine::No)
    }

    pub(super) fn enum_declaration(&mut self, node: &'a Node) -> Result<(), Unformatted> {
        self.markdown_javadoc(node)?;
        let [
            Element::Node(modifiers),
            Element::Token(keyword),
            Element::Token(name),
            rest @ ..,
        ] = node.children.as_slice()
        else {
            return Err(Unformatted::Deferred);
        };
        let (implements, body) = match rest {
            [Element::Node(body)] => (None, body),
            [Element::Node(implements), Element::Node(body)]
                if implements.kind == NodeKind::ImplementsClause =>
            {
                (Some(implements), body)
            }
            _ => return Err(Unformatted::Deferred),
        };
        let [Element::Token(open), entries @ .., Element::Token(close)] = body.children.as_slice()
        else {
            return Err(Unformatted::Deferred);
        };
        let mut constants = Vec::new();
        let mut commas = Vec::new();
        let mut semicolon = None;
        let mut members = Vec::new();
        for entry in entries {
            match (entry, semicolon) {
                (Element::Node(constant), None) => constants.push(constant),
                (Element::Token(token), None) if token.kind == TokenKind::Punct(Punct::Comma) => {
                    commas.push(token);
                }
                (Element::Token(token), None) => semicolon = Some(token),
                (Element::Node(member), Some(_)) => members.push(member),
                (Element::Token(_), Some(_)) => return Err(Unformatted::Deferred),
            }
        }
        self.builder.add(OPEN_ZERO)?;
        let annotations = self.modifiers(modifiers, Direction::Vertical, None)?;
        self.vertical_annotations(&annotations)?;
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.token(keyword, ZERO, None)?;
        self.builder.add(SPACE_BREAK)?;
        self.token(name, ZERO, None)?;
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        if let Some(implements) = implements {
            let [Element::Token(keyword), types @ ..] = implements.children.as_slice() else {
                return Err(Unformatted::Deferred);
            };
            self.builder.add(OPEN_PLUS_FOUR)?;
            self.builder.add(SPACE_BREAK)?;
            self.builder.add(OPEN_PLUS_FOUR)?;
            self.token(keyword, ZERO, None)?;
            self.builder.add(SPACE_BREAK)?;
            self.builder.add(OPEN_ZERO)?;
            for child in types {
                match child {
                    Element::Token(comma) => {
                        self.token(comma, ZERO, None)?;
                        self.builder.add(FILL_SPACE)?;
                    }
                    Element::Node(ty) => self.scan(ty)?,
                }
            }
            self.builder.add(CLOSE)?;
            self.builder.add(CLOSE)?;
            self.builder.add(CLOSE)?;
        }
        self.builder.add(SPACE)?;
        self.token(open, ZERO, Some(PLUS_TWO))?;
        match (constants.is_empty() && members.is_empty(), semicolon) {
            (true, Some(_) | None) => {
                self.builder.add(OPEN_ZERO)?;
                self.builder.add(Op::BlankLine(BlankLine::No))?;
                self.token(close, ZERO, None)?;
                self.builder.add(CLOSE)
            }
            (false, semicolon) => {
                self.builder.add(OPEN_PLUS_TWO)?;
                self.builder.add(Op::BlankLine(BlankLine::No))?;
                self.builder.add(FORCED)?;
                self.builder.add(OPEN_ZERO)?;
                for (index, constant) in constants.iter().enumerate() {
                    if let Some(comma) = index.checked_sub(1).and_then(|i| commas.get(i)) {
                        self.token(comma, ZERO, None)?;
                        self.builder.add(FORCED)?;
                        self.builder.add(Op::BlankLine(BlankLine::Preserve))?;
                    }
                    self.enum_constant(constant)?;
                }
                let trailing = match constants.len() {
                    0 => commas.first(),
                    count => commas.get(count - 1),
                };
                if let Some(comma) = trailing {
                    self.token(comma, ZERO, None)?;
                    self.builder.add(FORCED)?;
                }
                self.builder.add(CLOSE)?;
                self.builder.add(CLOSE)?;
                if let Some(semicolon) = semicolon {
                    self.builder.add(OPEN_PLUS_TWO)?;
                    self.builder.add(Op::Fence)?;
                    self.token(semicolon, ZERO, None)?;
                    self.builder.add(FORCED)?;
                    self.builder.add(CLOSE)?;
                }
                self.builder.add(OPEN_ZERO)?;
                if !members.is_empty() {
                    self.members(&members, |gets_blank| gets_blank.then_some(BlankLine::Yes))?;
                }
                self.builder.add(FORCED)?;
                self.builder.add(Op::BlankLine(BlankLine::No))?;
                self.token(close, PLUS_TWO, None)?;
                self.builder.add(CLOSE)
            }
        }
    }

    fn enum_constant(&mut self, constant: &'a Node) -> Result<(), Unformatted> {
        self.markdown_javadoc(constant)?;
        let [Element::Node(modifiers), Element::Token(name), rest @ ..] =
            constant.children.as_slice()
        else {
            return Err(Unformatted::Deferred);
        };
        for annotation in &modifiers.children {
            let Element::Node(annotation) = annotation else {
                return Err(Unformatted::Deferred);
            };
            self.annotation(annotation)?;
            self.builder.add(FORCED)?;
        }
        self.token(name, ZERO, None)?;
        let bodied = rest.iter().any(|part| {
            matches!(
                part,
                Element::Node(Node {
                    kind: NodeKind::ClassBody,
                    ..
                })
            )
        });
        for part in rest {
            let Element::Node(part) = part else {
                return Err(Unformatted::Deferred);
            };
            if part.kind == NodeKind::ClassBody {
                self.class_body(part)?;
            } else if part.children.len() == 2 {
                for paren in &part.children {
                    let Element::Token(paren) = paren else {
                        return Err(Unformatted::Deferred);
                    };
                    self.token(paren, ZERO, None)?;
                }
            } else {
                let argued = Argued::Node(part);
                if bodied {
                    self.do_not_hug(&argued)?;
                }
                self.arguments(&argued, PLUS_FOUR, ZERO)?;
            }
        }
        Ok(())
    }

    pub(super) fn annotation_type(&mut self, node: &'a Node) -> Result<(), Unformatted> {
        self.markdown_javadoc(node)?;
        let [
            Element::Node(modifiers),
            Element::Token(at),
            Element::Token(keyword),
            Element::Token(name),
            Element::Node(body),
        ] = node.children.as_slice()
        else {
            return Err(Unformatted::Deferred);
        };
        self.builder.add(OPEN_ZERO)?;
        let annotations = self.modifiers(modifiers, Direction::Vertical, None)?;
        self.vertical_annotations(&annotations)?;
        self.builder.add(OPEN_ZERO)?;
        self.token(at, ZERO, None)?;
        self.token(keyword, ZERO, None)?;
        self.builder.add(SPACE_BREAK)?;
        self.token(name, ZERO, None)?;
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        self.class_body(body)
    }

    pub(super) fn formals(&mut self, formals: &'a [Element]) -> Result<(), Unformatted> {
        self.builder.add(OPEN_ZERO)?;
        let mut first = true;
        let mut iter = formals.iter().peekable();
        while let Some(formal) = iter.next() {
            let Element::Node(formal) = formal else {
                return Err(Unformatted::Deferred);
            };
            let comma = match iter.peek() {
                Some(Element::Token(comma)) => {
                    iter.next();
                    Some(comma)
                }
                Some(Element::Node(_)) | None => None,
            };
            if !first {
                self.builder.add(SPACE_BREAK)?;
            }
            let [Element::Node(modifiers), Element::Node(ty), rest @ ..] =
                formal.children.as_slice()
            else {
                return Err(Unformatted::Deferred);
            };
            let (varargs, name, dims) = match rest {
                [Element::Token(varargs), Element::Token(name), dims @ ..]
                    if varargs.kind == TokenKind::Punct(Punct::Ellipsis) =>
                {
                    (Some(varargs), name, dims)
                }
                [Element::Token(name), dims @ ..] => (None, name, dims),
                _ => return Err(Unformatted::Deferred),
            };
            if !matches!(
                formal.kind,
                NodeKind::FormalParameter | NodeKind::RecordComponent
            ) {
                return Err(Unformatted::Deferred);
            }
            self.sync(formal)?;
            self.declare_one(
                Declaration::Parameter,
                Direction::Horizontal,
                Some(modifiers),
                ty,
                varargs,
                name,
                dims,
                None,
                comma,
            )?;
            first = false;
        }
        self.builder.add(CLOSE)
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
            self.sync(parameter_node)?;
            self.typed_parameter(parameter.into(), parameter_node, comma)?;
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
                .split_modifiers(modifiers)
                .0
                .iter()
                .filter_map(NODE)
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
                (DeclaredType::Void { .. }, _) => {
                    self.scan(ty_node)?;
                    self.builder.add(OPEN_PLUS_FOUR)?;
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
            self.markdown_javadoc(node)?;
        }
        for (modifiers, ty) in nodes
            .iter()
            .copied()
            .zip(nodes.iter().copied().skip(1))
            .take(1)
        {
            let direction = field_annotation_direction(modifiers);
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
                    self.sync(node)?;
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
        self.sync(node)?;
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
                    self.sync(block)?;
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
                    self.sync(variable)?;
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
        let parameter = &clause.children[2..clause.children.len() - 2];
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
                        self.sync_start(parameter)?;
                        self.typed_declared(Declared {
                            kind: Declaration::Local,
                            modifiers: Some((
                                &catch.modifiers.modifiers,
                                modifiers,
                                field_annotation_direction(modifiers),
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
                    self.sync_start(parameter)?;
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
        self.sync(node)?;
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
                            self.sync(body_node)?;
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
                .split_modifiers(modifiers)
                .0
                .iter()
                .filter_map(NODE)
                .count()
                > 0;
            match (declaration, annotated) {
                (Declaration::Parameter, true) => self.builder.add(OPEN_PLUS_FOUR)?,
                (Declaration::Parameter | Declaration::Field | Declaration::Local, _) => {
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
            TypeOrVoid::Void { .. } => self.scan(node),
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
                    for (modifiers, fragment) in resource_node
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
                Resource::Type(_) => {
                    for expression in resource_node.children.iter().filter_map(NODE) {
                        self.scan(expression)?;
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
        self.sync(node)?;
        match statement {
            EmbeddedStatement::Simple(simple) => match simple.as_ref() {
                Simple::Block(block) => {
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
        self.sync(node)?;
        match executable {
            Executable::Expression {
                expression,
                semicolon,
            } => {
                for expression_node in node.children.iter().filter_map(NODE) {
                    self.typed_expression(&expression.0, expression_node)?;
                }
                self.token(&semicolon.token, ZERO, None)
            }
            Executable::Labeled(labeled) => {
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
        self.markdown_javadoc(node)?;
        let nodes: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
        for modifiers in nodes.iter().take(1) {
            let annotations =
                self.typed_modifiers(typed_modifiers, modifiers, Direction::Vertical, None)?;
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
        self.markdown_javadoc(node)?;
        let nodes: Vec<&'a Node> = node.children.iter().filter_map(NODE).collect();
        let of = |kind: NodeKind| {
            nodes
                .iter()
                .copied()
                .filter(move |child| child.kind == kind)
        };
        let returned: Vec<&'a Node> = nodes
            .iter()
            .copied()
            .skip(1 + method.parameters.iter().count())
            .take(match method.returns {
                Returns::Constructor => 0,
                Returns::Void { .. } | Returns::Value(_) => 1,
            })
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
                    &method.modifiers.modifiers,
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
            .map(|&ty| {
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
        for (&ty, &base) in returned.iter().zip(&bases) {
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
            match (&method.returns, own) {
                (Returns::Void { keyword, .. }, 1..) => self.token(&keyword.token, ZERO, None)?,
                (
                    Returns::Value(Type {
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
                    Returns::Value(Type {
                        base:
                            Base {
                                kind: BaseKind::Class(_),
                                ..
                            },
                        dimensions,
                    }),
                    1..,
                ) => {
                    let segments = self.segments(&base.children[own..])?;
                    self.parameterized(&segments)?;
                    self.typed_dimensions(dimensions, ty)?;
                }
                (Returns::Value(value), _) => match value.dimensions.is_empty() {
                    true => self.typed_base(&value.base, ty)?,
                    false => {
                        for base in ty.children.iter().filter_map(NODE).take(1) {
                            self.typed_base(&value.base, base)?;
                        }
                        self.typed_dimensions(&value.dimensions, ty)?;
                    }
                },
                (Returns::Constructor | Returns::Void { .. }, _) => {
                    self.typed(ty)?;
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

    pub(super) fn method(&mut self, node: &'a Node) -> Result<(), Unformatted> {
        self.markdown_javadoc(node)?;
        let [Element::Node(modifiers), rest @ ..] = node.children.as_slice() else {
            return Err(Unformatted::Deferred);
        };
        let (type_parameters, rest) = optional(rest, NodeKind::TypeParameters);
        let (return_type, rest) = match (node.kind == NodeKind::MethodDecl, rest) {
            (true, [Element::Node(return_type), tail @ ..]) => (Some(return_type), tail),
            (true, _) => return Err(Unformatted::Deferred),
            (false, rest) => (None, rest),
        };
        let (name, parameters, rest) = match (node.kind, rest) {
            (NodeKind::CompactConstructorDecl, [Element::Token(name), rest @ ..]) => {
                (name, None, rest)
            }
            (_, [Element::Token(name), Element::Node(parameters), rest @ ..]) => {
                (name, Some(parameters), rest)
            }
            _ => return Err(Unformatted::Deferred),
        };
        let dimensions = rest
            .iter()
            .take_while(|child| {
                matches!(
                    child,
                    Element::Node(Node {
                        kind: NodeKind::Dimension,
                        ..
                    })
                )
            })
            .count();
        let (dims, rest) = rest.split_at(dimensions);
        let (throws, rest) = optional(rest, NodeKind::ThrowsClause);
        let (body, default, semicolon) = match rest {
            [Element::Node(body)] if body.kind == NodeKind::Block => (Some(body), None, None),
            [Element::Node(default), Element::Token(semicolon)]
                if default.kind == NodeKind::DefaultValue =>
            {
                (None, Some(default), Some(semicolon))
            }
            [Element::Token(semicolon)] => (None, None, Some(semicolon)),
            _ => return Err(Unformatted::Deferred),
        };
        let parens = match parameters {
            Some(parameters) => {
                let [Element::Token(open), formals @ .., Element::Token(close)] =
                    parameters.children.as_slice()
                else {
                    return Err(Unformatted::Deferred);
                };
                Some((open, formals, close))
            }
            None => None,
        };
        let type_annotations = self.modifiers(modifiers, Direction::Vertical, None)?;
        let own = return_type.map_or(0, |return_type| {
            return_type
                .children
                .iter()
                .take_while(|child| {
                    matches!(
                        child,
                        Element::Node(Node {
                            kind: NodeKind::Annotation,
                            ..
                        })
                    )
                })
                .count()
        });
        let own_annotations: Vec<&'a Node> = return_type
            .into_iter()
            .flat_map(|return_type| &return_type.children[..own])
            .filter_map(NODE)
            .collect();
        let (leading, return_annotations) = match (type_parameters, return_type, own) {
            (_, None, _) => {
                self.vertical_annotations(&type_annotations)?;
                (Vec::new(), Vec::new())
            }
            (None, Some(_), _) => (Vec::new(), type_annotations),
            (Some(_), Some(_), 0) => (type_annotations, Vec::new()),
            (Some(_), Some(_), _) => (type_annotations, own_annotations),
        };
        self.builder.add(OPEN_PLUS_FOUR)?;
        let before_name = self.builder.tag();
        let before_type = self.builder.tag();
        self.builder.add(OPEN_ZERO)?;
        let mut after_first = !leading.is_empty();
        self.inline_annotations(&leading)?;
        if let Some(type_parameters) = type_parameters {
            let Some(Element::Token(angle)) = type_parameters.children.first() else {
                return Err(Unformatted::Deferred);
            };
            if after_first {
                self.builder.add(FILL_SPACE)?;
            }
            self.token(angle, ZERO, None)?;
            self.type_parameters_rest(type_parameters, PLUS_FOUR)?;
            after_first = true;
        }
        if let Some(return_type) = return_type {
            if after_first {
                self.builder.add(Op::Break {
                    mode: BreakMode::Fill,
                    flat: " ",
                    plus_indent: ZERO,
                    tag: Some(before_type),
                })?;
            }
            after_first = true;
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
            match (own, return_type.kind) {
                (0, _) => self.typed(return_type)?,
                (_, kind) => {
                    let NodeKind::ClassType = kind else {
                        return Err(Unformatted::Deferred);
                    };
                    let segments = self.segments(&return_type.children[own..])?;
                    self.parameterized(&segments)?;
                }
            }
            self.builder.add(CLOSE)?;
        }
        if after_first {
            self.builder.add(Op::Break {
                mode: BreakMode::Fill,
                flat: " ",
                plus_indent: ZERO,
                tag: Some(before_name),
            })?;
        }
        if return_type.is_none() {
            self.builder.add(OPEN_ZERO)?;
        }
        self.token(name, ZERO, None)?;
        if let Some((open, _, _)) = parens {
            self.token(open, ZERO, None)?;
        }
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
        if let Some((_, formals, close)) = parens {
            if !formals.is_empty() {
                self.builder.add(FILL)?;
                self.formals(formals)?;
            }
            self.token(close, ZERO, None)?;
        }
        self.dimensions(dims)?;
        if let Some(throws) = throws {
            let [Element::Token(keyword), types @ ..] = throws.children.as_slice() else {
                return Err(Unformatted::Deferred);
            };
            self.builder.add(FILL_SPACE)?;
            self.builder.add(OPEN_PLUS_FOUR)?;
            self.token(keyword, ZERO, None)?;
            self.builder.add(FILL_SPACE)?;
            for child in types {
                match child {
                    Element::Token(comma) => {
                        self.token(comma, ZERO, None)?;
                        self.builder.add(SPACE_BREAK)?;
                    }
                    Element::Node(ty) => self.scan(ty)?,
                }
            }
            self.builder.add(CLOSE)?;
        }
        if let Some(default) = default {
            let [Element::Token(keyword), Element::Node(value)] = default.children.as_slice()
            else {
                return Err(Unformatted::Deferred);
            };
            self.builder.add(SPACE)?;
            self.token(keyword, ZERO, None)?;
            match value.kind == NodeKind::ElementValueArray {
                true => {
                    self.builder.add(Op::Open(MINUS_FOUR))?;
                    self.builder.add(SPACE)?;
                    self.element(value, None)?;
                }
                false => {
                    self.builder.add(OPEN_ZERO)?;
                    self.builder.add(FILL_SPACE)?;
                    self.element(value, None)?;
                }
            }
            self.builder.add(CLOSE)?;
        }
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        match (body, semicolon) {
            (Some(body), _) => {
                let [Element::Token(open), statements @ .., Element::Token(close)] =
                    body.children.as_slice()
                else {
                    return Err(Unformatted::Deferred);
                };
                self.builder.add(SPACE)?;
                self.token(open, PLUS_TWO, Some(PLUS_TWO))?;
                self.builder.add(CLOSE)?;
                match statements.is_empty() {
                    true => self.builder.add(Op::BlankLine(BlankLine::No))?,
                    false => {
                        self.builder.add(OPEN_PLUS_TWO)?;
                        self.builder.add(FORCED)?;
                        self.builder.add(Op::BlankLine(BlankLine::Preserve))?;
                        self.statements(statements)?;
                        self.builder.add(CLOSE)?;
                        self.builder.add(FORCED)?;
                        self.builder.add(Op::BlankLine(BlankLine::No))?;
                    }
                }
                self.token(close, PLUS_TWO, None)
            }
            (None, Some(semicolon)) => {
                self.token(semicolon, ZERO, None)?;
                self.builder.add(CLOSE)
            }
            (None, None) => Err(Unformatted::Deferred),
        }
    }

    pub(super) fn variables(
        &mut self,
        node: &'a Node,
        declaration: Declaration,
        direction: Direction,
    ) -> Result<(), Unformatted> {
        let [declared @ .., Element::Token(semicolon)] = node.children.as_slice() else {
            return Err(Unformatted::Deferred);
        };
        if let (Declaration::Field, [_, _, Element::Node(_)]) = (&declaration, declared) {
            self.markdown_javadoc(node)?;
        }
        self.variable_list(declared, semicolon, declaration, direction)
    }

    pub(super) fn variable_list(
        &mut self,
        declared: &'a [Element],
        semicolon: &'a Token,
        declaration: Declaration,
        direction: Direction,
    ) -> Result<(), Unformatted> {
        let [
            Element::Node(modifiers),
            Element::Node(ty),
            declarators @ ..,
        ] = declared
        else {
            return Err(Unformatted::Deferred);
        };
        match declarators {
            [Element::Node(single)] => {
                let Declarator {
                    name,
                    dims,
                    initializer,
                } = declarator(single)?;
                self.declare_one(
                    declaration,
                    direction,
                    Some(modifiers),
                    ty,
                    None,
                    name,
                    dims,
                    initializer,
                    Some(semicolon),
                )
            }
            _ => {
                self.builder.add(OPEN_ZERO)?;
                let annotations = self.modifiers(modifiers, direction, None)?;
                self.inline_annotations(&annotations)?;
                if !annotations.is_empty() {
                    self.builder.add(FILL_SPACE)?;
                }
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.builder.add(OPEN_ZERO)?;
                self.typed(ty)?;
                let mut first = true;
                for child in declarators {
                    match child {
                        Element::Token(comma) => self.token(comma, ZERO, None)?,
                        Element::Node(fragment) => {
                            let Declarator {
                                name,
                                dims,
                                initializer,
                            } = declarator(fragment)?;
                            self.builder.add(SPACE_BREAK)?;
                            self.builder.add(OPEN_ZERO)?;
                            self.token(name, ZERO, None)?;
                            self.dimensions(dims)?;
                            if let Some((equals, value)) = initializer {
                                self.builder.add(SPACE)?;
                                self.token(equals, ZERO, None)?;
                                self.builder.add(OPEN_PLUS_FOUR)?;
                                self.builder.add(SPACE_BREAK)?;
                                self.scan(value)?;
                                self.builder.add(CLOSE)?;
                            }
                            self.builder.add(CLOSE)?;
                            if first {
                                self.builder.add(CLOSE)?;
                            }
                            first = false;
                        }
                    }
                }
                self.builder.add(CLOSE)?;
                self.token(semicolon, ZERO, None)?;
                self.builder.add(CLOSE)
            }
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the arguments are those of google-java-format's declareOne"
    )]
    pub(super) fn declare_one(
        &mut self,
        declaration: Declaration,
        direction: Direction,
        modifiers: Option<&'a Node>,
        ty: &'a Node,
        varargs: Option<&'a Token>,
        name: &'a Token,
        dims: &'a [Element],
        initializer: Option<(&'a Token, &'a Node)>,
        trailing: Option<&'a Token>,
    ) -> Result<(), Unformatted> {
        let type_break = self.builder.tag();
        let annotation_break = self.builder.tag();
        let field_blank_line = match declaration {
            Declaration::Field => Some(BlankLine::Conditional(vec![annotation_break])),
            Declaration::Local | Declaration::Parameter => None,
        };
        if let Some(blank_line) = field_blank_line.clone() {
            self.builder.add(Op::BlankLine(blank_line))?;
        }
        let annotated = modifiers.is_some_and(|modifiers| {
            self.split_modifiers(modifiers)
                .0
                .iter()
                .filter_map(NODE)
                .count()
                > 0
        });
        match (declaration, annotated) {
            (Declaration::Parameter, true) => self.builder.add(OPEN_PLUS_FOUR)?,
            (Declaration::Parameter | Declaration::Field | Declaration::Local, _) => {
                self.builder.add(OPEN_ZERO)?;
            }
        }
        let annotations = match modifiers {
            Some(modifiers) => self.modifiers(modifiers, direction, Some(annotation_break))?,
            None => Vec::new(),
        };
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.builder.add(OPEN_ZERO)?;
        self.builder.add(OPEN_ZERO)?;
        self.inline_annotations(&annotations)?;
        if !annotations.is_empty() {
            self.builder.add(FILL_SPACE)?;
        }
        let (base, type_dims) = match ty.kind == NodeKind::ArrayType {
            true => match ty.children.as_slice() {
                [Element::Node(base), dims @ ..] => (base, dims),
                _ => return Err(Unformatted::Deferred),
            },
            false => (ty, &[] as &[Element]),
        };
        match base.children.as_slice() {
            [Element::Token(var)]
                if base.kind == NodeKind::ClassType
                    && &self.source[var.start..var.end] == "var" =>
            {
                self.token(var, ZERO, None)?;
            }
            _ => {
                self.scan(base)?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.dimensions(type_dims)?;
                if let Some(varargs) = varargs {
                    self.builder.add(FILL)?;
                    self.token(varargs, ZERO, None)?;
                }
                self.builder.add(CLOSE)?;
            }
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
        self.token(name, ZERO, None)?;
        self.dimensions(dims)?;
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        if let Some((equals, value)) = initializer {
            self.builder.add(SPACE)?;
            self.token(equals, ZERO, None)?;
            match value.kind == NodeKind::ArrayInitializer {
                true => {
                    self.builder.add(Op::Open(MINUS_FOUR))?;
                    self.builder.add(SPACE)?;
                    self.array_initializer(value, None)?;
                }
                false => {
                    self.builder.add(Op::Open(Indent::If(
                        type_break,
                        Box::new(PLUS_FOUR),
                        Box::new(ZERO),
                    )))?;
                    self.builder.add(FILL_SPACE)?;
                    self.scan(value)?;
                }
            }
            self.builder.add(CLOSE)?;
        }
        if let Some(trailing) = trailing {
            self.token(trailing, ZERO, None)?;
        }
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        if let Some(blank_line) = field_blank_line {
            self.builder.add(Op::BlankLine(blank_line))?;
        }
        Ok(())
    }

    fn typed(&mut self, ty: &'a Node) -> Result<(), Unformatted> {
        match (ty.kind == NodeKind::ArrayType, ty.children.as_slice()) {
            (true, [Element::Node(base), dims @ ..]) => {
                self.scan(base)?;
                self.dimensions(dims)
            }
            (true, _) => Err(Unformatted::Deferred),
            (false, _) => self.scan(ty),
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
