# Read the rest of a type test's type as javac's term3Rest does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

Cut from task 167.
- `::` after a type test's brackets (task 164cb and its review). javac's term3Rest in TYPE mode goes on in EXPR mode after `[` `]` when `::` follows. So `a instanceof B[].x[]::m`, `a instanceof B<T>[]::m` and `a instanceof B<T>.C[]::m` read a method reference, where jeer stops at the `::` and reports `';' expected`.
- Type arguments after a type test's identifier brackets (task 164cb's review). term3's IDENTIFIER arm calls typeArgumentsOpt(t) in TYPE mode after its loop, `[` `]` included. So the oracle formats `a instanceof B[]<T>` and `a instanceof B[]<T>.x`, where jeer reports `illegal start of expression`.

Fixtures: instanceof-array-select-array-method-reference, instanceof-generic-array-method-reference, instanceof-generic-member-array-method-reference, instanceof-array-type-arguments and instanceof-array-type-arguments-select.

## Done when
- The fixtures above pass, their skip markers deleted, with small tests per case
- Every fixture and the dev corpus pass
