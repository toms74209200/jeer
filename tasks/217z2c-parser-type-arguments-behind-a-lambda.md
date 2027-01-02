# Read type arguments behind a lambda at the start of a statement

Bounded context: `parser`. Prerequisite: none.

javac's rule (`JavacParser` of JDK 25): at the start of a statement, in the first part of a `for` and in a resource the mode behind a lambda is `EXPR | TYPE`. `typeArgumentsOpt` takes `<` for the start of type arguments there and selects the type: behind a name that follows a dot (`term3Rest`), and behind a lambda whose parameter is a single name, since its case of `term3` ends in `typeArgumentsOpt`. The case of a lambda in parentheses does not. Behind the arguments a dot, brackets and brackets with `::` may follow; a call may not.

`StartSelectors` in `src/parser/selectors.rs` has the mode but leaves `<` to the operators. Measured at master 92b6a1022 with the fix of the brackets, profile gjf:

| statement in `class A { void f() { ... } }` | oracle | jeer |
| --- | --- | --- |
| `b -> { }<D>;` | 1:30 not a statement | 1:33 illegal start of expression |
| `b -> { }.g<D>;` | 1:32 not a statement | 1:35 illegal start of expression |
| `b -> { }.g<D>();` | 1:32 not a statement | 1:37 -> expected |
| `b -> { }.g<D>.h;` | 1:35 not a statement | 1:35 illegal start of expression |
| `b -> { }.g<D>::h;` | 1:32 not a statement | 1:35 illegal start of expression |
| `b -> { }<D>[]::h;` | 1:22 not a statement | 1:33 illegal start of expression |
| `b -> { }.@A g<D>;` | 1:35 not a statement | 1:31 not a statement |
| `b -> { }.g < 1;` | 1:35 illegal start of type | 1:33 not a statement |
| `for (b -> { }.g<D> : c) { }` | 1:27 bad initializer for for-loop | 1:41 illegal start of expression |
| `try (b -> { }.g<D>) { }` | 1:37 the message of a resource that is no variable | 1:40 illegal start of expression |
| `() -> { }<D>;` | 1:34 illegal start of expression | the same |

With a name behind them (`b -> { }.g<D> x;`) the oracle accepts a variable: 217z78. Both sides refuse every row above.

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
