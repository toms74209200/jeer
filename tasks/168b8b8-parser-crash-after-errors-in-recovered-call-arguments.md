# Report javac's crash after errors inside the call arguments of recovered type test selectors

Bounded context: `parser` (`src/parser/`). Found by task 168b8b4, after it.

When an annotated referenced type test reads its selectors again with javac's recovery (`Recovering`, `src/parser/recovered.rs`), a call's arguments are still read with the strict `EXPRESSION_ARGUMENTS`. javac reads them with `arguments()` (JavacParser 2303-2319), whose `parseExpression` logs errors and recovers inside the parentheses (for example ident(true) at 757-805 in a select), so the call ends at its `)` and insertAnnotationsToMostInner (5350-5379) throws `Unexpected type tree` on the whole type. jeer fails in the arguments and keeps the first error. Checked on the oracle, each in `x = <expression>;` inside a method:
- `a instanceof @A B<T>[]::m.n(c.)` gives `LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: B<T>[]::m.n(c.<error>) (...)`; jeer gives `<identifier> expected`
- `a instanceof @A B<T>[]::m.n(c.enum)` gives `Unexpected type tree: B<T>[]::m.n(c.<error>) (...)`; jeer gives `as of release 5, 'enum' is a keyword, and may not be used as an identifier`
- `a instanceof @A B<T>[]::m.this(c.)` gives `Unexpected type tree: B<T>[]::m.<error>(c.<error>) (...)`; jeer gives `as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)`
- `a instanceof @A B<T>[]::m.n(c.super)` gives `Unexpected type tree: B<T>[]::m.n(c.super.<error>) (...)`; jeer gives `'.' expected`
- `a instanceof @A B<T>[]::m.n(c.<T>d)` gives `Unexpected type tree: B<T>[]::m.n(c.d) (...)`; jeer gives `illegal start of expression`

## Done when
- The parser reports javac's crash for each case above with the oracle's message, each with a row in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`
- Every fixture and the dev corpus pass
