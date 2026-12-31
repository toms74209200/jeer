use super::super::builder::{Op, Unformatted, rejected};
use super::super::doc::{BreakMode, HeaderMark, Indent};
use super::super::escapes;
use super::super::input::{CommentKind, Token as InputToken};
use super::super::output::BlankLine;
use super::annotations::{AnnotationKind, Valued, valued};
use super::declared::{Declared, DeclaredHead, DeclaredTree, DeclaredType, Typing, Var, Varargs};
use super::ends::annotation_end;
use super::expressions::{Parent, operation_start};
use super::primaries::Class;
use super::statements::Collapse;
use super::types::{ANNOTATION, annotated_start, base_start};
use super::{
    BREAK, CLOSE, Direction, FILL, FILL_SPACE, FORCED, MINUS_FOUR, MINUS_TWO, Marked,
    OPEN_PLUS_FOUR, OPEN_PLUS_TWO, OPEN_ZERO, PLUS_FOUR, PLUS_TWO, SPACE, SPACE_BREAK, Thrown,
    Visitor, ZERO,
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
    Body, Declarator as TypedDeclarator, Field, Initializer, InitializerBlock, LocalDeclarators,
    Member, Method, Parameter, Returns, VariableDeclaratorId,
};
use crate::parser::grammar::Lexeme;
use crate::parser::modifiers::{Annotation, AnnotationArguments, Arguments, Modifier};
use crate::parser::operators::Assigned as Expression;
use crate::parser::switch::{Entry, Label, RuleBody, Switch};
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
    Array(&'a ArrayInitializer),
    Expression(&'a Expression),
}

#[derive(Clone, Copy)]
struct Fragment<'a> {
    comma: Option<&'a Lexeme>,
    declarator: &'a TypedDeclarator,
    initializer: Option<(&'a Lexeme, Value<'a>)>,
}

fn local_fragments(variable: &LocalVariable) -> Vec<Fragment<'_>> {
    let declared: Vec<(Option<&Lexeme>, &TypedDeclarator)> = match &variable.declarators {
        LocalDeclarators::Listed(declarators) => std::iter::once((None, &declarators.first))
            .chain(
                declarators
                    .rest
                    .iter()
                    .map(|(comma, declarator)| (Some(comma), declarator)),
            )
            .collect(),
        LocalDeclarators::Bare(declarator) => vec![(None, declarator)],
    };
    declared
        .into_iter()
        .map(|(comma, declarator)| Fragment {
            comma,
            declarator,
            initializer: declarator
                .initializer
                .as_ref()
                .map(|(equals, initializer)| {
                    let assigned = match initializer {
                        Initializer::Array(array) => Value::Array(array),
                        Initializer::Expression(expression) => Value::Expression(expression),
                    };
                    (equals, assigned)
                }),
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
        varargs: Varargs<'a>,
        name: &'a Lexeme,
        dimensions: &'a [Dimension],
    },
    Receiver(&'a [(Lexeme, Lexeme)], &'a Lexeme),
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
                    varargs: ellipsis.as_ref().map(|_| annotations.as_slice()),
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
                named: Named::Receiver(qualifier.as_slice(), this),
            },
        }
    }
}

