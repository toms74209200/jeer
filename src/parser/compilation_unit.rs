use super::blocks::BlockStatementGrammar;
use super::declarations::{Member, MemberGrammar};
use std::marker::PhantomData;

use super::grammar::{
    Ahead, Any, Attempt, Fail, Failure, Grammar, IDENTIFIER, Input, Lexeme, Message, Opt, Peek,
    Ran, Reason, Route, Rule, Word,
};
use super::modifiers::{Modifiers, ModifiersGrammar, RecoveredAnnotations};
use super::projection::{Construct, Piece, Tree, project};
use super::syntax::NodeKind;
use super::type_declarations::{RecoveredTypeParameters, TypeDeclaration, TypeDeclarationGrammar};
use super::types::{Selection, TYPE, TypeOrVoid};
use super::units::{IMPORT, Import, MODULE_BODY, ModuleBody, PACKAGE_BODY, PackageBody};
use super::{Scan, TypeContext};
use crate::lexer::token::{Keyword, Punct, TokenKind};

#[derive(Clone)]
pub(crate) struct CompilationUnit {
    pub(crate) package: Option<Package>,
    pub(crate) items: Vec<Item>,
}

#[derive(Clone)]
pub(crate) struct Package {
    pub(crate) modifiers: Modifiers,
    pub(crate) keyword: Lexeme,
    pub(crate) body: PackageBody,
}

#[derive(Clone)]
pub(crate) struct Module {
    pub(crate) modifiers: Modifiers,
    pub(crate) open: Option<Lexeme>,
    pub(crate) keyword: Lexeme,
    pub(crate) body: ModuleBody,
}

#[derive(Clone)]
pub(crate) enum Item {
    Import { keyword: Lexeme, body: Box<Import> },
    Empty(Lexeme),
    Module(Box<Module>),
    Declaration(Box<TypeDeclaration>),
    Member(Box<Member>),
}

#[derive(Clone, Copy)]
enum Packaged {
    Declared,
    Absent,
}

#[derive(Clone, Copy)]
enum Turn {
    First,
    Later,
}

#[derive(Clone, Copy)]
enum Carried {
    Annotations,
    Nothing,
}

enum Start {
    Declaration,
    Member,
    Statement,
    Empty,
    Refused,
    Recovered,
}

#[derive(Clone, Copy)]
pub(super) struct CompilationUnitGrammar;

impl Grammar for CompilationUnitGrammar {
    type Output = CompilationUnit;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, CompilationUnit> {
        let (package, carried, after) = package(input)?;
        let packaged = match package {
            Some(_) => Packaged::Declared,
            None => Packaged::Absent,
        };
        let (items, rest) = items(Vec::new(), packaged, Turn::First, carried, after)?;
        let member = items.iter().any(|item| matches!(item, Item::Member(_)));
        match (&package, member) {
            (Some(package), true) => {
                Fail(Message::CompactSourcePackage, Rule::Current, PhantomData).run(Input {
                    pos: package.keyword.at,
                    ..rest
                })
            }
            (_, _) => Ok((CompilationUnit { package, items }, rest)),
        }
    }
}

fn package(input: Input<'_>) -> Result<(Option<Package>, Carried, Input<'_>), Failure> {
    let kind = |at: Input<'_>, ahead: usize| {
        at.scan
            .scanned
            .lexeme(at.pos + ahead)
            .map_or(TokenKind::Eof, |lexeme| lexeme.token.kind)
    };
    let (modifiers, after) = match kind(input, 0) {
        TokenKind::Punct(Punct::At) => ModifiersGrammar.run(input)?,
        _ => (Modifiers::default(), input),
    };
    match (kind(after, 0), kind(input, 0)) {
        (TokenKind::Keyword(Keyword::Package), _) => {
            let modifiers = modifiers.unmodified(after)?;
            let (keyword, after) = Any.run(after)?;
            let (body, rest) = PACKAGE_BODY.run(after)?;
            Ok((
                Some(Package {
                    modifiers,
                    keyword,
                    body,
                }),
                Carried::Nothing,
                rest,
            ))
        }
        (TokenKind::Eof, _) => Ok((None, Carried::Nothing, after)),
        (_, TokenKind::Punct(Punct::At)) => Ok((None, Carried::Annotations, input)),
        (_, _) => Ok((None, Carried::Nothing, input)),
    }
}

fn items(
    mut read: Vec<Item>,
    packaged: Packaged,
    turn: Turn,
    carried: Carried,
    input: Input<'_>,
) -> Ran<'_, Vec<Item>> {
    let kind = |at: Input<'_>, ahead: usize| {
        at.scan
            .scanned
            .lexeme(at.pos + ahead)
            .map_or(TokenKind::Eof, |lexeme| lexeme.token.kind)
    };
    let (semicolons, after) = match (turn, carried) {
        (Turn::First, Carried::Nothing) => semicolons(Vec::new(), input)?,
        (_, _) => (Vec::new(), input),
    };
    let first = semicolons.first().map(|semicolon| semicolon.at);
    match (kind(after, 0), turn, carried, first) {
        (TokenKind::Eof, _, _, _) => {
            read.extend(semicolons.into_iter().map(Item::Empty));
            Ok((read, after))
        }
        (TokenKind::Keyword(Keyword::Import), Turn::First, Carried::Nothing, Some(at)) => {
            Fail(Message::ExtraneousSemicolon, Rule::Earlier(at), PhantomData).run(after)
        }
        (TokenKind::Keyword(Keyword::Import), Turn::First, Carried::Nothing, None) => {
            let (keyword, after) = Any.run(after)?;
            let (body, rest) = IMPORT.run(after)?;
            read.push(Item::Import {
                keyword,
                body: Box::new(body),
            });
            items(read, packaged, turn, carried, rest)
        }
        (_, _, _, _) => {
            let (modifiers, declared) = match (kind(after, 0), carried) {
                (TokenKind::Punct(Punct::Semicolon), Carried::Nothing) => {
                    (Modifiers::default(), after)
                }
                (_, _) => ModifiersGrammar.run(after)?,
            };
            match (turn, kind(declared, 0), first) {
                (Turn::First, TokenKind::Identifier, Some(at)) => {
                    Fail(Message::ExtraneousSemicolon, Rule::Earlier(at), PhantomData).run(declared)
                }
                (Turn::First, TokenKind::Identifier, None) => match module(modifiers, declared)? {
                    Some((module, rest)) => {
                        read.push(Item::Module(Box::new(module)));
                        Ok((read, rest))
                    }
                    None => definition(read, packaged, carried, after, declared),
                },
                (_, _, _) => {
                    read.extend(semicolons.into_iter().map(Item::Empty));
                    definition(read, packaged, carried, after, declared)
                }
            }
        }
    }
}

