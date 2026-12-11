# Read operators into unannotated or final referenced type tests' types

Bounded context: `parser` (`src/parser/`). Found by task 168b8b5a, after 168b8b6.

After a method reference javac's term3Rest leaves a type test's type in EXPR mode (JavacParser 1824-1827, 1878-1882), so term2, term1 and term go on reading operators into the type whatever its modifiers, and term2Rest (1246-1266) reads a pattern after them when an identifier, `_` or `(` follows, or keeps the operators' tree as the type. jeer reads the operators into the type only for an annotated type test that is not final (src/parser/instanceof.rs); an unannotated or final one keeps the type at the reference, so the operators become a binary operation on the type test, and the pattern after them is not read. Checked on the oracle, each in `x = <expression>;` inside a method:
- `a instanceof B<T>[]::m + c d` is left as it is by the oracle; jeer gives `';' expected`
- `a instanceof B<T>[]::m + c _` is left as it is by the oracle; jeer gives `';' expected`
- `a instanceof B<T>[]::m + 1 (D d)` is left as it is by the oracle; jeer gives `';' expected`
- `a instanceof final B<T>[]::m + c d` is left as it is by the oracle; jeer gives `modifier final not allowed here`
- `a instanceof final @A B<T>[]::m + c d` is left as it is by the oracle; jeer gives `modifier final not allowed here`
- `a instanceof @A final B<T>[]::m + c d` is left as it is by the oracle; jeer gives `modifier final not allowed here`
- `a instanceof @A B<T>[]::m + c instanceof final E<T>[]::n - f g` gives `LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: B<T>[]::m + c instanceof final E<T>[]::n - f g (...)`; jeer gives `modifier final not allowed here`
- `a instanceof B<T>[]::m + c` is left as it is by the oracle, as by jeer, but javac's tree is the type test of `B<T>[]::m + c`, and jeer's the sum of the type test and `c`

## Done when
- The parser reads each case above as javac does, with a row in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`; if the gjf context then formats them differently from the oracle, that part is cut into a `gjf` task file sorted after this one
- Every fixture and the dev corpus pass
