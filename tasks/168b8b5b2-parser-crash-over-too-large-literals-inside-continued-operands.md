# Report javac's crash over too large literals inside continued operands

Bounded context: `parser` (`src/parser/`). Found by task 168b8b5b1, after it.

In the operators javac reads into an annotated type test's type after a method reference (task 168b8b5), a literal out of range is read by literal (JavacParser 844-865), which logs the range error and returns an erroneous tree, so parsing goes on and insertAnnotationsToMostInner crashes on the whole tree. Task 168b8b5b1 reads such a literal as an erroneous term only when it is the whole term. When term3Rest follows it (selectors, postfix operators), jeer's term ends at the literal and prints `(ERROR)` alone; when the literal sits inside an operand that UNARY reads (parentheses, arguments), the literal check (`checked` in src/parser/literals.rs) still fails the parse at once. Checked on the oracle, each in `x = <expression>;` inside a method:
- `a instanceof @A B<T>[]::m + 2147483648++` gives `LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: B<T>[]::m + (ERROR)++ (...)`; jeer gives `Unexpected type tree: B<T>[]::m + (ERROR) (...)`
- `a instanceof @A B<T>[]::m + 2147483648 .a` gives `Unexpected type tree: B<T>[]::m + (ERROR).a (...)`; jeer gives `Unexpected type tree: B<T>[]::m + (ERROR) (...)`
- `a instanceof @A B<T>[]::m + 2147483648[0]` gives `Unexpected type tree: B<T>[]::m + (ERROR)[0] (...)`; jeer gives `Unexpected type tree: B<T>[]::m + (ERROR) (...)`
- `a instanceof @A B<T>[]::m + (2147483648)` gives `Unexpected type tree: B<T>[]::m + ((ERROR)) (...)`; jeer gives `3:38: integer number too large`

## Done when
- The parser reports javac's crash for each case above with the oracle's message, each with a row in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`
- Every fixture and the dev corpus pass