fn semicolons(mut read: Vec<Lexeme>, input: Input<'_>) -> Ran<'_, Vec<Lexeme>> {
    let kind = |at: Input<'_>, ahead: usize| {
        at.scan
            .scanned
            .lexeme(at.pos + ahead)
            .map_or(TokenKind::Eof, |lexeme| lexeme.token.kind)
    };
    match kind(input, 0) {
        TokenKind::Punct(Punct::Semicolon) => {
            let (semicolon, rest) = Any.run(input)?;
            read.push(semicolon);
            semicolons(read, rest)
        }
        _ => Ok((read, input)),
    }
}

fn module(modifiers: Modifiers, input: Input<'_>) -> Result<Option<(Module, Input<'_>)>, Failure> {
    let (open, after) = Opt(Word("open")).run(input)?;
    match (Opt(Word("module")).run(after)?, open) {
        ((Some(_), _), _) => {
            let modifiers = modifiers.unmodified(after)?;
            let (keyword, after) = Any.run(after)?;
            let (body, rest) = MODULE_BODY.run(after)?;
            Ok(Some((
                Module {
                    modifiers,
                    open,
                    keyword,
                    body,
                },
                rest,
            )))
        }
        ((None, _), Some(_)) => Fail(Message::ExpectedModule, Rule::Current, PhantomData)
            .run(after)
            .map(|(module, _)| module),
        ((None, _), None) => Ok(None),
    }
}

fn definition<'a>(
    mut read: Vec<Item>,
    packaged: Packaged,
    carried: Carried,
    input: Input<'a>,
    declared: Input<'a>,
) -> Ran<'a, Vec<Item>> {
    let expected = match packaged {
        Packaged::Declared => Message::TypeDeclarationExpected,
        Packaged::Absent => Message::DefinitionExpected,
    };
    let refused = || {
        let (_, stood) = Opt(IDENTIFIER).run(declared)?;
        Fail(expected, Rule::Earlier(declared.pos), PhantomData).run(stood)
    };
    let rest = match start(carried, input, declared)? {
        Start::Declaration => {
            let (declaration, rest) = TypeDeclarationGrammar.run(input)?;
            read.push(Item::Declaration(Box::new(declaration)));
            rest
        }
        Start::Member => {
            let member = |attempt: Attempt| {
                MemberGrammar(TypeContext::TopLevel).run(Input {
                    scan: Scan {
                        attempt,
                        ..input.scan
                    },
                    ..input
                })
            };
            let (member, rest) = member(Attempt::Speculated).or_else(|refused| {
                let trial = member(Attempt::Trial);
                match trial.as_ref().map_err(|failure| failure.reason.route()) {
                    Err(Route::Logged) => trial,
                    Ok(_) | Err(Route::Reported) => Err(Failure {
                        committed: refused.committed,
                        reason: Reason::ReadPast(input.scan.error(refused)),
                    }),
                }
            })?;
            read.push(Item::Member(Box::new(member)));
            Input {
                scan: Scan {
                    attempt: input.scan.attempt,
                    ..rest.scan
                },
                ..rest
            }
        }
        Start::Statement => {
            let (_, rest) = BlockStatementGrammar.run(declared)?;
            return Fail(
                Message::StatementNotExpected(Route::Logged),
                Rule::Earlier(declared.pos),
                PhantomData,
            )
            .run(rest);
        }
        Start::Empty => {
            let (semicolon, rest) = Any.run(declared)?;
            read.push(Item::Empty(semicolon));
            rest
        }
        Start::Refused => return refused(),
        Start::Recovered => {
            return refused().map_err(|failure| Failure {
                committed: failure.committed,
                reason: Reason::ReadPast(declared.scan.error(failure)),
            });
        }
    };
    items(read, packaged, Turn::Later, Carried::Nothing, rest)
}

fn start(carried: Carried, input: Input<'_>, declared: Input<'_>) -> Result<Start, Failure> {
    let kind = |at: Input<'_>, ahead: usize| {
        at.scan
            .scanned
            .lexeme(at.pos + ahead)
            .map_or(TokenKind::Eof, |lexeme| lexeme.token.kind)
    };
    let record = Peek(Ahead(Word("record"), IDENTIFIER)).run(declared);
    Ok(match (kind(declared, 0), record, carried) {
        (
            TokenKind::Keyword(Keyword::Class | Keyword::Interface | Keyword::Enum)
            | TokenKind::Punct(Punct::At),
            _,
            _,
        )
        | (_, Ok(_), _) => Start::Declaration,
        (TokenKind::Punct(Punct::Semicolon), _, Carried::Nothing) if input.pos == declared.pos => {
            Start::Empty
        }
        (first, _, _) => match (speculated(declared)?, first) {
            (
                Start::Refused,
                TokenKind::Keyword(
                    Keyword::If
                    | Keyword::While
                    | Keyword::Do
                    | Keyword::Switch
                    | Keyword::Return
                    | Keyword::Try
                    | Keyword::For
                    | Keyword::Break
                    | Keyword::Continue
                    | Keyword::Throw,
                ),
            ) => Start::Statement,
            (found, _) => found,
        },
    })
}

#[derive(Clone, Copy)]
enum Parameters {
    Typed,
    Untyped,
}

