# Read patterns whose type ends in operators after a method reference

Bounded context: `parser` (`src/parser/`). Found by task 168b8b5, after it.

When the operators javac reads into an annotated type test's type after a method reference (task 168b8b5) are followed by an identifier or `_`, term2Rest (JavacParser 1246-1254) calls parsePattern with that tree as the binding's type, so insertAnnotationsToMostInner never runs and GJF formats the statement. jeer does not read a binding whose type is an operator tree: it keeps the type at the reference and reports javac's crash on it. Checked on the oracle, each in `x = <expression>;` inside a method:
- `a instanceof @A B<T>[]::m + c d` is left as it is by the oracle; jeer gives `Unexpected type tree: B<T>[]::m (...)`
- `a instanceof @A B<T>[]::m + c _` is left as it is by the oracle; jeer gives `Unexpected type tree: B<T>[]::m (...)`
- `a instanceof @A B<T>[]::m + c d && e` is left as it is by the oracle; jeer gives `Unexpected type tree: B<T>[]::m (...)`

## Done when
- The parser reads each case above as javac does, a binding pattern whose type is the operators' tree, with a row in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`; if the gjf context then formats them differently from the oracle, that part is cut into a `gjf` task file sorted after this one
- Every fixture and the dev corpus pass
