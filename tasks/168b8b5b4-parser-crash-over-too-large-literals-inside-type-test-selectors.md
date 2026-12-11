# Report javac's crash over too large literals inside the selectors of referenced type tests

Bounded context: `parser` (`src/parser/`). Found by task 168b8b5b3, after it.

Task 168b8b5b3 reads an out-of-range literal as erroneous (javac's literal, JavacParser 844-865, logs the range error and goes on) in the operators that the continued grammar reads after an annotated referenced type test (`ContinuedGrammar`, src/parser/continued.rs). The selectors right after the method reference are read before it, by `REST` and, when that fails, by `Recovering` (src/parser/instanceof.rs), both with the literal check that fails the parse at once, so a too large literal there still gives the range error instead of insertAnnotationsToMostInner's crash. Checked on the oracle, each in `x = <expression>;` inside a method:
- `a instanceof @A B<T>[]::m.n(2147483648)` gives `LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: B<T>[]::m.n((ERROR)) (...)`; jeer gives `3:37: integer number too large`
- `a instanceof @A B<T>[]::m[m(2147483648)]` gives `Unexpected type tree: B<T>[]::m[m((ERROR))] (...)`; jeer gives `3:37: integer number too large`

## Done when
- The parser reports javac's crash for each case above with the oracle's message, each with a row in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`
- Every fixture and the dev corpus pass