fn speculated(input: Input<'_>) -> Result<Start, Failure> {
    let input = Input {
        scan: Scan {
            attempt: Attempt::Speculated,
            ..input.scan
        },
        ..input
    };
    let kind = |at: Input<'_>, ahead: usize| {
        at.scan
            .scanned
            .lexeme(at.pos + ahead)
            .map_or(TokenKind::Eof, |lexeme| lexeme.token.kind)
    };
    let (parameters, after) = match kind(input, 0) {
        TokenKind::Punct(Punct::Lt) => RecoveredTypeParameters
            .run(input)
            .map_or((Parameters::Untyped, input), |((), rest)| {
                (Parameters::Typed, rest)
            }),
        _ => (Parameters::Untyped, input),
    };
    let after = match RecoveredAnnotations.run(after) {
        Ok((_, after)) => after,
        Err(failure) if let Route::Logged = failure.reason.route() => return Err(failure),
        Err(_) => return Ok(Start::Refused),
    };
    Ok(match kind(after, 0) {
        TokenKind::Identifier if kind(after, 1) == TokenKind::Punct(Punct::LParen) => Start::Member,
        TokenKind::Keyword(Keyword::Void) => match kind(after, 1) {
            TokenKind::Identifier if kind(after, 2) == TokenKind::Punct(Punct::LParen) => {
                Start::Member
            }
            _ => Start::Refused,
        },
        first => match (TYPE.run(after), first) {
            (Ok((ty, named)), _) => match TypeOrVoid::Type(ty).select(named) {
                Ok((selection, named)) => match (kind(named, 0), selection) {
                    (TokenKind::Identifier, _) => match (kind(named, 1), parameters) {
                        (TokenKind::Punct(Punct::LParen), _)
                        | (
                            TokenKind::Punct(Punct::Assign | Punct::Semicolon),
                            Parameters::Untyped,
                        ) => Start::Member,
                        (_, _) => Start::Refused,
                    },
                    (
                        TokenKind::Punct(Punct::Lt | Punct::ColonColon),
                        Selection::Plain(TypeOrVoid::Type(ty)),
                    ) if !ty.dimensions.is_empty() && kind(named, 1) == TokenKind::Eof => {
                        Start::Recovered
                    }
                    (_, _) => Start::Refused,
                },
                Err(failure) if let Route::Logged = failure.reason.route() => return Err(failure),
                Err(_) => Start::Refused,
            },
            (Err(failure), _) if let Route::Logged = failure.reason.route() => return Err(failure),
            (Err(_), TokenKind::Identifier) => Start::Recovered,
            (Err(_), TokenKind::Punct(Punct::Lt)) if kind(after, 1) == TokenKind::Eof => {
                Start::Recovered
            }
            (Err(_), _) => Start::Refused,
        },
    })
}

impl From<CompilationUnit> for Tree {
    fn from(unit: CompilationUnit) -> Self {
        Tree {
            kind: NodeKind::CompilationUnit,
            children: unit
                .package
                .map(|package| {
                    Piece::Tree(project(Construct::Package {
                        modifiers: Tree::from(package.modifiers),
                        keyword: package.keyword,
                        body: package.body,
                    }))
                })
                .into_iter()
                .chain(unit.items.into_iter().map(|item| match item {
                    Item::Import { keyword, body } => Piece::Tree(project(Construct::Import {
                        keyword,
                        body: *body,
                    })),
                    Item::Empty(semicolon) => Piece::Tree(Tree {
                        kind: NodeKind::EmptyDecl,
                        children: vec![Piece::Token(semicolon)],
                    }),
                    Item::Module(module) => Piece::Tree(project(Construct::Module {
                        modifiers: Tree::from(module.modifiers),
                        open: module.open,
                        keyword: module.keyword,
                        body: module.body,
                    })),
                    Item::Declaration(declaration) => Piece::Tree(Tree::from(*declaration)),
                    Item::Member(member) => Piece::Tree(Tree::from(*member)),
                }))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::parser::{Diagnostic, ParseError};
    type Case<'c> = (&'c str, Result<&'c str, (usize, &'c str)>);

