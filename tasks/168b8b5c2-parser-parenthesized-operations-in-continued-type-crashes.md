# Parenthesize operations by precedence in continued type crashes

Bounded context: `parser` (`src/parser/`). Found in the review of task 168b8b5c, after task 168b8b5c1, which keeps gjf compiling when `Operation::Binary` changes.

Task 168b8b5c prints the continued steps after an annotated referenced type test by Pretty's rule, but an `Operation` inside them, such as a call's argument, is printed by `operation` in src/parser/pretty.rs without parentheses: `Operation::Binary` does not keep its operator's level, so the printer cannot compare precedences. Checked on the oracle, in `x = <expression>;` inside a method:
- `a instanceof @A B<T>[]::m + f(c instanceof D + d)` gives `LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: B<T>[]::m + f((c instanceof D) + d) (...)`; jeer gives `Unexpected type tree: B<T>[]::m + f(c instanceof D + d) (...)`

## Done when
- `Operation::Binary` carries its operator's level, and `operation` prints by Pretty's rule: the left operand at the operator's level, the right one at the level + 1, a type test's operand at `INSTANCEOF_PRECEDENCE`, with parentheses when the operation's own level is below its context
- The parser reports javac's crash for the case above with the oracle's message, with a row in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`, and every branch added is reached by a row checked on the oracle
- Every fixture and the dev corpus pass
