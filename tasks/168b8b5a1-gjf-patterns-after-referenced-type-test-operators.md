# Format patterns whose type ends in operators after a method reference

Bounded context: `gjf` (`src/gjf/`). Found by task 168b8b5a, after it.

Since task 168b8b5a the parser reads an annotated type test whose method reference type is followed by operators and then an identifier, `_` or `(` as javac does (JavacParser 1246-1254): a pattern whose type is the operators' tree, the reference at its leftmost operand (`Referenced::continued`, src/parser/instanceof.rs). GJF's visitor scans that type as any other expression (visitBinary, visitConditionalExpression, visitAssignment, visitInstanceOf on the binding's var type). jeer's visitor reads the type test's type as the reference alone, so its token check fails on the operator. Checked on the oracle, each in `x = <expression>;` inside a method:
- `a instanceof @A B<T>[]::m + c d` is left as it is by the oracle; jeer gives `expected token: '+'; generated d instead`
- `a instanceof @A B<T>[]::m + c _` is left as it is by the oracle; jeer gives `expected token: '+'; generated _ instead`
- `a instanceof @A B<T>[]::m + c d && e` is left as it is by the oracle; jeer gives `expected token: '+'; generated d instead`
- `a instanceof @A B<T>[]::m+c d` gives `a instanceof @A B<T>[]::m + c d`; jeer gives `expected token: '+'; generated d instead`
- `a instanceof @A B<T>[]::m + c * e d` is left as it is by the oracle; jeer gives `expected token: '+'; generated d instead`
- `a instanceof @A B<T>[]::m + c(e) d` is left as it is by the oracle; jeer gives `expected token: '+'; generated d instead`
- `a instanceof @A B<T>[]::m ? c : d e` is left as it is by the oracle; jeer gives `expected token: '?'; generated e instead`
- `a instanceof @A B<T>[]::m + c ? e : f d` is left as it is by the oracle; jeer gives `expected token: '+'; generated d instead`
- `a instanceof @A B<T>[]::m = c d` is left as it is by the oracle; jeer gives `expected token: '='; generated d instead`
- `a instanceof @A B<T>[]::m += c d` is left as it is by the oracle; jeer gives `expected token: '+'; generated d instead`
- `a instanceof @A B<T>[]::m instanceof F f g` is left as it is by the oracle; jeer gives `expected token: 'instanceof'; generated g instead`
- `a instanceof @A B<T>[] @C []::m * c d` is left as it is by the oracle; jeer gives `expected token: '@'; generated : instead`

## Done when
- A fixture (`tests/fixtures/gjf/`, from the oracle) holds the cases above, and jeer formats it as the oracle does
- Every fixture and the dev corpus pass
