# Report javac's crash on erroneous prefix operands in referenced type tests

Bounded context: `parser` (`src/parser/`). Found by task 168b8b5, after it.

In the operators javac reads into an annotated type test's type after a method reference (task 168b8b5), a prefix operator (`+ - ++ -- ! ~`) in term3 (JavacParser 1433-1447) consumes itself and reads its operand with term3 again. When that operand starts with a token outside term3's cases, it takes the `default: return illegal()` recovery (1753-1754), so the prefix gets an erroneous operand and insertAnnotationsToMostInner still crashes on the whole tree. jeer's continued grammar recovers only an operand that is missing at the start; it reads a prefixed operand with UNARY, which reports `illegal start of expression`. Checked on the oracle, each in `x = <expression>;` inside a method:
- `a instanceof @A B<T>[]::m + -` gives `LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: B<T>[]::m + -(ERROR) (...)`; jeer gives `illegal start of expression`
- `a instanceof @A B<T>[]::m + !` gives `Unexpected type tree: B<T>[]::m + !(ERROR) (...)`; jeer gives `illegal start of expression`
- `a instanceof @A B<T>[]::m = ++` gives `Unexpected type tree: B<T>[]::m = ++(ERROR) (...)`; jeer gives `illegal start of expression`
- `a instanceof @A B<T>[]::m ? c : ~` gives `Unexpected type tree: B<T>[]::m ? c : ~(ERROR) (...)`; jeer gives `illegal start of expression`
- `a instanceof @A B<T>[]::m[-]` gives `Unexpected type tree: B<T>[]::m[-(ERROR)] (...)`; jeer gives `illegal start of expression`

## Done when
- The parser reports javac's crash for each case above with the oracle's message, each with a row in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`
- Every fixture and the dev corpus pass