impl<'a> From<&'a Component> for Formal<'a> {
    fn from(component: &'a Component) -> Self {
        let VariableDeclaratorId { name, dimensions } = component.into();
        Formal {
            modifiers: &component.modifiers.modifiers,
            ty: DeclaredType::selected(&component.ty, &component.rest),
            named: Named::Name {
                start: declared_start(&component.modifiers.modifiers, (&component.ty).into()),
                varargs: component
                    .ellipsis
                    .as_ref()
                    .map(|_| component.annotations.as_slice()),
                name,
                dimensions,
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

fn initializer_start(block: &InitializerBlock) -> &Token {
    match block.modifiers.first() {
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

pub(in crate::gjf) fn type_declaration_start(declaration: &TypeDeclaration) -> &Token {
    let keyword = match &declaration.form {
        Form::Interface { at: Some(at), .. } => at,
        Form::Class { .. }
        | Form::Interface { at: None, .. }
        | Form::Enum { .. }
        | Form::Record { .. } => &declaration.keyword,
    };
    headed_start(&declaration.modifiers.modifiers, None, &keyword.token)
}

pub(in crate::gjf) fn module_start(module: &Module) -> &Token {
    let keyword = module.open.as_ref().unwrap_or(&module.keyword);
    headed_start(&module.modifiers.modifiers, None, &keyword.token)
}

fn method_start<'t>(modifiers: &'t [Modifier], method: &'t Method) -> &'t Token {
    let returned = match &method.returns {
        Returns::Constructor => &method.name.token,
        Returns::Void {
            annotations,
            keyword,
        } => annotated_start(annotations, keyword),
        Returns::Value(ty) => base_start(&ty.base),
    };
    headed_start(modifiers, method.parameters.as_ref(), returned)
}

pub(in crate::gjf) fn member_start(member: &Member) -> &Token {
    match member {
        Member::Empty(semicolon) => &semicolon.token,
        Member::Type(declaration) => type_declaration_start(declaration),
        Member::Initializer { block, .. } => initializer_start(block),
        Member::Compact {
            modifiers,
            parameters,
            name,
            ..
        } => headed_start(&modifiers.modifiers, parameters.as_deref(), &name.token),
        Member::Method(method) => method_start(&method.modifiers.modifiers, method),
        Member::Field(field) => {
            headed_start(&field.modifiers.modifiers, None, base_start(&field.ty.base))
        }
    }
}

pub(in crate::gjf) fn unmodified_start(member: &Member) -> &Token {
    match member {
        Member::Method(method) => method_start(&[], method),
        Member::Field(field) => base_start(&field.ty.base),
        Member::Empty(_)
        | Member::Type(_)
        | Member::Initializer { .. }
        | Member::Compact { .. } => member_start(member),
    }
}

pub(in crate::gjf) fn unit_start(unit: &CompilationUnit) -> Option<&Token> {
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

pub(super) enum BlockNode<'a> {
    Statements(&'a Block),
    Initializer(Option<&'a Lexeme>, &'a InitializerBlock),
}

#[derive(Clone, Copy)]
enum BodyMember<'a> {
    Empty(&'a Lexeme),
    Type(&'a TypeDeclaration),
    Field(&'a Field),
    Method(&'a Method, Appended),
    Initializer(Option<&'a Lexeme>, &'a InitializerBlock),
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
    pub fn compilation_unit(&mut self, typed: &'a CompilationUnit) -> Result<(), Unformatted> {
        match unit_start(typed) {
            Some(start) => self.markdown_javadoc(start),
            None => {
                let eof = &self.builder.input.eof;
                let (first, _) = eof.first();
                self.markdown_comment(Some(eof).filter(|eof| first < eof.index));
            }
        }
        let packaged = typed.package.iter().count();
        let implicit = typed
            .items
            .iter()
            .any(|item| matches!(item, Item::Member(_)));
        if let Some(package) = &typed.package {
            self.mark()?;
            self.package(package)?;
            self.builder.add(FORCED)?;
        }
        let mut members: Vec<BodyMember<'a>> = Vec::new();
        let mut emitted: Vec<(usize, Emitted<'a>)> = Vec::new();
        let classified = typed.items.iter().enumerate().filter_map(|(index, item)| {
            unit_item(implicit, item).map(|classified| (index, classified))
        });
        for (index, classified) in classified {
            match classified {
                UnitItem::Member(member) => members.push(member),
                UnitItem::Emitted(item) => emitted.push((index, item)),
            }
        }
        for (index, item) in emitted {
            let after_first = packaged > 0 || index > 0;
            self.mark()?;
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
                    self.type_declaration(declaration)?;
                }
                Emitted::Module(module) => {
                    if after_first {
                        self.builder.add(Op::BlankLine(BlankLine::Yes))?;
                    }
                    self.markdown_javadoc(headed_start(
                        &module.modifiers.modifiers,
                        None,
                        &module.keyword.token,
                    ));
                    for annotation in module.modifiers.modifiers.iter().filter_map(ANNOTATION) {
                        self.typed_annotation(annotation, AnnotationKind::Declaration)?;
                        self.builder.add(FORCED)?;
                    }
                    self.module_declaration(module)?;
                }
            }
            self.builder.add(FORCED)?;
        }
        if !members.is_empty() {
            if packaged > 0 || typed.items.len() > members.len() {
                self.builder.add(Op::BlankLine(BlankLine::Yes))?;
            }
            self.builder.add(Op::Open(MINUS_TWO))?;
            self.typed_members(&members, |_| Some(BlankLine::Preserve))?;
            self.builder.add(CLOSE)?;
            self.builder.add(FORCED)?;
        }
        self.mark()
    }

    fn package(&mut self, package: &'a Package) -> Result<(), Unformatted> {
        for annotation in package.modifiers.modifiers.iter().filter_map(ANNOTATION) {
            self.builder.add(FORCED)?;
            self.typed_annotation(annotation, AnnotationKind::Declaration)?;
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

    fn markdown_javadoc(&mut self, start: &Token) {
        let tokens = &self.builder.input.tokens;
        let index = tokens.partition_point(|token| token.tok.position < start.start);
        self.markdown_comment(
            tokens
                .get(index)
                .filter(|token| token.tok.position == start.start),
        );
    }

    fn markdown_comment(&mut self, commented: Option<&InputToken>) {
        let javadoc = commented.and_then(|token| {
            token
                .before
                .iter()
                .rev()
                .find(|tok| tok.text.starts_with("/**") || tok.text.starts_with("///"))
        });
        match javadoc.and_then(|tok| Some((tok.comment()?, tok.position, tok.text))) {
            Some((CommentKind::MarkdownDoc, position, comment)) => {
                let marked = match crate::gjf::javadoc::text::markdown_comment_text(comment) {
                    Err(line) => Err(Thrown::WithoutSlashes(line.to_owned())),
                    Ok(text) => match crate::gjf::javadoc::markdown::parse(&text, self.utf16) {
                        Ok(positions) => Ok(Marked::Javadoc { text, positions }),
                        Err(crate::gjf::javadoc::markdown::Refused::Unsupported) => {
                            Ok(Marked::Unsupported)
                        }
                        Err(crate::gjf::javadoc::markdown::Refused::UnverifiedMarker) => {
                            Err(Thrown::Unverified)
                        }
                        Err(crate::gjf::javadoc::markdown::Refused::MarkerPastEnd) => {
                            Err(Thrown::PastEnd)
                        }
                    },
                };
                self.markdown_positions.insert(position, marked);
            }
            Some((CommentKind::Line, position, _)) => {
                self.markdown_positions
                    .insert(position, Ok(Marked::LineComment));
            }
            Some((CommentKind::Doc | CommentKind::Block, _, _)) | None => {}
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
        annotations: &[&'a Annotation],
    ) -> Result<(), Unformatted> {
        for (index, annotation) in annotations.iter().enumerate() {
            if index > 0 {
                self.builder.add(FILL_SPACE)?;
            }
            self.typed_annotation(annotation, AnnotationKind::Declaration)?;
        }
        Ok(())
    }

    fn vertical_annotations(&mut self, annotations: &[&'a Annotation]) -> Result<(), Unformatted> {
        for annotation in annotations {
            self.builder.add(FORCED)?;
            self.typed_annotation(annotation, AnnotationKind::Declaration)?;
            self.builder.add(FORCED)?;
        }
        Ok(())
    }

    pub(super) fn typed_modifiers(
        &mut self,
        typed: &'a [Modifier],
        direction: Direction,
        tag: Option<super::super::doc::BreakTag>,
    ) -> Result<Vec<&'a Annotation>, Unformatted> {
        enum Taken {
            Sealed,
            Non,
        }
        let input = self.builder.input;
        let words = typed.iter().filter_map(|modifier| match modifier {
            Modifier::Keyword(Lexeme { token, .. }) => {
                Some((token, &self.source[token.start..token.end]))
            }
            Modifier::Annotation(_) => None,
        });
        let taken_for_modifier = typed
            .last()
            .filter(|_| {
                words.clone().any(|(_, word)| word == "sealed")
                    && words
                        .clone()
                        .all(|(token, word)| escapes::name(word, token.start, self.decoded) == word)
            })
            .and_then(|last| {
                let end = match last {
                    Modifier::Keyword(keyword) => keyword.token.end,
                    Modifier::Annotation(annotation) => annotation_end(annotation).end,
                };
                let behind = input
                    .tokens
                    .partition_point(|token| token.tok.position < end);
                input.tokens.get(behind)
            })
            .map(|token| token.tok.text)
            .and_then(|text| match text {
                "sealed" => Some(Taken::Sealed),
                "non" if words.clone().any(|(_, word)| word == "-") => Some(Taken::Non),
                _ => None,
            });
        let Some(taken) = taken_for_modifier else {
            let (declaration, annotations) = self.split_modifiers(typed);
            self.declaration_modifiers(declaration, direction, tag)?;
            return Ok(annotations);
        };
        self.declaration_modifiers(typed, direction, tag)?;
        let word = |text| Op::Token {
            text,
            comments_indent: ZERO,
            trailing: None,
        };
        match taken {
            Taken::Sealed => {
                self.builder.add(word("sealed"))?;
                Ok(Vec::new())
            }
            Taken::Non => {
                self.builder.add(word("non"))?;
                Err(rejected(
                    self.builder.input_position,
                    "java.util.NoSuchElementException (...)".to_owned(),
                ))
            }
        }
    }

    fn declaration_modifiers(
        &mut self,
        items: &'a [Modifier],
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
            self.typed_annotation(annotation, AnnotationKind::Declaration)?;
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
        let rest = items.iter().skip(index);
        for (previous, item) in std::iter::once(None)
            .chain(rest.clone().map(Some))
            .zip(rest)
        {
            match (previous, item) {
                (None, _) => {}
                (Some(Modifier::Keyword(previous)), Modifier::Keyword(keyword))
                    if previous.token.end == keyword.token.start => {}
                (Some(_), _) => {
                    self.builder.add(OPEN_ZERO)?;
                    self.builder.add(FILL_SPACE)?;
                    self.builder.add(CLOSE)?;
                }
            }
            match item {
                Modifier::Keyword(Lexeme { token, .. }) => {
                    let text = &self.source[token.start..token.end];
                    if escapes::name(text, token.start, self.decoded) != text {
                        if let Some(Modifier::Keyword(previous)) = previous
                            && previous.token.end == token.start
                        {
                            let message = items
                                .iter()
                                .flat_map(|item| self.split_modifiers(std::slice::from_ref(item)).0)
                                .filter_map(ANNOTATION)
                                .find(|annotation| annotation.at.token.start > token.start)
                                .map_or(
                                    "java.util.NoSuchElementException (...)",
                                    |_| "java.lang.UnsupportedOperationException: ANNOTATION (...)",
                                );
                            return Err(rejected(self.builder.input_position, message.to_owned()));
                        }
                        return items
                            .iter()
                            .filter_map(ANNOTATION)
                            .find(|annotation| annotation.at.token.start > token.start)
                            .map_or(Ok(()), |annotation| {
                                self.typed_annotation(annotation, AnnotationKind::Declaration)
                            });
                    }
                    self.token(token, ZERO, None)?;
                }
                Modifier::Annotation(annotation) => {
                    self.typed_annotation(annotation, AnnotationKind::Declaration)?
                }
            }
        }
        self.builder.add(CLOSE)?;
        self.builder.add(OPEN_ZERO)?;
        self.builder.add(FILL_SPACE)?;
        self.builder.add(CLOSE)?;
        Ok(())
    }

    fn type_declaration(&mut self, typed: &'a TypeDeclaration) -> Result<(), Unformatted> {
        let start = type_declaration_start(typed);
        self.markdown_javadoc(start);
        self.builder.add(Op::Sync(start.start))?;
        match &typed.form {
            Form::Interface {
                at: Some(at), body, ..
            } => {
                self.builder.add(OPEN_ZERO)?;
                self.modifier_annotations(&typed.modifiers.modifiers)?;
                self.builder.add(OPEN_ZERO)?;
                self.token(&at.token, ZERO, None)?;
                self.token(&typed.keyword.token, ZERO, None)?;
                self.builder.add(SPACE_BREAK)?;
                self.token(&typed.name.token, ZERO, None)?;
                self.builder.add(CLOSE)?;
                self.builder.add(CLOSE)?;
                self.typed_class_body(body)
            }
            Form::Class {
                parameters,
                extends,
                implements,
                permits,
                body,
            } => {
                self.modifier_annotations(&typed.modifiers.modifiers)?;
                self.type_name(typed, parameters)?;
                let indent = match (extends, implements, permits) {
                    (None, None, None) => ZERO,
                    (_, _, _) => PLUS_FOUR,
                };
                if let Some(typed) = parameters {
                    self.typed_type_parameters(typed, indent.clone())?;
                }
                if let Some(superclass) = extends {
                    self.builder.add(FILL_SPACE)?;
                    self.token(&superclass.keyword.token, ZERO, None)?;
                    self.builder.add(SPACE)?;
                    self.typed_type_or_void(&superclass.ty)?;
                }
                if let Some(clause) = implements {
                    self.typed_clause(clause, Self::typed_type_or_void)?;
                }
                if let Some(clause) = permits {
                    self.typed_clause(clause, |visitor, name| {
                        visitor.typed_names(
                            &name.first.token,
                            name.rest.iter().map(|(dot, part)| (dot, part)),
                        )
                    })?;
                }
                self.builder.add(CLOSE)?;
                self.typed_class_body(body)
            }
            Form::Interface {
                at: None,
                parameters,
                extends,
                permits,
                body,
            } => {
                self.modifier_annotations(&typed.modifiers.modifiers)?;
                self.type_name(typed, parameters)?;
                let indent = match (extends, permits) {
                    (None, None) => ZERO,
                    (_, _) => PLUS_FOUR,
                };
                if let Some(typed) = parameters {
                    self.typed_type_parameters(typed, indent.clone())?;
                }
                if let Some(clause) = extends {
                    self.typed_clause(clause, Self::typed_type_or_void)?;
                }
                if let Some(clause) = permits {
                    self.typed_clause(clause, |visitor, name| {
                        visitor.typed_names(
                            &name.first.token,
                            name.rest.iter().map(|(dot, part)| (dot, part)),
                        )
                    })?;
                }
                self.builder.add(CLOSE)?;
                self.typed_class_body(body)
            }
            Form::Record {
                parameters,
                header,
                implements,
                body,
            } => {
                self.modifier_annotations(&typed.modifiers.modifiers)?;
                self.type_name(typed, parameters)?;
                let indent = match implements {
                    Some(_) => PLUS_FOUR,
                    None => ZERO,
                };
                if let Some(typed) = parameters {
                    self.typed_type_parameters(typed, indent.clone())?;
                }
                self.token(&header.open.token, ZERO, None)?;
                if header.components.is_some() {
                    self.builder.add(FILL)?;
                    self.typed_formals(&header.components)?;
                }
                self.token(&header.close.token, ZERO, None)?;
                if let Some(clause) = implements {
                    self.typed_clause(clause, Self::typed_type_or_void)?;
                }
                self.builder.add(CLOSE)?;
                self.typed_class_body(body)
            }
            Form::Enum { implements, body } => self.typed_enum(typed, implements, body),
        }
    }

    fn typed_enum(
        &mut self,
        typed: &'a TypeDeclaration,
        implements: &'a Option<Clause<TypeOrVoid>>,
        body: &'a EnumBody,
    ) -> Result<(), Unformatted> {
        let constants: Vec<&'a EnumConstant> = body
            .items
            .iter()
            .filter_map(|item| match item {
                EnumItem::Constant(constant) => Some(constant),
                EnumItem::Member(_) | EnumItem::Separator(_) => None,
            })
            .collect();
        let members: Vec<BodyMember<'a>> = body
            .items
            .iter()
            .filter_map(|item| match item {
                EnumItem::Member(member) => Some(BodyMember::from(member)),
                EnumItem::Constant(_) | EnumItem::Separator(_) => None,
            })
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
        self.modifier_annotations(&typed.modifiers.modifiers)?;
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.token(&typed.keyword.token, ZERO, None)?;
        self.builder.add(SPACE_BREAK)?;
        self.token(&typed.name.token, ZERO, None)?;
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        if let Some(clause) = implements {
            self.builder.add(OPEN_PLUS_FOUR)?;
            self.builder.add(SPACE_BREAK)?;
            self.builder.add(OPEN_PLUS_FOUR)?;
            self.token(&clause.keyword.token, ZERO, None)?;
            self.builder.add(SPACE_BREAK)?;
            self.builder.add(OPEN_ZERO)?;
            self.typed_type_or_void(&clause.first)?;
            for (comma, typed) in &clause.rest {
                self.token(&comma.token, ZERO, None)?;
                self.builder.add(FILL_SPACE)?;
                self.typed_type_or_void(typed)?;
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
                for (index, constant) in constants.iter().enumerate() {
                    if let Some(comma) = index.checked_sub(1).and_then(|i| commas.get(i)) {
                        self.token(&comma.token, ZERO, None)?;
                        self.builder.add(FORCED)?;
                        self.builder.add(Op::BlankLine(BlankLine::Preserve))?;
                    }
                    self.mark()?;
                    self.typed_enum_constant(constant)?;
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
                self.mark()?;
                self.token(&body.close.token, PLUS_TWO, None)?;
                self.builder.add(CLOSE)
            }
        }
    }

    fn typed_enum_constant(&mut self, constant: &'a EnumConstant) -> Result<(), Unformatted> {
        self.markdown_javadoc(annotated_start(&constant.annotations, &constant.name));
        for annotation in &constant.annotations {
            self.typed_annotation(annotation, AnnotationKind::Declaration)?;
            self.builder.add(FORCED)?;
        }
        self.token(&constant.name.token, ZERO, None)?;
        if let Some(call) = &constant.arguments {
            match &call.listed {
                None => {
                    self.token(&call.open.token, ZERO, None)?;
                    self.token(&call.close.token, ZERO, None)?;
                }
                Some(_) => {
                    if constant.body.is_some() {
                        self.do_not_hug(call)?;
                    }
                    self.arguments(call, PLUS_FOUR, ZERO)?;
                }
            }
        }
        if let Some(body) = &constant.body {
            self.typed_class_body(body)?;
        }
        Ok(())
    }

    fn typed_type_parameters(
        &mut self,
        parameters: &'a TypeParameters,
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
        for (comma, parameter) in listed {
            if let Some(comma) = comma {
                self.token(&comma.token, ZERO, None)?;
                self.builder.add(SPACE_BREAK)?;
            }
            self.builder.add(Op::Sync(
                annotated_start(&parameter.annotations, &parameter.name).start,
            ))?;
            self.builder.add(OPEN_ZERO)?;
            for (index, annotation) in parameter.annotations.iter().enumerate() {
                if index > 0 {
                    self.builder.add(FILL_SPACE)?;
                }
                self.typed_annotation(annotation, AnnotationKind::Type)?;
            }
            if !parameter.annotations.is_empty() {
                self.builder.add(FILL_SPACE)?;
            }
            self.token(&parameter.name.token, ZERO, None)?;
            if let Some(bound) = &parameter.bound {
                self.builder.add(SPACE)?;
                self.token(&bound.extends.token, ZERO, None)?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.builder.add(SPACE_BREAK)?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.typed_type_or_void(&bound.first)?;
                for (amp, typed) in &bound.rest {
                    self.builder.add(FILL_SPACE)?;
                    self.token(&amp.token, ZERO, None)?;
                    self.builder.add(SPACE)?;
                    self.typed_type_or_void(typed)?;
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

    fn typed_clause<T, V>(&mut self, clause: &'a Clause<T>, visit: V) -> Result<(), Unformatted>
    where
        V: Fn(&mut Self, &'a T) -> Result<(), Unformatted>,
    {
        self.builder.add(FILL_SPACE)?;
        match clause.rest.is_empty() {
            true => self.builder.add(OPEN_ZERO)?,
            false => self.builder.add(OPEN_PLUS_FOUR)?,
        }
        self.token(&clause.keyword.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        visit(self, &clause.first)?;
        for (comma, typed) in &clause.rest {
            self.token(&comma.token, ZERO, None)?;
            self.builder.add(SPACE_BREAK)?;
            visit(self, typed)?;
        }
        self.builder.add(CLOSE)
    }

    fn modifier_annotations(&mut self, typed: &'a [Modifier]) -> Result<(), Unformatted> {
        let annotations = self.typed_modifiers(typed, Direction::Vertical, None)?;
        self.vertical_annotations(&annotations)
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

    pub(super) fn typed_class_body(&mut self, body: &'a ClassBody) -> Result<(), Unformatted> {
        let members: Vec<BodyMember<'a>> = body.members.iter().map(BodyMember::from).collect();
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
        self.mark()?;
        Ok(gets_blank)
    }

    fn typed_members(
        &mut self,
        members: &[BodyMember<'a>],
        first_blank_line: fn(bool) -> Option<BlankLine>,
    ) -> Result<(), Unformatted> {
        self.builder.add(OPEN_PLUS_TWO)?;
        members
            .iter()
            .try_fold(None, |last, &member| match member {
                BodyMember::Empty(semicolon) => {
                    self.builder.add(FORCED)?;
                    self.token(&semicolon.token, ZERO, None)?;
                    Ok::<_, Unformatted>(last)
                }
                BodyMember::Type(declaration) => {
                    let gets_blank = self.member_blank_line(false, last, first_blank_line)?;
                    self.type_declaration(declaration)?;
                    Ok(Some(gets_blank))
                }
                BodyMember::Field(field) => {
                    let gets_blank = self.member_blank_line(true, last, first_blank_line)?;
                    self.typed_field(field)?;
                    Ok(Some(gets_blank))
                }
                BodyMember::Method(method, appended) => {
                    let gets_blank = self.member_blank_line(false, last, first_blank_line)?;
                    self.typed_method(method, appended)?;
                    Ok(Some(gets_blank))
                }
                BodyMember::Initializer(static_, block) => {
                    let gets_blank = self.member_blank_line(false, last, first_blank_line)?;
                    let node = BlockNode::Initializer(static_, block);
                    self.typed_block(node, Collapse::Never, BlankLine::No, BlankLine::No)?;
                    Ok(Some(gets_blank))
                }
                BodyMember::Compact(modifiers, parameters, name, block) => {
                    let gets_blank = self.member_blank_line(false, last, first_blank_line)?;
                    let start = headed_start(modifiers, parameters, &name.token);
                    self.builder.add(Op::Sync(start.start))?;
                    self.markdown_javadoc(start);
                    self.typed_compact(modifiers, parameters, block)?;
                    Ok(Some(gets_blank))
                }
            })?;
        self.builder.add(FORCED)?;
        self.builder.add(CLOSE)?;
        self.builder.add(FORCED)?;
        self.mark()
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
        self.mark()?;
        self.token(&body.right.token, ZERO, None)
    }

    fn directive(
        &mut self,
        directive: &'a Directive,
        previous: Option<&'a str>,
    ) -> Result<&'a str, Unformatted> {
        type Listed<'l> = Option<(&'l Lexeme, &'l QualifiedName, &'l [(Lexeme, QualifiedName)])>;
        let (word, modifiers, peeked, name, listed, semicolon): (
            _,
            &'a [Lexeme],
            _,
            _,
            Listed<'a>,
            _,
        ) = match directive {
            Directive::Requires {
                word,
                modifiers,
                name,
                semicolon,
            } => (word, modifiers, Some(&name.first), name, None, semicolon),
            Directive::Exports {
                word,
                name,
                targets,
                semicolon,
            } => (
                word,
                &[],
                None,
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
            } => (word, &[], None, name, Some((with, first, rest)), semicolon),
            Directive::Uses {
                word,
                name,
                semicolon,
            } => (word, &[], None, name, None, semicolon),
        };
        let source: &'a str = self.source;
        let kind = &source[word.token.start..word.token.end];
        let blank = match previous {
            Some(previous) if previous != kind => BlankLine::Yes,
            Some(_) | None => BlankLine::No,
        };
        self.mark()?;
        self.builder.add(Op::BlankLine(blank))?;
        self.builder.add(FORCED)?;
        self.token(&word.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        for Lexeme { token, .. } in modifiers.iter().chain(peeked) {
            let ("static" | "transitive") = &self.source[token.start..token.end] else {
                break;
            };
            self.token(token, ZERO, None)?;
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
        for (index, (parameter, comma)) in listed.enumerate() {
            if index > 0 {
                self.builder.add(SPACE_BREAK)?;
            }
            let formal = match (index, parameter.into()) {
                (
                    1..,
                    Formal {
                        modifiers,
                        ty,
                        named: Named::Receiver(_, name),
                    },
                ) => Formal {
                    modifiers,
                    ty,
                    named: Named::Name {
                        start: declared_start(modifiers, ty),
                        varargs: None,
                        name,
                        dimensions: &[],
                    },
                },
                (_, formal) => formal,
            };
            if let Named::Name { start, .. } = formal.named {
                self.builder.add(Op::Sync(start.start))?;
            }
            self.typed_parameter(formal, comma)?;
        }
        self.builder.add(CLOSE)
    }

    fn typed_parameter(
        &mut self,
        formal: Formal<'a>,
        comma: Option<&'a Lexeme>,
    ) -> Result<(), Unformatted> {
        let ty = formal.ty;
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
            Direction::Horizontal,
            Some(annotation_break),
        )?;
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.builder.add(OPEN_ZERO)?;
        self.builder.add(OPEN_ZERO)?;
        let (Named::Name { name, .. } | Named::Receiver(_, name)) = formal.named;
        let var = self.var(Some(name));
        self.inline_annotations(&annotations)?;
        if !annotations.is_empty() {
            self.builder.add(FILL_SPACE)?;
        }
        match (ty, formal.named, var) {
            (
                DeclaredType::Selected(
                    DeclaredHead::Type(Type {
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
                                                        lexeme,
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
                Var::Written,
            ) => self.token(&lexeme.token, ZERO, None)?,
            (ty, Named::Receiver(..), _) => self.typed_type_or_void(ty)?,
            (ty, Named::Name { varargs, .. }, _) => match ty {
                DeclaredType::Selected(DeclaredHead::Type(ty)) => {
                    self.typed_base(&ty.base)?;
                    self.split_dimensions(&ty.dimensions, varargs)?;
                }
                ty => {
                    self.typed_type_or_void(ty)?;
                    self.split_dimensions(&[], varargs)?;
                }
            },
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
        match formal.named {
            Named::Name {
                name, dimensions, ..
            } => {
                self.token(&name.token, ZERO, None)?;
                self.typed_dimensions(dimensions)?;
            }
            Named::Receiver(qualifier, this) => {
                let first = qualifier.first().map_or(this, |(name, _)| name);
                let names = qualifier.iter().map(|(name, _)| name).chain([this]);
                let dots = qualifier.iter().map(|(_, dot)| dot);
                self.typed_names(&first.token, dots.zip(names.skip(1)))?;
            }
        }
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        if let Some(comma) = comma {
            self.token(&comma.token, ZERO, None)?;
        }
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        Ok(())
    }

    fn typed_field(&mut self, field: &'a Field) -> Result<(), Unformatted> {
        let declarators = std::iter::once((None, &field.declarators.first)).chain(
            field
                .declarators
                .rest
                .iter()
                .map(|(comma, declarator)| (Some(comma), declarator)),
        );
        let fragments: Vec<(Option<&'a Lexeme>, &'a TypedDeclarator)> = declarators.collect();
        if field.declarators.rest.is_empty() {
            self.markdown_javadoc(headed_start(
                &field.modifiers.modifiers,
                None,
                base_start(&field.ty.base),
            ));
        }
        let direction = field_annotation_direction(&field.modifiers.modifiers);
        match fragments.as_slice() {
            [(_, declarator)] => {
                let type_break = self.builder.tag();
                let annotation_break = self.builder.tag();
                let blank_line = BlankLine::Conditional(vec![annotation_break]);
                self.builder.add(Op::BlankLine(blank_line.clone()))?;
                self.builder.add(OPEN_ZERO)?;
                let annotations = self.typed_modifiers(
                    &field.modifiers.modifiers,
                    direction,
                    Some(annotation_break),
                )?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.builder.add(OPEN_ZERO)?;
                self.builder.add(OPEN_ZERO)?;
                let var = self.var(Some(&declarator.name));
                self.inline_annotations(&annotations)?;
                if !annotations.is_empty() {
                    self.builder.add(FILL_SPACE)?;
                }
                let tree =
                    DeclaredTree::variable(DeclaredType::Selected(DeclaredHead::Type(&field.ty)));
                let dimensions: &[Dimension] = match (&field.ty, var, tree) {
                    (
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
                        },
                        Var::Written,
                        _,
                    ) => {
                        self.token(&lexeme.token, ZERO, None)?;
                        &[]
                    }
                    (_, Var::Unwritten, DeclaredTree::Dropped(_)) => &[],
                    (field_ty, _, _) => {
                        self.field_type(field_ty)?;
                        &declarator.dimensions
                    }
                };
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
                self.typed_dimensions(dimensions)?;
                self.builder.add(CLOSE)?;
                self.builder.add(CLOSE)?;
                if let Some((equals, value)) = &declarator.initializer {
                    self.builder.add(SPACE)?;
                    self.token(&equals.token, ZERO, None)?;
                    match value {
                        Initializer::Array(array) => {
                            self.builder.add(Op::Open(MINUS_FOUR))?;
                            self.builder.add(SPACE)?;
                            self.typed_array_initializer(array, Parent::Other)?;
                        }
                        Initializer::Expression(expression) => {
                            self.builder.add(Op::Open(Indent::If(
                                type_break,
                                Box::new(PLUS_FOUR),
                                Box::new(ZERO),
                            )))?;
                            self.builder.add(FILL_SPACE)?;
                            self.typed_expression(expression)?;
                        }
                    }
                    self.builder.add(CLOSE)?;
                }
                if let Some(";") = self
                    .builder
                    .input
                    .tokens
                    .get(self.builder.next)
                    .map(|next| next.tok.text)
                {
                    self.token(&field.semicolon.token, ZERO, None)?;
                }
                self.builder.add(CLOSE)?;
                self.builder.add(CLOSE)?;
                self.builder.add(Op::BlankLine(blank_line))?;
            }
            _ => {
                self.builder.add(OPEN_ZERO)?;
                let annotations =
                    self.typed_modifiers(&field.modifiers.modifiers, direction, None)?;
                self.inline_annotations(&annotations)?;
                if !annotations.is_empty() {
                    self.builder.add(FILL_SPACE)?;
                }
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.builder.add(OPEN_ZERO)?;
                self.typed_base(&field.ty.base)?;
                self.typed_dimensions(&field.ty.dimensions)?;
                for (index, &(comma, declarator)) in fragments.iter().enumerate() {
                    if let Some(comma) = comma {
                        self.token(&comma.token, ZERO, None)?;
                    }
                    self.builder.add(SPACE_BREAK)?;
                    self.builder.add(OPEN_ZERO)?;
                    self.token(&declarator.name.token, ZERO, None)?;
                    match comma {
                        None => self.typed_dimensions(
                            field.ty.dimensions.iter().chain(&declarator.dimensions),
                        )?,
                        Some(_) => self.typed_dimensions(&declarator.dimensions)?,
                    }
                    if let Some((equals, initializer)) = &declarator.initializer {
                        self.builder.add(SPACE)?;
                        self.token(&equals.token, ZERO, None)?;
                        self.builder.add(OPEN_PLUS_FOUR)?;
                        self.builder.add(SPACE_BREAK)?;
                        match initializer {
                            Initializer::Array(array) => {
                                self.typed_array_initializer(array, Parent::Other)?;
                            }
                            Initializer::Expression(expression) => {
                                self.typed_expression(expression)?;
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
        Ok(())
    }

    fn field_type(&mut self, ty: &'a Type) -> Result<(), Unformatted> {
        self.typed_base(&ty.base)?;
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.typed_dimensions(&ty.dimensions)?;
        self.builder.add(CLOSE)
    }

    pub(super) fn typed_dimensions(
        &mut self,
        dimensions: impl IntoIterator<Item = &'a Dimension>,
    ) -> Result<(), Unformatted> {
        let annotated = dimensions
            .into_iter()
            .map(|dimension| dimension.annotations.as_slice())
            .filter(|annotations| !annotations.is_empty());
        self.dimension_tokens(FILL, annotated)
    }

    pub(super) fn split_dimensions(
        &mut self,
        dimensions: impl IntoIterator<Item = &'a Dimension>,
        varargs: Varargs<'a>,
    ) -> Result<(), Unformatted> {
        let annotated = {
            let mut annotated: Vec<&'a [Annotation]> = dimensions
                .into_iter()
                .map(|dimension| dimension.annotations.as_slice())
                .chain(varargs)
                .filter(|annotations| !annotations.is_empty())
                .collect();
            let start = |at: usize| Some(annotated.get(at)?.first()?.at.token.start);
            let turn = (1..annotated.len()).find(|&at| start(at) < start(at - 1));
            annotated.rotate_left(turn.unwrap_or(0));
            annotated
        };
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.dimension_tokens(FILL, annotated.into_iter())?;
        self.builder.add(CLOSE)
    }

    fn dimension_tokens(
        &mut self,
        bracket_break: Op<'static>,
        mut annotated: impl Iterator<Item = &'a [Annotation]>,
    ) -> Result<(), Unformatted> {
        let input = self.builder.input;
        let peek = |skip: usize| {
            let token = input.tokens.get(self.builder.next + skip)?;
            Some(token.tok.text)
        };
        match (peek(0), peek(1)) {
            (Some("@"), _) => match annotated.next() {
                Some(annotations) => {
                    self.builder.add(FILL_SPACE)?;
                    for (index, annotation) in annotations.iter().enumerate() {
                        if index > 0 {
                            self.builder.add(FILL_SPACE)?;
                        }
                        self.typed_annotation(annotation, AnnotationKind::Type)?;
                    }
                    self.dimension_tokens(FILL_SPACE, annotated)
                }
                None => Ok(()),
            },
            (Some("["), _) => {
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
            (Some("."), Some(".")) => {
                self.builder.add(bracket_break)?;
                for dot in [".", ".", "."] {
                    self.builder.add(Op::Token {
                        text: dot,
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
    ) -> Result<(), Unformatted> {
        match annotations.is_empty() {
            true => self.builder.add(FILL),
            false => {
                self.builder.add(FILL_SPACE)?;
                for (index, annotation) in annotations.iter().enumerate() {
                    if index > 0 {
                        self.builder.add(FILL_SPACE)?;
                    }
                    self.typed_annotation(annotation, AnnotationKind::Type)?;
                }
                self.builder.add(FILL_SPACE)
            }
        }
    }

    fn typed_statements(&mut self, statements: &'a [BlockStatement]) -> Result<(), Unformatted> {
        for (index, statement) in statements.iter().enumerate() {
            self.builder.add(FORCED)?;
            if index > 0 {
                self.builder.add(Op::BlankLine(BlankLine::Preserve))?;
            }
            self.mark()?;
            match statement {
                BlockStatement::Read(Statement::Class { declaration, .. }) => {
                    self.type_declaration(declaration)?;
                }
                BlockStatement::Read(Statement::Executable(executable)) => {
                    self.typed_executable(executable)?;
                }
                BlockStatement::Read(Statement::Variable {
                    variable,
                    semicolon,
                    ..
                }) => {
                    let modifiers: &[Modifier] = match &variable.modifiers {
                        LocalModifiers::Absent => &[],
                        LocalModifiers::Read(modifiers) => &modifiers.modifiers,
                    };
                    let direction = match (
                        field_annotation_direction(modifiers),
                        modifiers.iter().filter_map(ANNOTATION).count(),
                    ) {
                        (Direction::Horizontal, 0 | 1) => Direction::Horizontal,
                        (Direction::Horizontal | Direction::Vertical, _) => Direction::Vertical,
                    };
                    self.typed_variables(direction, variable, semicolon)?;
                }
                BlockStatement::Simple(simple) => self.typed_simple(simple)?,
            }
        }
        Ok(())
    }

    fn typed_simple(&mut self, simple: &'a Simple) -> Result<(), Unformatted> {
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
            Simple::Block(block) => self.typed_block(
                BlockNode::Statements(block),
                Collapse::Never,
                BlankLine::No,
                BlankLine::No,
            ),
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
                self.typed_expression(&lock.expression)?;
                self.builder.add(CLOSE)?;
                self.builder.add(Op::Header(HeaderMark::End))?;
                self.token(&lock.close.token, ZERO, None)?;
                self.builder.add(SPACE)?;
                self.builder.add(Op::Sync(body.open.token.start))?;
                self.typed_block(
                    BlockNode::Statements(body),
                    Collapse::Never,
                    BlankLine::No,
                    BlankLine::No,
                )
            }
            Simple::Return {
                keyword,
                value,
                semicolon,
            } => {
                self.token(&keyword.token, ZERO, None)?;
                if let Some(value) = value {
                    self.builder.add(SPACE)?;
                    self.typed_expression(value)?;
                }
                self.token(&semicolon.token, ZERO, None)
            }
            Simple::Throw(thrown) => {
                self.token(&thrown.keyword.token, ZERO, None)?;
                self.builder.add(SPACE)?;
                self.typed_expression(&thrown.value)?;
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
                self.typed_expression(condition)?;
                if let Some((colon, detail)) = message {
                    self.builder.add(SPACE_BREAK)?;
                    self.token(&colon.token, ZERO, None)?;
                    self.builder.add(SPACE)?;
                    self.typed_expression(detail)?;
                }
                self.builder.add(CLOSE)?;
                self.builder.add(CLOSE)?;
                self.token(&semicolon.token, ZERO, None)
            }
            Simple::If(typed) => {
                let (chained, last) = Self::typed_clauses(typed, Vec::new());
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
                    .chain(chained.iter().map(|(_, clause)| *clause));
                let clauses = std::iter::once((None, typed.as_ref())).chain(
                    chained
                        .iter()
                        .zip(previous)
                        .map(|(&(word, clause), previous)| (Some((word, previous)), clause)),
                );
                for (position, (before, clause)) in clauses.enumerate() {
                    if let Some((word, previous)) = before {
                        self.builder.add(separator(previous))?;
                        self.token(&word.token, ZERO, None)?;
                        self.builder.add(SPACE)?;
                    }
                    self.token(&clause.keyword.token, ZERO, None)?;
                    self.builder.add(SPACE)?;
                    self.token(&clause.condition.open.token, ZERO, None)?;
                    self.builder.add(Op::Header(HeaderMark::Start))?;
                    self.typed_expression(&clause.condition.expression)?;
                    self.builder.add(Op::Header(HeaderMark::End))?;
                    self.token(&clause.condition.close.token, ZERO, None)?;
                    self.typed_embedded(&clause.then, collapse, trailing(position))?;
                }
                if let Some((word, otherwise)) = last {
                    let previous = chained.last().map_or(typed.as_ref(), |(_, clause)| *clause);
                    self.builder.add(separator(previous))?;
                    self.token(&word.token, ZERO, None)?;
                    self.typed_embedded(otherwise, Collapse::Never, BlankLine::No)?;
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
                self.typed_expression(&condition.expression)?;
                self.builder.add(Op::Header(HeaderMark::End))?;
                self.token(&condition.close.token, ZERO, None)?;
                self.typed_embedded(body, Collapse::Empty, BlankLine::No)
            }
            Simple::Do(typed) => {
                self.token(&typed.keyword.token, ZERO, None)?;
                self.typed_embedded(&typed.body, Collapse::Empty, BlankLine::Preserve)?;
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
                self.typed_expression(&typed.condition.expression)?;
                self.token(&typed.condition.close.token, ZERO, None)?;
                self.token(&typed.semicolon.token, ZERO, None)
            }
            Simple::For(typed) => {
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
                match &typed.init {
                    ForInit::Empty => self.token(&typed.first.token, ZERO, None)?,
                    ForInit::Variable(variable) => {
                        self.typed_variables(Direction::Horizontal, variable, &typed.first)?;
                    }
                    ForInit::Expressions(expressions) => {
                        self.builder.add(OPEN_ZERO)?;
                        self.typed_expressions(expressions, SPACE_BREAK)?;
                        self.token(&typed.first.token, ZERO, None)?;
                        self.builder.add(CLOSE)?;
                    }
                }
                self.builder.add(CLOSE)?;
                self.builder.add(SPACE_BREAK)?;
                if let Some(condition) = &typed.condition {
                    self.typed_expression(condition)?;
                }
                self.token(&typed.second.token, ZERO, None)?;
                match &typed.update {
                    ForUpdate::Empty => self.builder.add(SPACE)?,
                    ForUpdate::Expressions(expressions) => {
                        self.builder.add(SPACE_BREAK)?;
                        match expressions.rest.is_empty() {
                            true => self.builder.add(OPEN_ZERO)?,
                            false => self.builder.add(OPEN_PLUS_FOUR)?,
                        }
                        self.typed_expressions(expressions, FILL_SPACE)?;
                        self.builder.add(CLOSE)?;
                    }
                }
                self.builder.add(CLOSE)?;
                self.builder.add(Op::Header(HeaderMark::End))?;
                self.token(&typed.close.token, ZERO, None)?;
                self.typed_embedded(&typed.body, Collapse::Empty, BlankLine::No)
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
                self.builder.add(OPEN_ZERO)?;
                self.token(&typed.keyword.token, ZERO, None)?;
                self.builder.add(SPACE)?;
                if let Handled::Resources { resources, .. } = &typed.handled {
                    self.typed_resources(resources)?;
                }
                let (collapse, trailing) = match clauses {
                    0 => (Collapse::Empty, BlankLine::No),
                    _ => (Collapse::Never, BlankLine::Preserve),
                };
                self.typed_block(
                    BlockNode::Statements(&typed.body),
                    collapse,
                    BlankLine::Preserve,
                    trailing,
                )?;
                for (index, catch) in catches.iter().enumerate() {
                    let trailing = match index + 1 < clauses {
                        true => BlankLine::Preserve,
                        false => BlankLine::No,
                    };
                    self.typed_catch(catch, trailing)?;
                }
                if let Some((word, block)) = finally {
                    self.builder.add(SPACE)?;
                    self.token(&word.token, ZERO, None)?;
                    self.builder.add(SPACE)?;
                    self.typed_block(
                        BlockNode::Statements(block),
                        Collapse::Never,
                        BlankLine::Preserve,
                        BlankLine::No,
                    )?;
                }
                self.builder.add(CLOSE)
            }
            Simple::Switch(switch) => self.typed_switch(switch),
            Simple::Yield(yielded) => {
                self.token(&yielded.keyword.token, ZERO, None)?;
                self.builder.add(SPACE)?;
                self.typed_expression(&yielded.value)?;
                self.token(&yielded.semicolon.token, ZERO, None)
            }
            Simple::ForEach(each) => {
                self.builder.add(OPEN_ZERO)?;
                self.token(&each.keyword.token, ZERO, None)?;
                self.builder.add(SPACE)?;
                self.token(&each.open.token, ZERO, None)?;
                self.builder.add(Op::Header(HeaderMark::Start))?;
                self.builder.add(OPEN_ZERO)?;
                let modifiers: &[Modifier] = match &each.variable.modifiers {
                    LocalModifiers::Absent => &[],
                    LocalModifiers::Read(modifiers) => &modifiers.modifiers,
                };
                self.builder.add(Op::Sync(
                    declared_start(modifiers, (&each.variable.ty).into()).start,
                ))?;
                for fragment in local_fragments(&each.variable) {
                    self.typed_declare_one(
                        Declaration::Local,
                        Direction::Horizontal,
                        &each.variable,
                        Fragment {
                            initializer: Some((&each.colon, Value::Expression(&each.expression))),
                            ..fragment
                        },
                        None,
                        Self::local_type,
                    )?;
                }
                self.builder.add(CLOSE)?;
                self.builder.add(Op::Header(HeaderMark::End))?;
                self.token(&each.close.token, ZERO, None)?;
                self.builder.add(CLOSE)?;
                self.typed_embedded(&each.body, Collapse::Empty, BlankLine::No)
            }
            Simple::Empty(semicolon) => {
                self.builder.add(FORCED)?;
                self.token(&semicolon.token, ZERO, None)
            }
        }
    }

    pub(super) fn typed_block(
        &mut self,
        node: BlockNode<'a>,
        collapse: Collapse,
        leading: BlankLine,
        trailing: BlankLine,
    ) -> Result<(), Unformatted> {
        let block = match node {
            BlockNode::Statements(block) => {
                self.builder.add(Op::Sync(block.open.token.start))?;
                block
            }
            BlockNode::Initializer(static_, block) => {
                self.builder.add(Op::Sync(initializer_start(block).start))?;
                if let Some(keyword) = static_ {
                    self.token(&keyword.token, ZERO, None)?;
                    self.builder.add(SPACE)?;
                }
                block
            }
        };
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
                self.typed_statements(&block.statements)?;
                self.builder.add(CLOSE)?;
                self.builder.add(FORCED)?;
                self.builder.add(CLOSE)?;
                self.builder.add(Op::BlankLine(trailing))?;
                self.mark()?;
                self.token(&block.close.token, PLUS_TWO, None)
            }
        }
    }

    fn typed_catch(&mut self, catch: &'a Catch, trailing: BlankLine) -> Result<(), Unformatted> {
        let start = declared_start(&catch.modifiers.modifiers, catch.first.as_ref().into()).start;
        self.builder.add(SPACE)?;
        self.builder.add(Op::Sync(catch.keyword.token.start))?;
        self.token(&catch.keyword.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        self.token(&catch.open.token, ZERO, None)?;
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.builder.add(Op::Fence)?;
        match (catch.rest.split_last(), catch.dimensions.as_slice()) {
            (None, _) | (Some(_), [_, ..]) => {
                let first = catch.first.as_ref().into();
                self.builder.add(FILL)?;
                self.builder.add(OPEN_ZERO)?;
                self.builder.add(Op::Sync(start))?;
                self.typed_declared(Declared {
                    kind: Declaration::Local,
                    modifiers: Some((
                        &catch.modifiers.modifiers,
                        field_annotation_direction(&catch.modifiers.modifiers),
                    )),
                    ty: match catch.rest.as_slice() {
                        [] => Typing::Split {
                            ty: first,
                            varargs: None,
                        },
                        [_, ..] => Typing::Union(first),
                    },
                    name: Some(&catch.name),
                    dimensions: &catch.dimensions,
                })?;
                self.builder.add(CLOSE)?;
            }
            (Some(((last_bar, last_type), middle)), []) => {
                self.builder.add(OPEN_ZERO)?;
                self.builder.add(OPEN_ZERO)?;
                self.builder.add(Op::Sync(start))?;
                let annotations =
                    self.typed_modifiers(&catch.modifiers.modifiers, Direction::Horizontal, None)?;
                self.inline_annotations(&annotations)?;
                if !annotations.is_empty() {
                    self.builder.add(FILL_SPACE)?;
                }
                self.typed_type_or_void(catch.first.as_ref())?;
                for (bar, alternative) in middle {
                    self.builder.add(SPACE_BREAK)?;
                    self.token(&bar.token, ZERO, None)?;
                    self.builder.add(SPACE)?;
                    self.typed_type_or_void(alternative.as_ref())?;
                }
                self.builder.add(SPACE_BREAK)?;
                self.token(&last_bar.token, ZERO, None)?;
                self.builder.add(SPACE)?;
                self.typed_declared(Declared {
                    kind: Declaration::Local,
                    modifiers: None,
                    ty: Typing::Whole(last_type.as_ref().into()),
                    name: Some(&catch.name),
                    dimensions: &catch.dimensions,
                })?;
                self.builder.add(CLOSE)?;
                self.builder.add(CLOSE)?;
            }
        }
        self.builder.add(CLOSE)?;
        self.token(&catch.close.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        self.typed_block(
            BlockNode::Statements(&catch.body),
            Collapse::Never,
            BlankLine::Preserve,
            trailing,
        )
    }

    pub(super) fn typed_switch(&mut self, switch: &'a Switch) -> Result<(), Unformatted> {
        self.token(&switch.keyword.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        self.token(&switch.selector.open.token, ZERO, None)?;
        self.builder.add(Op::Header(HeaderMark::Start))?;
        self.typed_expression(&switch.selector.expression)?;
        self.builder.add(Op::Header(HeaderMark::End))?;
        self.token(&switch.selector.close.token, ZERO, None)?;
        self.builder.add(SPACE)?;
        self.token(&switch.block.open.token, ZERO, Some(PLUS_TWO))?;
        self.builder.add(Op::BlankLine(BlankLine::No))?;
        self.builder.add(OPEN_PLUS_TWO)?;
        for (index, entry) in switch.block.entries.iter().enumerate() {
            if index > 0 {
                self.builder.add(Op::BlankLine(BlankLine::Preserve))?;
            }
            self.typed_case(entry)?;
        }
        self.builder.add(CLOSE)?;
        self.builder.add(FORCED)?;
        self.builder.add(Op::BlankLine(BlankLine::No))?;
        if !switch.block.entries.is_empty() {
            self.mark()?;
        }
        self.token(&switch.block.close.token, PLUS_FOUR, None)
    }

    fn typed_case(&mut self, entry: &'a Entry) -> Result<(), Unformatted> {
        let label = match entry {
            Entry::Rule { label, .. } | Entry::Group { label, .. } => label,
        };
        let keyword = match label {
            Label::Default(keyword) | Label::Case { keyword, .. } => keyword,
        };
        self.builder.add(Op::Sync(keyword.token.start))?;
        self.mark()?;
        self.builder.add(FORCED)?;
        match entry {
            Entry::Rule { .. } => self.builder.add(OPEN_PLUS_FOUR)?,
            Entry::Group { .. } => self.builder.add(OPEN_ZERO)?,
        }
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
                        CaseLabel::Default(keyword) => self.token(&keyword.token, ZERO, None)?,
                        CaseLabel::Null(constant) | CaseLabel::Constant(constant) => {
                            self.typed_expression(constant)?;
                        }
                        CaseLabel::Pattern(pattern) => self.typed_pattern(pattern)?,
                    }
                }
                self.builder.add(CLOSE)?;
                if let Some(guard) = guard {
                    self.builder.add(FILL_SPACE)?;
                    self.token(&guard.keyword.token, ZERO, None)?;
                    self.builder.add(SPACE)?;
                    self.typed_expression(&guard.condition)?;
                }
            }
        }
        match entry {
            Entry::Group {
                colon, statements, ..
            } => {
                self.token(&colon.token, ZERO, None)?;
                self.builder.add(OPEN_PLUS_TWO)?;
                self.typed_statements(statements)?;
                self.builder.add(CLOSE)?;
                self.builder.add(CLOSE)
            }
            Entry::Rule { arrow, body, .. } => {
                self.builder.add(SPACE)?;
                self.token(&arrow.token, ZERO, None)?;
                match body {
                    RuleBody::Block(block) => {
                        self.builder.add(CLOSE)?;
                        self.builder.add(SPACE)?;
                        self.typed_block(
                            BlockNode::Statements(block),
                            Collapse::Empty,
                            BlankLine::No,
                            BlankLine::No,
                        )?;
                    }
                    RuleBody::Expression {
                        expression: StatementExpression(value),
                        semicolon,
                    } => {
                        self.builder.add(SPACE_BREAK)?;
                        self.builder
                            .add(Op::Sync(operation_start(&value.target.condition).start))?;
                        self.typed_expression(value)?;
                        self.token(&semicolon.token, ZERO, None)?;
                        self.builder.add(CLOSE)?;
                    }
                    RuleBody::Value { value, semicolon } => {
                        self.builder.add(SPACE_BREAK)?;
                        self.typed_expression(value)?;
                        self.builder.add(CLOSE)?;
                        self.token(&semicolon.token, ZERO, None)?;
                    }
                    RuleBody::Throw(thrown) => {
                        self.builder.add(SPACE_BREAK)?;
                        self.builder.add(Op::Sync(thrown.keyword.token.start))?;
                        self.token(&thrown.keyword.token, ZERO, None)?;
                        self.builder.add(SPACE)?;
                        self.typed_expression(&thrown.value)?;
                        self.token(&thrown.semicolon.token, ZERO, None)?;
                        self.builder.add(CLOSE)?;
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
        trailing: &'a Lexeme,
    ) -> Result<(), Unformatted> {
        let fragments = local_fragments(variable);
        match fragments.as_slice() {
            [fragment] => self.typed_declare_one(
                Declaration::Local,
                direction,
                variable,
                *fragment,
                Some(trailing),
                Self::local_type,
            ),
            _ => {
                let typed_modifiers: &'a [Modifier] = match &variable.modifiers {
                    LocalModifiers::Absent => &[],
                    LocalModifiers::Read(modifiers) => &modifiers.modifiers,
                };
                self.builder.add(OPEN_ZERO)?;
                let annotations = self.typed_modifiers(typed_modifiers, direction, None)?;
                self.inline_annotations(&annotations)?;
                if !annotations.is_empty() {
                    self.builder.add(FILL_SPACE)?;
                }
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.builder.add(OPEN_ZERO)?;
                match &variable.ty {
                    TypeOrVoid::Type(ty) => {
                        self.typed_base(&ty.base)?;
                        self.typed_dimensions(&ty.dimensions)?;
                    }
                    void @ TypeOrVoid::Void { .. } => self.typed_type_or_void(void)?,
                }
                for (index, fragment) in fragments.iter().enumerate() {
                    if let Some(comma) = fragment.comma {
                        self.token(&comma.token, ZERO, None)?;
                    }
                    self.builder.add(SPACE_BREAK)?;
                    self.builder.add(OPEN_ZERO)?;
                    self.token(&fragment.declarator.name.token, ZERO, None)?;
                    match (&variable.ty, fragment.comma) {
                        (TypeOrVoid::Type(ty), None) => self.typed_dimensions(
                            ty.dimensions.iter().chain(&fragment.declarator.dimensions),
                        )?,
                        _ => self.typed_dimensions(&fragment.declarator.dimensions)?,
                    }
                    if let Some((equals, value)) = fragment.initializer {
                        self.builder.add(SPACE)?;
                        self.token(&equals.token, ZERO, None)?;
                        self.builder.add(OPEN_PLUS_FOUR)?;
                        self.builder.add(SPACE_BREAK)?;
                        match value {
                            Value::Array(array) => {
                                self.typed_array_initializer(array, Parent::Other)?;
                            }
                            Value::Expression(expression) => {
                                self.typed_expression(expression)?;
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
                Ok(())
            }
        }
    }

    fn typed_declare_one(
        &mut self,
        declaration: Declaration,
        direction: Direction,
        variable: &'a LocalVariable,
        fragment: Fragment<'a>,
        trailing: Option<&'a Lexeme>,
        write_type: impl FnOnce(&mut Self, &'a TypeOrVoid) -> Result<(), Unformatted>,
    ) -> Result<(), Unformatted> {
        let typed_modifiers: &'a [Modifier] = match &variable.modifiers {
            LocalModifiers::Absent => &[],
            LocalModifiers::Read(modifiers) => &modifiers.modifiers,
        };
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
        let annotations =
            self.typed_modifiers(typed_modifiers, direction, Some(annotation_break))?;
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.builder.add(OPEN_ZERO)?;
        self.builder.add(OPEN_ZERO)?;
        let var = self.var(Some(&fragment.declarator.name));
        self.inline_annotations(&annotations)?;
        if !annotations.is_empty() {
            self.builder.add(FILL_SPACE)?;
        }
        let tree = DeclaredTree::variable((&variable.ty).into());
        let dimensions: &[Dimension] = match (&variable.ty, var, tree) {
            (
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
                }),
                Var::Written,
                _,
            ) => {
                self.token(&lexeme.token, ZERO, None)?;
                &[]
            }
            (_, Var::Unwritten, DeclaredTree::Dropped(_)) => &[],
            (ty, _, _) => {
                write_type(self, ty)?;
                &fragment.declarator.dimensions
            }
        };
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
        self.typed_dimensions(dimensions)?;
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        if let Some((equals, value)) = fragment.initializer {
            self.builder.add(SPACE)?;
            self.token(&equals.token, ZERO, None)?;
            match value {
                Value::Array(array) => {
                    self.builder.add(Op::Open(MINUS_FOUR))?;
                    self.builder.add(SPACE)?;
                    self.typed_array_initializer(array, Parent::Other)?;
                }
                Value::Expression(expression) => {
                    self.builder.add(Op::Open(Indent::If(
                        type_break,
                        Box::new(PLUS_FOUR),
                        Box::new(ZERO),
                    )))?;
                    self.builder.add(FILL_SPACE)?;
                    self.typed_expression(expression)?;
                }
            }
            self.builder.add(CLOSE)?;
        }
        let next = self.builder.input.tokens.get(self.builder.next);
        if let (Some(trailing), Some(";")) = (trailing, next.map(|next| next.tok.text)) {
            self.token(&trailing.token, ZERO, None)?;
        }
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)?;
        Ok(())
    }

    fn local_type(&mut self, ty: &'a TypeOrVoid) -> Result<(), Unformatted> {
        match ty {
            TypeOrVoid::Type(ty) => self.field_type(ty),
            void @ TypeOrVoid::Void { .. } => self.typed_type_or_void(void),
        }
    }

    fn resource_type(
        &mut self,
        ty: &'a TypeOrVoid,
        name_dimensions: &'a [Dimension],
    ) -> Result<(), Unformatted> {
        match (ty, name_dimensions) {
            (TypeOrVoid::Type(ty), [_, ..]) => {
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.typed_base(&ty.base)?;
                let mut dimensions = ty.dimensions.iter().chain(name_dimensions);
                self.typed_dimensions(&mut dimensions)?;
                match dimensions.any(|dimension| !dimension.annotations.is_empty()) {
                    true => Err(rejected(
                        self.builder.input_position,
                        "com.google.common.base.VerifyException (...)".to_owned(),
                    )),
                    false => self.builder.add(CLOSE),
                }
            }
            (ty, _) => self.typed_type_or_void(ty),
        }
    }

    fn typed_resources(&mut self, resources: &'a Resources) -> Result<(), Unformatted> {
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
        for (index, (semicolon, resource)) in listed.iter().enumerate() {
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
                    for fragment in local_fragments(variable) {
                        self.typed_declare_one(
                            Declaration::Parameter,
                            field_annotation_direction(modifiers),
                            variable,
                            fragment,
                            None,
                            |visitor, ty| {
                                visitor.resource_type(ty, &fragment.declarator.dimensions)
                            },
                        )?;
                    }
                }
                Resource::Expression(expression) => self.typed_expression(expression)?,
                Resource::Type(class) => {
                    self.builder.add(Op::Sync(class.name.lexeme.token.start))?;
                    self.typed_class(Vec::new(), class)?;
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
        separator: Op<'static>,
    ) -> Result<(), Unformatted> {
        self.typed_expression(&expressions.first.0)?;
        for (comma, expression) in &expressions.rest {
            self.token(&comma.token, ZERO, None)?;
            self.builder.add(separator.clone())?;
            self.typed_expression(&expression.0)?;
        }
        Ok(())
    }

    fn typed_embedded(
        &mut self,
        statement: &'a EmbeddedStatement,
        collapse: Collapse,
        trailing: BlankLine,
    ) -> Result<(), Unformatted> {
        match statement {
            EmbeddedStatement::Simple(simple) => match simple.as_ref() {
                Simple::Block(block) => {
                    self.builder.add(Op::Sync(block.open.token.start))?;
                    self.builder.add(SPACE)?;
                    self.typed_block(
                        BlockNode::Statements(block),
                        collapse,
                        BlankLine::Preserve,
                        trailing,
                    )
                }
                other => {
                    self.builder.add(OPEN_PLUS_TWO)?;
                    self.builder.add(SPACE_BREAK)?;
                    self.typed_simple(other)?;
                    self.builder.add(CLOSE)
                }
            },
            EmbeddedStatement::Executable(executable) => {
                self.builder.add(OPEN_PLUS_TWO)?;
                self.builder.add(SPACE_BREAK)?;
                self.typed_executable(executable)?;
                self.builder.add(CLOSE)
            }
        }
    }

    fn typed_executable(&mut self, executable: &'a Executable) -> Result<(), Unformatted> {
        match executable {
            Executable::Expression {
                expression,
                semicolon,
            } => {
                self.builder.add(Op::Sync(
                    operation_start(&expression.0.target.condition).start,
                ))?;
                self.typed_expression(&expression.0)?;
                self.token(&semicolon.token, ZERO, None)
            }
            Executable::Labeled(labeled) => {
                self.builder.add(Op::Sync(labeled.label.token.start))?;
                self.builder.add(OPEN_ZERO)?;
                self.token(&labeled.label.token, ZERO, None)?;
                self.token(&labeled.colon.token, ZERO, None)?;
                self.builder.add(FORCED)?;
                self.builder.add(CLOSE)?;
                match &labeled.statement {
                    EmbeddedStatement::Simple(simple) => self.typed_simple(simple),
                    EmbeddedStatement::Executable(executable) => self.typed_executable(executable),
                }
            }
        }
    }

    #[expect(
        clippy::type_complexity,
        reason = "an if chain's else-if clauses and its last else"
    )]
    fn typed_clauses(
        typed: &'a If,
        before: Vec<(&'a Lexeme, &'a If)>,
    ) -> (
        Vec<(&'a Lexeme, &'a If)>,
        Option<(&'a Lexeme, &'a EmbeddedStatement)>,
    ) {
        match &typed.otherwise {
            Some((word, EmbeddedStatement::Simple(chained)))
                if let Simple::If(chained) = chained.as_ref() =>
            {
                let mut clauses = before;
                clauses.push((word, chained.as_ref()));
                Self::typed_clauses(chained, clauses)
            }
            Some((word, otherwise)) => (before, Some((word, otherwise))),
            None => (before, None),
        }
    }

    fn typed_compact(
        &mut self,
        typed_modifiers: &'a [Modifier],
        parameters: Option<&'a TypeParameters>,
        block: &'a Block,
    ) -> Result<(), Unformatted> {
        let annotations = self.typed_modifiers(
            leading_modifiers(typed_modifiers, parameters),
            Direction::Vertical,
            None,
        )?;
        self.vertical_annotations(&annotations)?;
        self.builder.add(OPEN_PLUS_FOUR)?;
        let before_name = self.builder.tag();
        let before_type = self.builder.tag();
        self.builder.add(OPEN_ZERO)?;
        if let Some(parameters) = parameters {
            self.token(&parameters.open.token, ZERO, None)?;
            self.typed_type_parameters(parameters, PLUS_FOUR)?;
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
            .map_or("", |token| token.tok.text);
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
                self.typed_statements(&block.statements)?;
                self.builder.add(CLOSE)?;
                self.builder.add(FORCED)?;
                self.builder.add(Op::BlankLine(BlankLine::No))?;
                self.mark()?;
            }
        }
        self.token(&block.close.token, PLUS_TWO, None)
    }

    fn typed_method(&mut self, method: &'a Method, appended: Appended) -> Result<(), Unformatted> {
        let start = method_start(&method.modifiers.modifiers, method);
        self.markdown_javadoc(start);
        self.builder.add(Op::Sync(start.start))?;
        let returned = match &method.returns {
            Returns::Constructor => None,
            Returns::Void { keyword, .. } => Some(ReturnType::Void(keyword)),
            Returns::Value(ty) => Some(ReturnType::Value(ty)),
        };
        let own_typed: &'a [Annotation] = match &method.returns {
            Returns::Void { annotations, .. } => annotations,
            Returns::Value(ty) => &ty.base.annotations,
            Returns::Constructor => &[],
        };
        let own = own_typed.len();
        let type_annotations = self.typed_modifiers(
            leading_modifiers(&method.modifiers.modifiers, method.parameters.as_ref()),
            Direction::Vertical,
            None,
        )?;
        let own_annotations: Vec<&'a Annotation> = own_typed.iter().collect();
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
        if let Some(parameters) = &method.parameters {
            if !leading.is_empty() {
                self.builder.add(FILL_SPACE)?;
            }
            self.token(&parameters.open.token, ZERO, None)?;
            self.typed_type_parameters(parameters, PLUS_FOUR)?;
        }
        if let Some(returns) = returned {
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
                    self.builder.add(Op::Sync(keyword.token.start))?;
                    self.token(&keyword.token, ZERO, None)?;
                    self.typed_dimensions(dimensions)?;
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
                    self.class_members(Class::Names(name, Vec::new()), class, name.start)?;
                    self.typed_dimensions(dimensions)?;
                }
                (ReturnType::Value(value), _) => {
                    self.typed_base(&value.base)?;
                    self.typed_dimensions(&value.dimensions)?;
                }
                (ReturnType::Void(keyword), _) => {
                    self.builder.add(Op::Sync(keyword.token.start))?;
                    self.token(&keyword.token, ZERO, None)?;
                }
            }
            self.builder.add(CLOSE)?;
        }
        if after_parameters || returned.is_some() {
            self.builder.add(Op::Break {
                mode: BreakMode::Fill,
                flat: " ",
                plus_indent: ZERO,
                tag: Some(before_name),
            })?;
        }
        if returned.is_none() {
            self.builder.add(OPEN_ZERO)?;
        }
        match method.returns {
            Returns::Constructor => {
                let input = self.builder.input;
                let next = input
                    .tokens
                    .get(self.builder.next)
                    .map_or("", |token| token.tok.text);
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
        if method.formals.parameters.is_some() {
            self.builder.add(FILL)?;
            self.typed_formals(&method.formals.parameters)?;
        }
        self.token(&method.formals.close.token, ZERO, None)?;
        self.typed_dimensions(&method.dimensions)?;
        if let Some((keyword, first, rest)) = &method.throws {
            self.builder.add(FILL_SPACE)?;
            self.builder.add(OPEN_PLUS_FOUR)?;
            self.token(&keyword.token, ZERO, None)?;
            self.builder.add(FILL_SPACE)?;
            self.typed_type(first)?;
            for (comma, typed) in rest {
                self.token(&comma.token, ZERO, None)?;
                self.builder.add(SPACE_BREAK)?;
                self.typed_type(typed)?;
            }
            self.builder.add(CLOSE)?;
        }
        if let Body::Default { keyword, value, .. } = &method.body {
            self.builder.add(SPACE)?;
            self.token(&keyword.token, ZERO, None)?;
            match valued(value) {
                Valued::NewArray => {
                    self.builder.add(Op::Open(MINUS_FOUR))?;
                    self.builder.add(SPACE)?;
                }
                Valued::Other => {
                    self.builder.add(OPEN_ZERO)?;
                    self.builder.add(FILL_SPACE)?;
                }
            }
            self.typed_element_value(value, Parent::Other)?;
            self.builder.add(CLOSE)?;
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
                        self.typed_statements(&block.statements)?;
                        self.builder.add(CLOSE)?;
                        self.builder.add(FORCED)?;
                        self.builder.add(Op::BlankLine(BlankLine::No))?;
                        self.mark()?;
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
}

#[cfg(test)]
mod tests {
    use super::{
        Formal, Named, declared_start, field_annotation_direction, headed_start, initializer_start,
        leading_modifiers, member_start, unit_item, unit_start, unmodified_start,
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
            ("class A { default static {} }", "default"),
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
    fn when_unmodified_start_with_each_top_level_member_shape_then_returns_the_token_behind_its_modifiers()
     {
        let cases = [
            ("int x;", "int"),
            ("@A int x;", "int"),
            ("@A(1) public java.util.List<String> x;", "java"),
            ("void m() {}", "void"),
            ("public void m() {}", "void"),
            ("static @A String[] m() {}", "String"),
            ("@A <T> void m() {}", "<"),
            ("<T> @A int m() {}", "<"),
        ];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).expect("the source parses");
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{source}");
            };

            let start = unmodified_start(member);

            assert_eq!(&source[start.start..start.end], expected, "{source}");
        }
    }

    #[test]
    fn when_unmodified_start_with_each_other_member_shape_then_returns_its_first_token() {
        let cases = [
            ("class A { ; }", ";"),
            ("class A { public class B {} }", "public"),
            ("class A { static {} }", "static"),
            ("record R() { public R {} }", "public"),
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

            let start = unmodified_start(member);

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
    fn when_formal_with_each_record_component_shape_then_returns_its_name_with_the_dimensions_after_it()
     {
        let cases = [
            ("record R(int a) {}", ("a", vec![])),
            ("record R(A a) {}", ("a", vec![])),
            ("record R(int[] a) {}", ("a", vec![])),
            ("record R(@B int a) {}", ("a", vec![])),
            ("record R(int... a) {}", ("a", vec![])),
            ("record R(int @B ... a) {}", ("a", vec![])),
            ("record R(A record) {}", ("record", vec![])),
            ("record R(int a @B [] [] @B @C []) {}", ("a", vec![1, 0, 2])),
            ("record R(int[] @B ... a @B @C []) {}", ("a", vec![2])),
        ];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).expect("the source parses");
            let [Item::Declaration(declaration)] = unit.unit.items.as_slice() else {
                panic!("{source}");
            };
            let Form::Record { header, .. } = &declaration.form else {
                panic!("{source}");
            };
            let Some((component, _)) = &header.components else {
                panic!("{source}");
            };

            let formal = Formal::from(component);

            let Named::Name {
                name, dimensions, ..
            } = formal.named
            else {
                panic!("{source}");
            };
            let annotations: Vec<usize> = dimensions
                .iter()
                .map(|dimension| dimension.annotations.len())
                .collect();
            assert_eq!(
                (&source[name.token.start..name.token.end], annotations),
                expected,
                "{source}"
            );
        }
    }

    #[test]
    fn when_initializer_start_with_and_without_modifiers_then_returns_its_first_token() {
        let cases = [
            ("class A { {} }", "{"),
            ("class A { static {} }", "static"),
            ("class A { default {} }", "default"),
            ("class A { default static {} }", "default"),
            ("class A { static /* c */ default {} }", "static"),
            ("class A { /** d */ default /* c */ {} }", "default"),
        ];
        for (source, expected) in cases {
            let unit = crate::parser::parse(source).expect("the source parses");
            let [Item::Declaration(declaration)] = unit.unit.items.as_slice() else {
                panic!("{source}");
            };
            let Form::Class { body, .. } = &declaration.form else {
                panic!("{source}");
            };
            let [Member::Initializer { block, .. }] = body.members.as_slice() else {
                panic!("{source}");
            };

            let start = initializer_start(block);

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
