# Read the comment behind the modifiers of a top level member

Bounded context: `gjf` (`Used::read` in `src/gjf/unused_imports.rs`). An import that is lost from accepted sources.

`JavacParser.parseCompilationUnit` hands the comment in front of the modifiers to `topLevelMethodOrFieldDeclaration`, which takes the one of the token behind the modifiers when there is none (`dc == null ? token.docComment() : dc`). The token is the `<` of the type parameters if there are any, else the type. Members of a class body and types get only the comment in front. jeer reads only that one everywhere.

## Measured

With the Spotless oracle at 56d0a9807, in the profiles gjf and unused-imports alike. Each source starts with `import a.B;`.

| source | import in the oracle | import in jeer |
| --- | --- | --- |
| `@X /** {@link B} */ int x;` | kept | removed |
| `public /** {@link B} */ void f() {}` | kept | removed |
| `@X @Y /** {@link B} */ int x;` | kept | removed |
| `@X /** {@link B} */ <T> void f() {}` | kept | removed |
| `/* a */ @X /** {@link B} */ int x;` | kept | removed |
| `int y; @X /** {@link B} */ int x;` | kept | removed |
| `class A {}`, `@X /** {@link B} */ int x;` | kept | removed |
| `@X /** {@link B} */ int x = 1, y;` | kept | removed |
| `@X <T> /** {@link B} */ void f() {}` | removed | removed |
| `/** a */ @X /** {@link B} */ int x;` | removed | removed |
| `@X /** {@link B} */ @Y int x;` | removed | removed |
| `@X /** {@link B} */ /**/ int x;` | removed | removed |
| `/**/ @X /** {@link B} */ int x;` | removed | removed |
| `class A { @X /** {@link B} */ int x; }` | removed | removed |
| `@X /** {@link B} */ class A {}`, `int x;` | removed | removed |

A comment that javac throws on is read there too: `import a.*;`, `@X /// -`, a tab, `a`, `int x;` is refused by the oracle and accepted by jeer.

## Done when
- Each row gives the oracle's output, pinned by fixtures and by small tests
- The comment that javac throws on is refused with the oracle's message in both profiles
- The dev corpus still matches every file, and every fixture passes
