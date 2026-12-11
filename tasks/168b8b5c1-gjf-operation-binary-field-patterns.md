# Name Operation::Binary in gjf through patterns that keep compiling when it gains a field

Bounded context: `gjf` (`src/gjf/`). Found in the review of task 168b8b5c, after it; prepares task 168b8b5c2.

Task 168b8b5c2 makes the parser's `Operation::Binary` carry its operator's precedence level beside the operator, so that the parser's printer can parenthesize by Pretty's rule. gjf names the variant with exactly three fields, `Operation::Binary(left, operator, right)`, and reads `operator` as a `Lexeme` (`src/gjf/visitor/expressions.rs`, `src/gjf/visitor/operators.rs`), so the parser change alone would break gjf.

## Done when
- gjf names `Operation::Binary` only through patterns that keep compiling when the parser adds the level to it, so task 168b8b5c2 breaks no gjf site
- gjf's output is unchanged: every fixture and the dev corpus pass
