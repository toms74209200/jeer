# Report javac's crash after errors inside the calls of recovered qualified names

Bounded context: `parser` (`src/parser/`). Found by task 168b8b8, after it.

Task 168b8b8 reads a term whose strict read fails again as javac's term3 identifier loop (`RecoveredQualident`, `src/parser/recovered.rs`), but a call in that loop, or after its `super` suffix, is not read: the loop stops at the `(`, and the arguments are left to the strict path. javac reads them with `arguments()` (JavacParser 2303-2319), whose `parseExpression` logs errors and recovers, so the call ends at its `)` and insertAnnotationsToMostInner (5350-5379) throws `Unexpected type tree` on the whole type. Checked on the oracle, each in `x = <expression>;` inside a method:
- `a instanceof @A B<T>[]::m.n(c.d(e.))` gives `LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: B<T>[]::m.n(c.d(e.<error>)) (...)`; jeer gives `<identifier> expected`
- `a instanceof @A B<T>[]::m.n(c.<T>d(e.))` gives `Unexpected type tree: B<T>[]::m.n(c.<T>d(e.<error>)) (...)`; jeer gives `<identifier> expected`
- `a instanceof @A B<T>[]::m.n(c.super.d(e.))` gives `Unexpected type tree: B<T>[]::m.n(c.super.d(e.<error>)) (...)`; jeer gives `<identifier> expected`

## Done when
- The parser reports javac's crash for each case above with the oracle's message, each with a row in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`
- Every fixture and the dev corpus pass
