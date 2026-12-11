# Report javac's crash over too large literals inside operands read as unary expressions

Bounded context: `parser` (`src/parser/`). Found by task 168b8b5b2, after it.

In the operators javac reads into an annotated type test's type after a method reference (task 168b8b5), a literal out of range is read by literal (JavacParser 844-865), which logs the range error and returns an erroneous tree, so parsing goes on and insertAnnotationsToMostInner crashes on the whole tree. Tasks 168b8b5b1 and 168b8b5b2 read such a literal as an erroneous term when it is the continued term itself, with its term3Rest, or inside parentheses. When it sits inside another operand that the continued grammar's term reads with UNARY (method arguments, a cast's operand, an array creation's dimension), the literal check (`checked` in src/parser/literals.rs) still fails the parse at once. Checked on the oracle, each in `x = <expression>;` inside a method:
- `a instanceof @A B<T>[]::m + m(2147483648)` gives `LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: B<T>[]::m + m((ERROR)) (...)`; jeer gives `3:39: integer number too large`
- `a instanceof @A B<T>[]::m + (int) 2147483648` gives `Unexpected type tree: B<T>[]::m + (int)(ERROR) (...)`; jeer gives `3:43: integer number too large`
- `a instanceof @A B<T>[]::m + new int[2147483648]` gives `Unexpected type tree: B<T>[]::m + new int[(ERROR)] (...)`; jeer gives `3:45: integer number too large`

## Done when
- The parser reports javac's crash for each case above with the oracle's message, each with a row in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`
- Every fixture and the dev corpus pass
