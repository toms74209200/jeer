# Print super calls among selectors in the parser's printer

Bounded context: `parser` (`src/parser/`). Found by task 168b8b4, after it.

The parser's printer (`src/parser/pretty.rs`, `selected`) leaves a selector `.super(...)` (`Dotted::Super`) Unprinted, so javac's crash on an annotated referenced type test with one falls back to `illegal start of expression` at the annotation. javac's Pretty prints it as a call of the select `super` (visitApply and visitSelect, Pretty.java:1418-1426 and the Apply printing). Checked on the oracle, each in `x = <expression>;` inside a method:
- `a instanceof @A B<T>[]::m.super(c)` gives `LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: B<T>[]::m.super(c) (...)`; jeer gives `illegal start of expression` (the row of `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error` keeps jeer's fallback until this task)
- `a instanceof @A B<T>[]::m.this.super(c)` gives `Unexpected type tree: B<T>[]::m.<error>.super(c) (...)`; jeer gives `illegal start of expression`

## Done when
- The parser reports javac's crash for each case above with the oracle's message, each with a row in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`
- Every fixture and the dev corpus pass
