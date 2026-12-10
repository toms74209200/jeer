# Print the trees the parser's printer defers in javac's crash message

Bounded context: `parser` (`src/parser/`). Found by the cut of task 168b8b1, after it.

The parser's printer (`src/parser/pretty.rs`, tasks 168b8b0a-168b8b0c) returns `Unprinted` for the trees gjf's printer deferred, so task 168b8b1 keeps its refusal at the `@` for an annotated type test ending in a method reference whose selectors hold one. The oracle prints them with javac's Pretty and cuts the message at its first line: `x = a instanceof @A B<T>[]::m.n(() -> 1);` gives `Unexpected type tree: B<T>[]::m.n(()->1) (...)`, `...m.n(switch (x) { default -> 1; })` gives `Unexpected type tree: B<T>[]::m.n(switch (x) { (...)`, `...m.n(new int[0])` gives `Unexpected type tree: B<T>[]::m.n(new int[0]) (...)` and `...m.n(new C() { void g() {} })` gives `Unexpected type tree: B<T>[]::m.n(new C(){ (...)` (each `LINE_UNDEFINED google-java-format(java.lang.AssertionError)`, checked on the oracle).

gjf reads the same printer (task 168b8b0d), so its segment call annotation messages print these trees too instead of deferring them: its rejected fixtures are checked again with the oracle.

## Done when
- The parser reports javac's crash for each case above with the oracle's message, each with a row in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`
- Every fixture and the dev corpus pass
