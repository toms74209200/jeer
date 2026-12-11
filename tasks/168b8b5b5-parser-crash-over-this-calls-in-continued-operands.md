# Report javac's crash over this calls in the operators after referenced type tests

Bounded context: `parser` (`src/parser/`). Found by task 168b8b5b3, after it.

An operand `this(...)` in the operators that javac reads into an annotated type test's type after a method reference (task 168b8b5) is read by term3's THIS case as a call of `this` (JavacParser term3), and insertAnnotationsToMostInner crashes on the whole tree, which Pretty prints as `this(c)`. jeer reads the operand, but the parser's printer leaves it Unprinted, so the crash falls back to `illegal start of expression` at the annotation. Checked on the oracle, each in `x = <expression>;` inside a method:
- `a instanceof @A B<T>[]::m + this(c)` gives `LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: B<T>[]::m + this(c) (...)`; jeer gives `3:22: illegal start of expression`
- `a instanceof @A B<T>[]::m + this(2147483648)` gives `Unexpected type tree: B<T>[]::m + this((ERROR)) (...)`; jeer gives `3:22: illegal start of expression`

## Done when
- The parser reports javac's crash for each case above with the oracle's message, each with a row in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`
- Every fixture and the dev corpus pass
