# Parenthesize type tests under later operators in continued type crashes

Bounded context: `parser` (`src/parser/`). Found in the review of task 168b8b5, after 168b8b5b.

When javac reads operators into an annotated type test's type after a method reference (task 168b8b5), term2Rest (JavacParser 1271) applies an `instanceof` to the operand on top of its stack. A binary operator after it then takes that type test as its left operand, and Pretty puts parentheses around a type test that sits under an operator of higher precedence. jeer's continued grammar keeps the steps flat, without their precedence (src/parser/continued.rs), and pretty.rs prints them in a row, so the parentheses are missing. Checked on the oracle, each in `x = <expression>;` inside a method:
- `a instanceof @A B<T>[]::m + c instanceof D + d` gives `LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: (B<T>[]::m + c instanceof D) + d (...)`; jeer gives `Unexpected type tree: B<T>[]::m + c instanceof D + d (...)`
- `a instanceof @A B<T>[]::m == c instanceof D + d` gives `Unexpected type tree: B<T>[]::m == (c instanceof D) + d (...)`; jeer gives `Unexpected type tree: B<T>[]::m == c instanceof D + d (...)`

## Done when
- The parser reports javac's crash for each case above with the oracle's message, each with a row in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`
- Every fixture and the dev corpus pass