    #[test]
    fn when_parse_with_a_top_level_then_returns_its_tree_or_javac_s_error() {
        let cases: [Case; 213] = [
            ("", Ok("(CompilationUnit)")),
            ("@A", Ok("(CompilationUnit)")),
            ("@A\n", Ok("(CompilationUnit)")),
            ("@A(b = 1)", Ok("(CompilationUnit)")),
            ("@A @B", Ok("(CompilationUnit)")),
            ("@A public", Ok("(CompilationUnit)")),
            ("@sealed", Ok("(CompilationUnit)")),
            ("@X(new B() { })", Ok("(CompilationUnit)")),
            ("@X(new B() { void f() { } })", Ok("(CompilationUnit)")),
            ("@X(new B() { int x; })", Ok("(CompilationUnit)")),
            (
                "@X(new B() { void f() { int x; } })",
                Ok("(CompilationUnit)"),
            ),
            ("public", Err((6, "reached end of file while parsing"))),
            (
                "package a; @A",
                Err((13, "reached end of file while parsing")),
            ),
            (
                "import a.B; @A",
                Err((14, "reached end of file while parsing")),
            ),
            ("; @A", Err((4, "reached end of file while parsing"))),
            ("@A sealed", Err((3, "reached end of file while parsing"))),
            (
                "@A @interface",
                Err((13, "reached end of file while parsing")),
            ),
            (
                "package a;",
                Ok("(CompilationUnit (PackageDecl (Modifiers) (QualifiedName)))"),
            ),
            (
                "@A package a.b;",
                Ok(
                    "(CompilationUnit (PackageDecl (Modifiers (Annotation (QualifiedName))) (QualifiedName)))",
                ),
            ),
            (
                "import a.B;\nimport static a.B.*;",
                Ok("(CompilationUnit (ImportDecl) (ImportDecl))"),
            ),
            (
                ";\nclass A {}",
                Ok("(CompilationUnit (EmptyDecl) (ClassDecl (Modifiers) (ClassBody)))"),
            ),
            (
                "package a;\n;\nclass A {}",
                Ok(
                    "(CompilationUnit (PackageDecl (Modifiers) (QualifiedName)) (EmptyDecl) (ClassDecl (Modifiers) (ClassBody)))",
                ),
            ),
            (
                "class A {}\n;",
                Ok("(CompilationUnit (ClassDecl (Modifiers) (ClassBody)) (EmptyDecl))"),
            ),
            (
                "module m {}",
                Ok("(CompilationUnit (ModuleDecl (Modifiers) (QualifiedName)))"),
            ),
            (
                "open module m {}",
                Ok("(CompilationUnit (ModuleDecl (Modifiers) (QualifiedName)))"),
            ),
            (
                "@A open module m {}",
                Ok(
                    "(CompilationUnit (ModuleDecl (Modifiers (Annotation (QualifiedName))) (QualifiedName)))",
                ),
            ),
            (
                "@A class A {}",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers (Annotation (QualifiedName))) (ClassBody)))",
                ),
            ),
            (
                "void f() {}",
                Ok(
                    "(CompilationUnit (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block)))",
                ),
            ),
            (
                "int x;",
                Ok(
                    "(CompilationUnit (FieldDecl (Modifiers) (PrimitiveType) (VariableDeclarator)))",
                ),
            ),
            (
                "A() {}",
                Ok("(CompilationUnit (ConstructorDecl (Modifiers) (FormalParameters) (Block)))"),
            ),
            (
                "<T> A() {}",
                Ok(
                    "(CompilationUnit (ConstructorDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (FormalParameters) (Block)))",
                ),
            ),
            (
                "record R() {}",
                Ok("(CompilationUnit (RecordDecl (Modifiers) (RecordHeader) (ClassBody)))"),
            ),
            (
                "@interface A {}",
                Ok("(CompilationUnit (AnnotationTypeDecl (Modifiers) (ClassBody)))"),
            ),
            (
                "package a;\nvoid f() {}\nimport b.C;",
                Err((23, "class, interface, enum, or record expected")),
            ),
            (";\nString s;", Err((0, "extraneous semicolon"))),
            (
                "@A ;",
                Err((
                    3,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            ("open ;", Err((5, "expected 'module'"))),
            (";\n;\nimport a.B;", Err((0, "extraneous semicolon"))),
            (
                "package a;\n;\nimport b.C;",
                Err((11, "extraneous semicolon")),
            ),
            (
                "class A {}\n;\nimport a.B;",
                Err((
                    13,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "void f() {}\nimport a.B;",
                Err((
                    12,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "@A import a.B;",
                Err((
                    3,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "package a;\nint x;",
                Err((0, "compact source file should not have package declaration")),
            ),
            (
                "a.B() {}",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (";\nrecord R() {}", Err((0, "extraneous semicolon"))),
            (
                "static open module m {}",
                Err((12, "modifier static not allowed here")),
            ),
            (
                "if (a) {}",
                Err((
                    0,
                    "statements not expected outside of methods and initializers",
                )),
            ),
            ("if (a {}", Err((5, "')' expected"))),
            ("int x = 1", Err((9, "reached end of file while parsing"))),
            (
                "module m {}\nclass A {}",
                Err((11, "<end of input> expected")),
            ),
            (
                "public open module m {}",
                Err((12, "modifier public not allowed here")),
            ),
            (
                "@A\npackage a;\n@B package b;",
                Err((17, "class, interface, enum, or record expected")),
            ),
            (
                "<T> @A int f() {}",
                Ok(
                    "(CompilationUnit (MethodDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (PrimitiveType (Annotation (QualifiedName))) (FormalParameters) (Block)))",
                ),
            ),
            (
                "<T> @A void f() {}",
                Ok(
                    "(CompilationUnit (MethodDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (VoidType (Annotation (QualifiedName))) (FormalParameters) (Block)))",
                ),
            ),
            (
                "@B <T> @A String f() {}",
                Ok(
                    "(CompilationUnit (MethodDecl (Modifiers (Annotation (QualifiedName))) (TypeParameters (TypeParameter (Modifiers))) (ClassType (Annotation (QualifiedName))) (FormalParameters) (Block)))",
                ),
            ),
            (
                "<T> @Q B() {}",
                Ok(
                    "(CompilationUnit (ConstructorDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (Annotation (QualifiedName)) (FormalParameters) (Block)))",
                ),
            ),
            (
                "<T> @A( int f() {}",
                Ok(
                    "(CompilationUnit (ConstructorDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (Annotation (QualifiedName) (AnnotationArguments (PrimitiveType))) (FormalParameters) (Block)))",
                ),
            ),
            (
                "<T> @P @A(long[] f() {}",
                Ok(
                    "(CompilationUnit (ConstructorDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (Annotation (QualifiedName)) (Annotation (QualifiedName) (AnnotationArguments (ArrayType (PrimitiveType) (Dimension)))) (FormalParameters) (Block)))",
                ),
            ),
            (
                "class C { <T> @A( int f() {} }",
                Err((22, "'.class' expected")),
            ),
            (
                "@P <T> @Q @R B() {}",
                Ok(
                    "(CompilationUnit (ConstructorDecl (Modifiers (Annotation (QualifiedName))) (TypeParameters (TypeParameter (Modifiers))) (Annotation (QualifiedName)) (Annotation (QualifiedName)) (FormalParameters) (Block)))",
                ),
            ),
            (
                "class A {} <T> @Q A() {}",
                Ok(
                    "(CompilationUnit (ClassDecl (Modifiers) (ClassBody)) (ConstructorDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (Annotation (QualifiedName)) (FormalParameters) (Block)))",
                ),
            ),
            (
                "<T> @X((var a.b, d) -> 1) A f",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "<T> @X((var[] a.b) -> 1 1) int f() { }",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "<T> @X((int c, var a.b) -> 1) A f",
                Err((7, "invalid lambda parameter declaration (...)")),
            ),
            (
                "<T> @X((var a.b, int c, var d) -> 1) A f",
                Err((7, "invalid lambda parameter declaration (...)")),
            ),
            (
                "<T> @1 int f() {}",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "<T> @this int f() {}",
                Err((
                    5,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "<T> @assert int f() {}",
                Err((
                    5,
                    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "<T> @enum int f() {}",
                Err((
                    5,
                    "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
                )),
            ),
            ("<T> @_ int f() {}", Err((5, "underscore not allowed here"))),
            (
                "<T> @A.this int f() {}",
                Err((
                    7,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "<T> @A.assert int f() {}",
                Err((
                    7,
                    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "class C { @A({1 int f() {} }",
                Err((15, "annotation is missing element value")),
            ),
            (
                "class C { @A({,) int f() {} }",
                Err((15, "annotation is missing element value")),
            ),
            (
                "<T> @A({,) int f() {}",
                Err((9, "annotation is missing element value")),
            ),
            ("<T> @ int f() {}", Err((5, "<identifier> expected"))),
            ("<T> @ void f() {}", Err((5, "<identifier> expected"))),
            ("<T> @A. int f() {}", Err((7, "<identifier> expected"))),
            (
                "<T> @A(x=) int f() {}",
                Err((9, "illegal start of expression")),
            ),
            ("<T> @A(x=1 int f() {}", Err((10, "')' expected"))),
            (
                "<T> @A(x,) int f() {}",
                Err((9, "illegal start of expression")),
            ),
            ("<T> @A(@) int f() {}", Err((8, "<identifier> expected"))),
            (
                "<T> @A({) int f() {}",
                Err((8, "illegal start of expression")),
            ),
            (
                "<T> @A({1,,}) int f() {}",
                Err((10, "illegal start of expression")),
            ),
            ("<T> @A({,} int f() {}", Err((10, "')' expected"))),
            ("<T> @ @B int f() {}", Err((5, "<identifier> expected"))),
            (
                "<T> @A(x=]) int f() {}",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "<T> @A(1 + ]) int f() {}",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "<T> @A(-) int f() {}",
                Err((8, "illegal start of expression")),
            ),
            (
                "<T> @A(*x) int f() {}",
                Err((7, "illegal start of expression")),
            ),
            (
                "<T> @A(a ? : b) int f() {}",
                Err((11, "illegal start of expression")),
            ),
            (
                "<T> @A(assert=1) int f() {}",
                Err((
                    7,
                    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
                )),
            ),
            ("<T> @A(int) int f() {}", Err((10, "'.class' expected"))),
            (
                "<T> @A(a ? b = - : d) int f() {}",
                Err((17, "illegal start of expression")),
            ),
            (
                "<T> @A(a instanceof B + -) int f() {}",
                Err((25, "illegal start of expression")),
            ),
            ("<T> @A(int[) int f() {}", Err((11, "']' expected"))),
            ("<T> @A(<) int f() {}", Err((8, "illegal start of type"))),
            ("<T> @A(int.x) int f() {}", Err((11, "class expected"))),
            (
                "<T> @A(int @B [].class.y++ + -) int f() {}",
                Err((
                    22,
                    "no annotations are allowed in the type of a class literal",
                )),
            ),
            (
                "<T> @A((-)) int f() {}",
                Err((9, "illegal start of expression")),
            ),
            (
                "<T> @A(f(-)) int f() {}",
                Err((10, "illegal start of expression")),
            ),
            ("<T> @A(a.) int f() {}", Err((9, "<identifier> expected"))),
            ("<T> @A(new) int f() {}", Err((10, "<identifier> expected"))),
            (
                "<T> @A(a instanceof ) int f() {}",
                Err((20, "illegal start of type")),
            ),
            (
                "<T> @A(-@B) int f() {}",
                Err((10, "illegal start of expression")),
            ),
            (
                "<T> @A(1 + @B x) int f() {}",
                Err((11, "illegal start of expression")),
            ),
            ("<T> @A(a[]) int f() {}", Err((10, "'.class' expected"))),
            (
                "<T> @A(a[-]) int f() {}",
                Err((10, "illegal start of expression")),
            ),
            (
                "<T> @A(a @B) int f() {}",
                Err((9, "illegal start of expression")),
            ),
            (
                "<T> @A(a.@B) int f() {}",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "<T> @A(a.assert.<T>f()) int f() {}",
                Err((
                    9,
                    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "<T> @A(a.assert.class) int f() {}",
                Err((
                    9,
                    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "<T> @A(new(-)) int f() {}",
                Err((10, "<identifier> expected")),
            ),
            ("<T> @A(new int) int f() {}", Err((14, "'[' expected"))),
            (
                "<T> @A(new a.) int f() {}",
                Err((13, "<identifier> expected")),
            ),
            (
                "<T> @A(a instanceof B.) int f() {}",
                Err((22, "<identifier> expected")),
            ),
            (
                "<T> @A(f().) int f() {}",
                Err((11, "<identifier> expected")),
            ),
            (
                "<T> @A(a[1].) int f() {}",
                Err((12, "<identifier> expected")),
            ),
            (
                "<T> @A(new a[1].) int f() {}",
                Err((16, "<identifier> expected")),
            ),
            (
                "<T> @A(new a()[) int f() {}",
                Err((15, "illegal start of expression")),
            ),
            (
                "<T> @A(new int[]) int f() {}",
                Err((16, "array dimension missing")),
            ),
            (
                "<T> @A(this.) int f() {}",
                Err((12, "<identifier> expected")),
            ),
            (
                "<T> @A(super.) int f() {}",
                Err((13, "<identifier> expected")),
            ),
            (
                "<T> @A(\"s\".) int f() {}",
                Err((11, "<identifier> expected")),
            ),
            (
                "<T> @A((int) -) int f() {}",
                Err((14, "illegal start of expression")),
            ),
            (
                "<T> @A(1 + ]) int f() {}",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "<T> @A(f()::) int f() {}",
                Err((12, "<identifier> expected")),
            ),
            (
                "<T> @A(f().<T>g(-)) int f() {}",
                Err((17, "illegal start of expression")),
            ),
            ("<T> @A(f().super) int f() {}", Err((16, "'(' expected"))),
            (
                "<T> @A(f().class.) int f() {}",
                Err((11, "<identifier> expected")),
            ),
            (
                "<T> @A(f().@B) int f() {}",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "<T> @A(f() @B) int f() {}",
                Err((11, "illegal start of expression")),
            ),
            (
                "<T> @A(f() @B.) int f() {}",
                Err((14, "<identifier> expected")),
            ),
            (
                "<T> @A(f()++ -) int f() {}",
                Err((14, "illegal start of expression")),
            ),
            (
                "<T> @A((a).) int f() {}",
                Err((11, "<identifier> expected")),
            ),
            (
                "<T> @A(int[].class.) int f() {}",
                Err((19, "<identifier> expected")),
            ),
            (
                "<T> @A(new int[] {{1,}, ,}) int f() {}",
                Err((24, "illegal start of expression")),
            ),
            (
                "<T> @A(new int[] {,}.) int f() {}",
                Err((21, "<identifier> expected")),
            ),
            (
                "<T> @A(new int[1][-]) int f() {}",
                Err((19, "illegal start of expression")),
            ),
            (
                "<T> @A(new int[1][].) int f() {}",
                Err((20, "<identifier> expected")),
            ),
            (
                "<T> @A(new int[1] {}) int f() {}",
                Err((
                    18,
                    "array creation with both dimension expression and initialization is illegal",
                )),
            ),
            (
                "<T> @A(new a @B [-]) int f() {}",
                Err((18, "illegal start of expression")),
            ),
            (
                "<T> @A(this(-)) int f() {}",
                Err((13, "illegal start of expression")),
            ),
            (
                "<T> @A(super(-)) int f() {}",
                Err((14, "illegal start of expression")),
            ),
            (
                "<T> @A(super::) int f() {}",
                Err((14, "<identifier> expected")),
            ),
            (
                "<T> @A(super.<T>f(-)) int f() {}",
                Err((19, "illegal start of expression")),
            ),
            (
                "<T> @A((a & b) -) int f() {}",
                Err((16, "illegal start of expression")),
            ),
            (
                "<T> @A((a, b) -> a) int f() {}",
                Ok(
                    "(CompilationUnit (MethodDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (PrimitiveType (Annotation (QualifiedName) (AnnotationArguments (Lambda (LambdaParameters) (Name))))) (FormalParameters) (Block)))",
                ),
            ),
            (
                "<T> @A(f().new a()) int f() {}",
                Ok(
                    "(CompilationUnit (MethodDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (PrimitiveType (Annotation (QualifiedName) (AnnotationArguments (NewClass (MethodCall (Name) (Arguments)) (ClassType) (Arguments))))) (FormalParameters) (Block)))",
                ),
            ),
            (
                "<T> @A(f()::new) int f() {}",
                Ok(
                    "(CompilationUnit (MethodDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (PrimitiveType (Annotation (QualifiedName) (AnnotationArguments (MethodReference (MethodCall (Name) (Arguments)))))) (FormalParameters) (Block)))",
                ),
            ),
            (
                "<T> @A(f()::<a>g) int f() {}",
                Ok(
                    "(CompilationUnit (MethodDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (PrimitiveType (Annotation (QualifiedName) (AnnotationArguments (MethodReference (MethodCall (Name) (Arguments)) (TypeArguments (ClassType)))))) (FormalParameters) (Block)))",
                ),
            ),
            (
                "<T> @A(f()::<a>.) int f() {}",
                Err((15, "<identifier> expected")),
            ),
            (
                "<T> @A(f()::new.) int f() {}",
                Err((16, "<identifier> expected")),
            ),
            (
                "<T> @A(f().new a(-)) int f() {}",
                Err((18, "illegal start of expression")),
            ),
            (
                "<T> @A(a.new b(-)) int f() {}",
                Err((16, "illegal start of expression")),
            ),
            (
                "<T> @A(f().new <b> @B a<c>(-)) int f() {}",
                Err((28, "illegal start of expression")),
            ),
            (
                "<T> @A((int.) a) int f() {}",
                Err((12, "<identifier> expected")),
            ),
            (
                "<T> @A((a & b.) c) int f() {}",
                Err((14, "<identifier> expected")),
            ),
            ("<T> @A(void.) int f() {}", Err((12, "class expected"))),
            (
                "<T> @A(void.class.) int f() {}",
                Err((18, "<identifier> expected")),
            ),
            (
                "<T> @A(void) int f() {}",
                Err((7, "illegal start of expression")),
            ),
            (
                "<T> @A(a -> -) int f() {}",
                Err((13, "illegal start of expression")),
            ),
            (
                "<T> @A(assert -> a) int f() {}",
                Err((
                    7,
                    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "<T> @A(enum -> a) int f() {}",
                Err((
                    7,
                    "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "<T> @A((a) -> -) int f() {}",
                Err((15, "illegal start of expression")),
            ),
            (
                "<T> @A((int a) -> -) int f() {}",
                Err((19, "illegal start of expression")),
            ),
            (
                "<T> @A(f().<-) int f() {}",
                Err((12, "illegal start of type")),
            ),
            (
                "<T> @A(f().<a, -) int f() {}",
                Err((15, "illegal start of type")),
            ),
            (
                "<T> @A(f().<a>>g(-)) int f() {}",
                Err((14, "<identifier> expected")),
            ),
            (
                "<T> @A(new a<b>[-]) int f() {}",
                Err((17, "illegal start of expression")),
            ),
            (
                "<T> @A(new a<?>.b<c>[-]) int f() {}",
                Err((22, "illegal start of expression")),
            ),
            (
                "<T> @A(a.<-) int f() {}",
                Err((10, "illegal start of type")),
            ),
            (
                "<T> @A(a.<b>c.d) int f() {}",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "<T> @A(a.super.<-) int f() {}",
                Err((16, "illegal start of type")),
            ),
            (
                "<T> @A(super.<-) int f() {}",
                Err((14, "illegal start of type")),
            ),
            (
                "<T> @A(f()::<-) int f() {}",
                Err((13, "illegal start of type")),
            ),
            (
                "<T> @A((int a, -) -> a) int f() {}",
                Err((7, "invalid lambda parameter declaration (...)")),
            ),
            (
                "<T> @A((var[] a) -> a) int f() {}",
                Err((14, "'var' is not allowed as an element type of an array")),
            ),
            (
                "<T> @A((int... a, int b) -> a) int f() {}",
                Err((15, "varargs parameter must be the last parameter")),
            ),
            (
                "<T> @A((final a) -> a) int f() {}",
                Err((15, "<identifier> expected")),
            ),
            ("<T> @A(a -> {-}) int f() {}", Err((13, "not a statement"))),
            (
                "<T> @A(a -> {++-;}) int f() {}",
                Err((16, "illegal start of expression")),
            ),
            (
                "<T> @A(a -> {b + c * -}) int f() {}",
                Err((15, "not a statement")),
            ),
            (
                "<T> @A(a -> {b * c + -}) int f() {}",
                Err((19, "not a statement")),
            ),
            (
                "<T> @A(a -> {b instanceof c + -}) int f() {}",
                Err((28, "not a statement")),
            ),
            (
                "<T> @A(a -> {b == c instanceof d}) int f() {}",
                Err((15, "not a statement")),
            ),
            (
                "<T> @A(a -> {b ? c : -}) int f() {}",
                Err((15, "not a statement")),
            ),
            (
                "<T> @A(a -> {b = -; -}) int f() {}",
                Err((20, "not a statement")),
            ),
            (
                "<T> @A(a -> {b(); -}) int f() {}",
                Err((18, "not a statement")),
            ),
            (
                "<T> @A(a -> {b(-) ) int f() {}",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            ("<T> @A(super) int f() {}", Err((12, "'.' expected"))),
            (
                "<T> @A((int[) a) int f() {}",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "<T> @A((a, b) -> {) int f() {}",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "<T> @A(switch) int f() {}",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "<T> @A(;) int f() {}",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "<T> int x;",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "void x;",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            ("public public class A {}", Err((7, "repeated modifier"))),
            (
                "@A public package a;",
                Err((10, "modifier public not allowed here")),
            ),
            (
                "public package a;",
                Err((
                    7,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            ("c", Err((0, "reached end of file while parsing"))),
            (
                "import a.B;\npub",
                Err((12, "reached end of file while parsing")),
            ),
            (
                "class A { } i",
                Err((12, "reached end of file while parsing")),
            ),
            (
                "package a; i",
                Err((11, "reached end of file while parsing")),
            ),
            ("@A i", Err((3, "reached end of file while parsing"))),
            ("var", Err((0, "reached end of file while parsing"))),
            (
                "class A { } }",
                Err((
                    12,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "int x",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "x y",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "int",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "class A { } A<B> x",
                Err((
                    12,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "a.",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "package a; a.",
                Err((11, "class, interface, enum, or record expected")),
            ),
        ];
        for (source, expected) in cases {
            let result = crate::parser::parse(source)
                .map(|unit| crate::parser::syntax::Node::from(&unit).to_string());

            assert_eq!(
                result,
                expected
                    .map(str::to_owned)
                    .map_err(|(offset, message): (usize, &str)| {
                        ParseError::Diagnostic(Diagnostic {
                            offset,
                            message: message.to_owned(),
                        })
                    }),
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_parameter_list_in_a_top_level_member_then_returns_javac_s_answer() {
        let cases: [Case; 22] = [
            (
                "void f(int @X((int a) -> 1) ... c, int d) { }",
                Err((32, "varargs parameter must be the last parameter")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c[]) { }",
                Err((
                    33,
                    "legacy array notation not allowed on variable-arity parameter",
                )),
            ),
            (
                "void f(int @X((int a) -> 1) ... _) { }",
                Err((32, "underscore not allowed here")),
            ),
            (
                "void f(int @X((int a) -> 1) ... this) { }",
                Err((
                    32,
                    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)",
                )),
            ),
            (
                "void f(int @X((int a) -> 1) ... c) { x + 1; }",
                Err((39, "not a statement")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c) { int 1; }",
                Err((37, "not a statement")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c, b) { }",
                Err((32, "varargs parameter must be the last parameter")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c) { int x = 99999999999; }",
                Err((45, "integer number too large")),
            ),
            (
                "void f(int @X({new int[] @Y {1}, (int a) -> 1}) ... c, int e) { }",
                Err((52, "varargs parameter must be the last parameter")),
            ),
            (
                "void f(int @X({(int a) -> 1, new int[] @Y {1}}) ... c, int e) { }",
                Err((52, "varargs parameter must be the last parameter")),
            ),
            (
                "void f() { g((int @X((int a) -> 1) ... c) -> 1); x + 1; }",
                Err((51, "not a statement")),
            ),
            (
                "void f() { g((int @X((int a) -> 1) ... c) -> 1); }",
                Err((18, "illegal start of type")),
            ),
            (
                "int x = g((int @X((int a) -> 1) ... c) -> 1);",
                Err((15, "illegal start of type")),
            ),
            (
                "int x = g((int @X((int a) -> 1) ... c, int d) -> 1);",
                Err((36, "varargs parameter must be the last parameter")),
            ),
            (
                "A(int @X((int a) -> 1) ... c, int d) { }",
                Err((27, "varargs parameter must be the last parameter")),
            ),
            (
                "void f() { class B { var(int c) { } void f(int @X((int a) -> 1) ... c) { } } }",
                Err((47, "illegal start of type")),
            ),
            (
                "void f() { class var2 { var(int @X((int a) -> 1) ... c) { } } }",
                Err((32, "illegal start of type")),
            ),
            (
                "void f() { class B { void f(int @X((int a) -> 1) ... c, int d) { } } }",
                Err((53, "varargs parameter must be the last parameter")),
            ),
            (
                "void f(int @X({new int[] @Y {1}, (int a) -> 1}) [] c) { }",
                Err((25, "illegal start of type")),
            ),
            (
                "void f(int @X({new int[] @Y {1}, (int... a) -> 1}) [] c) { }",
                Ok("accepted"),
            ),
            (
                "void f(int @X(new int[] @Y {1}) [] c, int d) { }",
                Err((24, "illegal start of type")),
            ),
            (
                "void f(int @X({new int[] @Y {1}, (int a) -> 1}) [] c",
                Err((25, "illegal start of type")),
            ),
        ];
        for (source, expected) in cases {
            let result = crate::parser::parse(source).map(|_| "accepted");

            assert_eq!(
                result,
                expected.map_err(|(offset, message)| {
                    ParseError::Diagnostic(Diagnostic {
                        offset,
                        message: message.to_owned(),
                    })
                }),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_an_error_behind_what_only_the_trial_reads_then_returns_the_logged_one_or_the_real_parse_s()
     {
        let cases: [Case; 20] = [
            (
                "void f(int @X((int a) -> 1) ... c) { return }",
                Err((11, "illegal start of type")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c) { enum E { , A } }",
                Err((11, "illegal start of type")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c) { enum E { A B } }",
                Err((11, "illegal start of type")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c) { enum E { A, ; B, } }",
                Err((11, "illegal start of type")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c) { enum E { int x; A } }",
                Err((11, "illegal start of type")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c) { record R(int a) { int b; } }",
                Err((11, "illegal start of type")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c) { x = new B; }",
                Err((11, "illegal start of type")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c) { g(1 2); }",
                Err((11, "illegal start of type")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c) { x = new int[]; }",
                Err((11, "illegal start of type")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c) { case 1: }",
                Err((11, "illegal start of type")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c) { switch (x) { case 1, default -> g(); } }",
                Err((11, "illegal start of type")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c) { @A({,) int y; }",
                Err((11, "illegal start of type")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c) { var x = 1, y; }",
                Err((11, "illegal start of type")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c) { g((int a.b) -> 1); }",
                Err((11, "illegal start of type")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c) { record R(int a.b) { } }",
                Err((11, "illegal start of type")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c) { class B { default { } } }",
                Err((11, "illegal start of type")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c",
                Err((11, "illegal start of type")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c) throws { }",
                Err((11, "illegal start of type")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c) { x = o instanceof @A R(int a); }",
                Err((54, "annotations not allowed on record patterns")),
            ),
            (
                "void f(int @X((int a) -> 1) ... c, static int d) { }",
                Err((32, "varargs parameter must be the last parameter")),
            ),
        ];
        for (source, expected) in cases {
            assert_eq!(
                crate::parser::parse(source).map(|_| "accepted"),
                expected.map_err(|(offset, message)| {
                    ParseError::Diagnostic(Diagnostic {
                        offset,
                        message: message.to_owned(),
                    })
                }),
                "{source}"
            );
        }
        let unplaced = [
            (
                "void f(int @X((int a) -> 1) ... c) { record R(enum a) { } }",
                "record components cannot have modifiers",
            ),
            (
                "void f(int @X((int a) -> 1) ... c) { x = a instanceof @A B<T>[]::m; }",
                "Unexpected type tree: B<T>[]::m (...)",
            ),
        ];
        for (source, message) in unplaced {
            assert_eq!(
                crate::parser::parse(source).map(|_| "accepted"),
                Err(ParseError::Unplaced(message.to_owned())),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_top_level_member_before_a_bad_token_then_returns_the_error_the_trial_logged_first()
     {
        let cases = [
            ("void f() { int 1; } #", 11, "not a statement"),
            (
                "f(int enum) #",
                6,
                "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
            ),
            ("void f(final final int a, #", 13, "repeated modifier"),
            (
                "Object o = (var[] a) -> 1; #",
                18,
                "'var' is not allowed as an element type of an array",
            ),
            (
                "void f(int @X((int a) -> 1) ... c, static int d) { } #",
                32,
                "varargs parameter must be the last parameter",
            ),
            ("void f() { a + b #", 17, "illegal character: '#'"),
            ("void f() { if (x) int y; #", 25, "illegal character: '#'"),
            ("void f() { g(1 2); } #", 21, "illegal character: '#'"),
            (
                "void f(int @X((int a) -> 1) ... c) { } #",
                39,
                "illegal character: '#'",
            ),
        ];
        for (source, offset, message) in cases {
            assert_eq!(
                crate::parser::parse(source).map(|_| "accepted"),
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned(),
                })),
                "{source}"
            );
        }
        assert_eq!(
            crate::parser::parse("void f(int @X((int a) -> 1) ... c) { record R(enum a) { } } #")
                .map(|_| "accepted"),
            Err(ParseError::Unplaced(
                "record components cannot have modifiers".to_owned()
            ))
        );
    }

    #[test]
    fn when_parse_with_a_top_level_type_that_javac_logs_an_error_in_then_returns_that_error() {
        let cases = [
            ("_ x; class A { }", 0, "underscore not allowed here"),
            ("_;", 0, "underscore not allowed here"),
            ("@X({1, 2}) _ ;", 11, "underscore not allowed here"),
            ("<T> _ x;", 4, "underscore not allowed here"),
            (
                "assert x;",
                0,
                "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
            ),
            (
                "assert 1 @A",
                0,
                "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
            ),
            (
                "enum E { ; } assert #",
                13,
                "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
            ),
            (
                "< assert",
                2,
                "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
            ),
            (
                "< enum",
                2,
                "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
            ),
            (
                "class A { } @X a.enum",
                17,
                "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
            ),
            ("a<_> b; #", 2, "underscore not allowed here"),
            ("int @X(09) x;", 8, "illegal digit in an octal literal"),
            ("return ; #", 9, "illegal character: '#'"),
            ("<T> @X(() -> { 1; }) x #", 15, "not a statement"),
            (
                "<T> @X(() -> { enum E<T> { } }) x",
                22,
                "enums cannot be generic",
            ),
            (
                "<T> @X(switch (a) { case 09 -> 1; }) int x;",
                26,
                "illegal digit in an octal literal",
            ),
            (
                "<T> @X(() -> { yield(1); }) x;",
                0,
                "class, interface, annotation type, enum, record, method or field expected",
            ),
        ];
        for (source, offset, message) in cases {
            assert_eq!(
                crate::parser::parse(source).map(|_| "accepted"),
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned(),
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_top_level_member_of_a_selected_type_then_returns_its_tree_or_javac_s_error()
     {
        let cases: [Case; 23] = [
            (
                "int.x y;",
                Ok("(CompilationUnit (FieldDecl (Modifiers) (ClassType) (VariableDeclarator)))"),
            ),
            (
                "B[].x y = 1;",
                Ok(
                    "(CompilationUnit (FieldDecl (Modifiers) (ClassType (ArrayType (ClassType) (Dimension))) (VariableDeclarator (Literal))))",
                ),
            ),
            (
                "int[].x<C>[] y() { }",
                Ok(
                    "(CompilationUnit (MethodDecl (Modifiers) (ArrayType (ClassType (ArrayType (PrimitiveType) (Dimension)) (TypeArguments (ClassType))) (Dimension)) (FormalParameters) (Block)))",
                ),
            ),
            (
                "<T> int.x y() { }",
                Ok(
                    "(CompilationUnit (MethodDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (ClassType) (FormalParameters) (Block)))",
                ),
            ),
            (
                "<T> int.x y;",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "int.x y, z;",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "B<C>[].x y;",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "int.x",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "B[]. & y;",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "B[]. & #",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "B[].@X( :: #",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "B<C>[]. #",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            ("B[]. #", Err((5, "illegal character: '#'"))),
            ("B[].x y #", Err((8, "illegal character: '#'"))),
            ("B[]< #", Err((5, "illegal character: '#'"))),
            (
                "int.x[]< #",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "int.x[]. #",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            ("int._ y;", Err((4, "underscore not allowed here"))),
            ("int._ & y;", Err((4, "underscore not allowed here"))),
            (
                "B[].enum #",
                Err((
                    4,
                    "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "int.x<09> y;",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            (
                "B[].x y z;",
                Err((
                    0,
                    "class, interface, annotation type, enum, record, method or field expected",
                )),
            ),
            ("int.x y() 1", Err((9, "'{' or ';' expected"))),
        ];
        for (source, expected) in cases {
            assert_eq!(
                crate::parser::parse(source)
                    .map(|unit| crate::parser::syntax::Node::from(&unit).to_string()),
                expected
                    .map(str::to_owned)
                    .map_err(|(offset, message)| ParseError::Diagnostic(Diagnostic {
                        offset,
                        message: message.to_owned(),
                    })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_open_alone_then_returns_the_end_of_the_file() {
        assert_eq!(
            crate::parser::parse("open").map(|_| "accepted"),
            Err(ParseError::Diagnostic(Diagnostic {
                offset: 4,
                message: "reached end of file while parsing".to_owned(),
            }))
        );
    }
}
