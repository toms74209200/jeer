# Report javac's crash over too large literals in continued type tests

Bounded context: `parser` (`src/parser/`). Found by task 168b8b5b, after it.

In the operators javac reads into an annotated type test's type after a method reference (task 168b8b5), an integral literal out of range is read by literal (JavacParser 844-865), which logs `integer number too large` (reportIntegralLiteralError, 965) and returns an erroneous tree, so parsing goes on and insertAnnotationsToMostInner crashes on the whole tree; the crash is what GJF reports. jeer's literal check (`checked` in src/parser/literals.rs) fails the parse at once, so the logged error wins. This holds with and without a hyphen (the `-` before a decimal literal, 1438-1442). Checked on the oracle, each in `x = <expression>;` inside a method:
- `a instanceof @A B<T>[]::m + -99999999999` gives `LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: B<T>[]::m + (ERROR) (...)`; jeer gives `3:38: integer number too large`
- `a instanceof @A B<T>[]::m + -2147483649` gives `Unexpected type tree: B<T>[]::m + (ERROR) (...)`; jeer gives `3:38: integer number too large`
- `a instanceof @A B<T>[]::m + 2147483648` gives `Unexpected type tree: B<T>[]::m + (ERROR) (...)`; jeer gives `3:37: integer number too large`

## Done when
- The parser reports javac's crash for each case above with the oracle's message, each with a row in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`
- Every fixture and the dev corpus pass
