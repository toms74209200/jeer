# Report javac's crash over yield calls in the operators after referenced type tests

Bounded context: `parser` (`src/parser/`). Found by task 168b8b5b3, after it.

An unqualified call `yield(...)` in the operators that javac reads into an annotated type test's type after a method reference (task 168b8b5) is logged as an invalid use of `yield` and read as an erroneous tree, so parsing goes on and insertAnnotationsToMostInner crashes on the whole tree, with `(ERROR)` in place of the call. jeer fails the parse at the call (`Message::InvalidYield`, src/parser/names.rs). Checked on the oracle, each in `x = <expression>;` inside a method:
- `a instanceof @A B<T>[]::m + yield(c)` gives `LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: B<T>[]::m + (ERROR) (...)`; jeer gives `3:37: invalid use of a restricted identifier 'yield' (...)`
- `a instanceof @A B<T>[]::m + yield(2147483648)` gives `Unexpected type tree: B<T>[]::m + (ERROR) (...)`; jeer gives `3:43: integer number too large`

## Done when
- The parser reports javac's crash for each case above with the oracle's message, each with a row in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`
- Every fixture and the dev corpus pass
