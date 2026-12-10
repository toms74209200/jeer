# Report javac's crash on annotated referenced type tests followed by operators

Bounded context: `parser` (`src/parser/`). Split from task 168b8b4, after it.

javac parses the type of a type test with `unannotatedType` (term in TYPE mode). A method reference in it switches the mode to EXPR (term3Rest, JavacParser 1824-1827 and 1878-1882), so the binary, conditional and assignment operators after the type's selectors are parsed into the type too (term2, term1 and term), with javac's error recovery for an operand that is missing, and insertAnnotationsToMostInner then crashes on the whole tree. jeer stops the type at the operator, so it prints the reference alone. A selector index whose expression starts illegally takes the same recovery (`(ERROR)`, then the operators after it). Checked on the oracle, each in `x = <expression>;` inside a method:
- `a instanceof @A B<T>[]::m.x<T>` gives `LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: B<T>[]::m.x < T > (ERROR) (...)`; jeer gives `Unexpected type tree: B<T>[]::m (...)` (moved from task 168b8b4)
- `a instanceof @A B<T>[]::m + c` gives `Unexpected type tree: B<T>[]::m + c (...)`; jeer gives `Unexpected type tree: B<T>[]::m (...)`
- `a instanceof @A B<T>[]::m.x < c` gives `Unexpected type tree: B<T>[]::m.x < c (...)`; jeer gives `Unexpected type tree: B<T>[]::m (...)`
- `a instanceof @A B<T>[]::m ? c : d` gives `Unexpected type tree: B<T>[]::m ? c : d (...)`; jeer gives `Unexpected type tree: B<T>[]::m (...)`
- `a instanceof @A B<T>[]::m.+c` gives `Unexpected type tree: B<T>[]::m.<error> + c (...)`; jeer gives `Unexpected type tree: B<T>[]::m (...)`
- `a instanceof @A B<T>[]::m[)` gives `Unexpected type tree: B<T>[]::m[(ERROR)] (...)`; jeer gives `illegal start of expression`
- `a instanceof @A B<T>[]::m[*]` gives `Unexpected type tree: B<T>[]::m[(ERROR) * (ERROR)] (...)`; jeer gives `illegal start of expression`

## Done when
- The parser reports javac's crash for each case above with the oracle's message, each with a row in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`, or the cases it cannot reach without javac's error recovery are recorded as an open question
- Every fixture and the dev corpus pass
