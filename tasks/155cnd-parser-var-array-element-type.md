# Reject var as an array element type as javac and GJF do

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac reports a local variable whose type is `var` with dimensions as `'var' is not allowed as an element type of an array` (JavacParser 3819-3822), at the `var`. With annotated dimensions, javac's innermostType skips the annotation and takes the type as a plain `var`, so GJF drops the dimension's tokens and fails with `expected token: '@'; generated x instead`: a GJF bug the oracle reproduces. jeer formats all of them. Found in task 155cnb's review, oracle against jeer, each in a method body:
- `final var[] x = null;`: `L3 ... 'var' is not allowed as an element type of an array`; likewise `var[] x = null;`, `@A var[] x = null;` and `for (final var[] x : y) {}`
- `var @A [] x = null;`, `final var @A [] x = null;`, `@A var @B [] x = null;`, and the same in a for-each variable and a try resource: GJF's `expected token: '@'; generated x instead`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- jeer reports each with the oracle's message at its line
