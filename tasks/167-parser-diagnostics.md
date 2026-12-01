# Report every syntax error as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

Every rejected gjf fixture whose error is javac's gets javac's message at javac's line from the new parser. The first parser's tasks recorded these, oracle against the first parser:
- javac's spelling of a missing token, `'<token>' expected` (and `> expected` without quotes, and the pairs), where the first parser printed its own token names (task 155j): reject-missing-semicolon, reject-missing-paren, reject-local-synchronized-*, reject-generic-statement-chained-*, reject-qualified-type-statement-name-then-greater-*, reject-void-instanceof-array-*, reject-void-cast-array-*, reject-record-member-without-header-*, reject-void-cast-intersection-array-*, `class A<T {` and `class B<T extends void[]> {}`
- javac's reportSyntaxError giving `reached end of file while parsing` when the current token is EOF (task 155l): reject-unbalanced-brace, and with no fixture yet `<T>` and `x =` then the end of the file in a method, and an enum body ending after a constant
- reject-extra-brace (task 155n): `L3 ... class, interface, annotation type, enum, record, method or field expected`
- an import after a type declaration, where the first parser says `class, interface, enum, or record expected`: whether javac 25 gives that message there, or another, is settled on the oracle with a fixture (task 155n)

## Done when
- Oracle fixtures for the cases above with no fixture yet are added in a fixtures task first
- Every rejected gjf fixture whose error is javac's gets its `expected.error` message at its line from `parse`, judged by a small test over the fixtures
- The first parser is gone: `parse` reads everything through the combinators
- Every fixture and the dev corpus pass
