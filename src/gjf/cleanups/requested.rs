use std::ops::Range;

use super::{Context, Request};
use crate::gjf::visitor::declarations::{type_declaration_start, unit_start};
use crate::gjf::visitor::types::annotated_start;
use crate::gjf::walk::{Construct, Reader, Taken, Walk};
use crate::lexer::token::{Punct, TokenKind};
use crate::parser::blocks::BlockStatement;
use crate::parser::control::Simple;
use crate::parser::declarations::Member;
use crate::parser::grammar::Lexeme;
use crate::parser::lambdas::{Enclosed, Implicit, Parameters as LambdaParameters};
use crate::parser::modifiers::{AnnotationArguments, Arguments as AnnotationList};
use crate::parser::type_declarations::{EnumItem, Form};

const EMPTY: fn(&Member) -> Option<usize> = |member| match member {
    Member::Empty(semicolon) => Some(semicolon.token.start),
    Member::Type(_)
    | Member::Initializer { .. }
    | Member::Compact { .. }
    | Member::Method(_)
    | Member::Field(_) => None,
};

impl<'a> Reader for Context<'a> {
    type Found = Request;

    fn take(&self, taken: Taken, found: Vec<Request>) -> Vec<Request> {
        taken.walk(self, found)
    }

    fn read(&self, construct: Construct, found: Vec<Request>) -> Vec<Request> {
        let within = |positions: &'a [usize], range: Range<usize>| -> &'a [usize] {
            let from = &positions[positions.partition_point(|&at| at < range.start)..];
            &from[..from.partition_point(|&at| at < range.end)]
        };
        let requested: Vec<Request> = match construct {
            Construct::CompilationUnit(unit) => {
                let end = unit_start(unit).map_or(self.semicolons.len(), |first| {
                    self.semicolons.partition_point(|&at| at < first.start)
                });
                self.semicolons[..end]
                    .iter()
                    .copied()
                    .map(Request::Semicolon)
                    .collect()
            }
            Construct::Module(_)
            | Construct::Name(_)
            | Construct::TopLevelMember { .. }
            | Construct::Member(_) => Vec::new(),
            Construct::EmptyItem(semicolon) => vec![Request::Semicolon(semicolon.token.start)],
            Construct::Annotation(annotation) => match &annotation.arguments {
                AnnotationArguments::Closed(AnnotationList {
                    listed: None,
                    close,
                    ..
                }) => {
                    let start = annotation
                        .name
                        .rest
                        .last()
                        .map_or(&annotation.name.first, |(_, name)| name)
                        .token
                        .end;
                    match within(self.comments, start..close.token.end) {
                        [] => vec![Request::Range(start, close.token.end)],
                        [_, ..] => Vec::new(),
                    }
                }
                AnnotationArguments::Bare
                | AnnotationArguments::Closed(AnnotationList {
                    listed: Some(_), ..
                })
                | AnnotationArguments::Unclosed(_) => Vec::new(),
            },
            Construct::TypeDeclaration(declaration) => {
                let start = type_declaration_start(declaration).start;
                let header = |open: &Lexeme| {
                    within(self.semicolons, start..open.token.start)
                        .iter()
                        .copied()
                };
                let dropped: Vec<usize> = match &declaration.form {
                    Form::Class { body, .. }
                    | Form::Interface { body, .. }
                    | Form::Record { body, .. } => header(&body.open)
                        .chain(body.members.iter().filter_map(EMPTY))
                        .collect(),
                    Form::Enum { body, .. } => {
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
                        header(&body.open)
                            .chain(body.items.iter().filter_map(semicolon))
                            .filter(|semicolon| Some(semicolon) != kept)
                            .collect()
                    }
                };
                dropped.into_iter().map(Request::Semicolon).collect()
            }
            Construct::EnumConstant(constant) => constant
                .body
                .iter()
                .flat_map(|body| {
                    let start = annotated_start(&constant.annotations, &constant.name).start;
                    let lead = within(self.semicolons, start..body.open.token.start)
                        .iter()
                        .copied()
                        .chain(body.members.iter().map_while(EMPTY))
                        .next();
                    let empty: Vec<usize> = body.members.iter().filter_map(EMPTY).collect();
                    let argued = constant
                        .arguments
                        .as_ref()
                        .is_some_and(|call| call.listed.is_some());
                    let kept = lead.filter(|_| argued || empty.len() < body.members.len());
                    empty
                        .into_iter()
                        .filter(move |&semicolon| Some(semicolon) != kept)
                        .map(Request::Semicolon)
                })
                .collect(),
            Construct::Anonymous(body) => body
                .members
                .iter()
                .filter_map(EMPTY)
                .map(Request::Semicolon)
                .collect(),
            Construct::Statements(statements) => statements
                .iter()
                .filter_map(|statement| match statement {
                    BlockStatement::Simple(simple) => match simple.as_ref() {
                        Simple::Empty(semicolon) => Some(Request::Semicolon(semicolon.token.start)),
                        _ => None,
                    },
                    BlockStatement::Read(_) => None,
                })
                .collect(),
            Construct::Lambda(lambda) => match &lambda.parameters {
                LambdaParameters::Implicit(Enclosed {
                    open,
                    listed: (Implicit { name: Some(_) }, rest),
                    close,
                }) if rest.is_empty()
                    && within(self.comments, open.token.start..close.token.end).is_empty() =>
                {
                    vec![
                        Request::Range(open.token.start, open.token.end),
                        Request::Range(close.token.start, close.token.end),
                    ]
                }
                LambdaParameters::Single(_)
                | LambdaParameters::Implicit(_)
                | LambdaParameters::Explicit(_) => Vec::new(),
            },
        };
        let mut found = found;
        found.extend(requested);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::super::ast_cleanups;
    use crate::{lexer, parser};

    #[test]
    fn when_ast_cleanups_with_a_unit_that_holds_none_of_the_tokens_then_returns_every_semicolon_dropped()
     {
        let cases = [
            ("@A", "@A"),
            ("@A\n", "@A\n"),
            ("@A\n\n", "@A\n\n"),
            ("// c;\n@A", "// c;\n@A"),
            ("@X(new B() { ; })", "@X(new B() {})"),
            ("@X(new B() { int x; })", "@X(new B() { int x})"),
            (
                "@X(new B() { void f() { int x; } })",
                "@X(new B() { void f() { int x} })",
            ),
            ("@X(() -> { return; })", "@X(() -> { return})"),
            ("@X(new B() {\n;\n}) @C()", "@X(new B() {\n}) @C()"),
        ];
        for (source, expected) in cases {
            let cleaned = parser::parse("")
                .ok()
                .zip(lexer::scan(source).ok())
                .map(|(unit, lexed)| ast_cleanups(source, &unit, &lexed.tokens));

            assert_eq!(cleaned.as_deref(), Some(expected), "{source:?}");
        }
    }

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
                "class C { int x; enum E { ; void f() {} } int y; @B(g(() -> { h(); })) enum F { ; } }\n",
                "class C { int x; enum E { ; void f() {} } int y; @B(g(() -> { h()})) enum F {} }\n",
            ),
            (
                "@B(g(() -> { h(); })) enum E { ; void f() {} }\n",
                "@B(g(() -> { h(); })) enum E {void f() {} }\n",
            ),
            (
                "class C { int x; enum E { X(1) { ; ; }, Y(g(() -> { h(); })) { ; } } }\n",
                "class C { int x; enum E { X(1) { ;}, Y(g(() -> { h(); })) {} } }\n",
            ),
            (
                "class C { void f() { switch (a) { case 1: ; } } }\n",
                "class C { void f() { switch (a) { case 1:} } }\n",
            ),
        ];
        for (source, expected) in cases {
            let unit = parser::parse(source).ok();

            let cleaned = unit.map(|unit| ast_cleanups(source, &unit, &unit.tokens()));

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

            let cleaned = unit.map(|unit| ast_cleanups(source, &unit, &unit.tokens()));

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

            let cleaned = unit.map(|unit| ast_cleanups(source, &unit, &unit.tokens()));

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

            let cleaned = unit.map(|unit| ast_cleanups(source, &unit, &unit.tokens()));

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
            ("@B/* c */() class A {}\n", "@B/* c */() class A {}\n"),
            (
                "/* c */@B()/* c */ class A {}\n",
                "/* c */@B/* c */ class A {}\n",
            ),
            (
                "/* c */ @B(/* c */) class A { @B() int x; /* c */ @B( /* c */ ) int y; @B() int z; }\n",
                "/* c */ @B(/* c */) class A { @B int x; /* c */ @B( /* c */ ) int y; @B int z; }\n",
            ),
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

            let cleaned = unit.map(|unit| ast_cleanups(source, &unit, &unit.tokens()));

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
                "class A { Object o = f(/* c */(x)/* c */ -> x, (y) -> y, (/* c */ z) -> z); }\n",
                "class A { Object o = f(/* c */x/* c */ -> x, y -> y, (/* c */ z) -> z); }\n",
            ),
            (
                "class A { Object o = f((int x) -> x); }\n",
                "class A { Object o = f((int x) -> x); }\n",
            ),
        ];
        for (source, expected) in cases {
            let unit = parser::parse(source).ok();

            let cleaned = unit.map(|unit| ast_cleanups(source, &unit, &unit.tokens()));

            assert_eq!(cleaned.as_deref(), Some(expected), "{source:?}");
        }
    }
}
