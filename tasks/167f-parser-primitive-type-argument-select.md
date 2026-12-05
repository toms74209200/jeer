# Read a select on a primitive type argument as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's term3 reads a primitive type in TYPE mode through bracketsSuffix and then term3Rest, whose DOT arm selects a name from it. So the oracle formats `List<int.x> x;`, where jeer reports `> or ',' expected` at the `.`. Found in task 167c, checked on the oracle.

Fixture: type-argument-primitive-select.

## Done when
- The fixture passes with its skip marker deleted, with a small test for the select
- Every fixture and the dev corpus pass
