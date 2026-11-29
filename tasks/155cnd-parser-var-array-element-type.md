# Reject var as an array element type as javac and GJF do

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac reports a local variable whose type is `var` with dimensions as `'var' is not allowed as an element type of an array` (JavacParser 3819-3822), at the `var`. With annotated dimensions, the type is an ANNOTATED_TYPE rather than a TYPEARRAY, so javac takes it as an implicit `var` (`type = null`, JavacParser 3815-3832) and GJF never visits the dimensions: its token check fails with `expected token: '@'; generated x instead`, a GJF bug the oracle reproduces. GJF reports that at OpsBuilder's inputPosition, the position of its last `sync` (OpsBuilder.java 205, 212-216, 326), not at the `var`: the line of the token before the statement (or of the annotation when the declaration starts with one), the method's line when the `var` starts the block, and the `var`'s line after a `for (` on its own line. jeer formats all of them. Found in task 155cnb's review, oracle against jeer, each in a method body:
- `final var[] x = null;`: `L3 ... 'var' is not allowed as an element type of an array`; likewise `var[] x = null;`, `@A var[] x = null;` and `for (final var[] x : y) {}`
- `var @A [] x = null;`, `final var @A [] x = null;`, `@A var @B [] x = null;`, and the same in a for-each variable and a try resource: GJF's `expected token: '@'; generated x instead`
- placements where that position is not the line before the `var`: `void f()` then `{` on its own line then `var @A [] x = null;` (L2), `final` on its own line then `var @A [] x = null;` (L2), and `for (` on its own line then `var @A [] x : y) {}` (L4)

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- jeer reports each with the oracle's message at its line, the GJF ones through GJF's sync positions
