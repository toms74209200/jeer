# Report javac's crash on annotated referenced type tests after an error javac recovers from

Bounded context: `parser` (`src/parser/`). Found by task 168b8b1, after it.

Task 168b8b1 reports javac's crash `Unexpected type tree: <tree> (...)` for an annotated type test ending in a method reference (JavacParser 1252-1266, insertAnnotationsToMostInner 5350-5379). javac logs some errors in the selectors after the reference and parses on, so the crash still comes after them and GJF reports the crash, not the error. jeer's parser stops at the error. Checked on the oracle, each in `x = <expression>;` inside a method:
- `a instanceof @A B<T>[]::m.this` gives `LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: B<T>[]::m (...)`; jeer gives `as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)`, the oracle's error without the annotation
- `a instanceof @A B<T>[]::m.class` gives `Unexpected type tree: B<T>[]::m (...)`; jeer gives `<identifier> expected`
- `a instanceof @A B<T>[]::m.<T>x` gives `Unexpected type tree: B<T>[]::m.<T>x() (...)`; jeer gives `'(' expected`
- `a instanceof @A B<T>[]::m.super.x` gives `Unexpected type tree: B<T>[]::m.super() (...)`; jeer gives `'(' expected`
- `a instanceof @A B<T>[]::m.x[]::n` gives `Unexpected type tree: B<T>[]::m.x[(ERROR)]::n (...)`; jeer gives `illegal start of expression`
- `a instanceof @A B<T>[]::m.x<T>` gives `Unexpected type tree: B<T>[]::m.x < T > (ERROR) (...)`; jeer gives `Unexpected type tree: B<T>[]::m (...)`

## Done when
- The parser reports javac's crash for each case above with the oracle's message, each with a row in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`, or the cases it cannot reach without javac's error recovery are recorded as an open question
- Every fixture and the dev corpus pass
