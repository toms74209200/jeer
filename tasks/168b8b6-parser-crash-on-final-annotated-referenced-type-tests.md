# Report javac's crash on final annotated referenced type tests

Bounded context: `parser` (`src/parser/`). Found by task 168b8b4, after it.

In term2Rest (JavacParser 1254-1266) `checkNoMods` only logs `modifier final not allowed here` and parsing goes on, so an annotated type test whose type ends in a method reference still reaches insertAnnotationsToMostInner and crashes, and GJF reports the crash, not the error. jeer reports the error. Checked on the oracle, in `x = <expression>;` inside a method:
- `a instanceof @A final B<T>[]::m` gives `LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: B<T>[]::m (...)`; jeer gives `modifier final not allowed here`

## Done when
- The parser reports javac's crash for the case above with the oracle's message, with a row in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`
- Every fixture and the dev corpus pass
