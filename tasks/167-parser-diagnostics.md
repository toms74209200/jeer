# Report every syntax error as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

Every rejected gjf fixture whose error is javac's gets javac's message at javac's line from the new parser. The first parser's tasks recorded these, oracle against the first parser:
- javac's spelling of a missing token, `'<token>' expected` (and `> expected` without quotes, and the pairs), where the first parser printed its own token names (task 155j): reject-missing-semicolon, reject-missing-paren, reject-local-synchronized-*, reject-generic-statement-chained-*, reject-qualified-type-statement-name-then-greater-*, reject-void-instanceof-array-*, reject-void-cast-array-*, reject-record-member-without-header-*, reject-void-cast-intersection-array-*, `class A<T {` and `class B<T extends void[]> {}`
- javac's reportSyntaxError giving `reached end of file while parsing` when the current token is EOF (task 155l): reject-unbalanced-brace, and with no fixture yet `<T>` and `x =` then the end of the file in a method, and an enum body ending after a constant
- reject-extra-brace (task 155n): `L3 ... class, interface, annotation type, enum, record, method or field expected`
- an import after a type declaration, where the first parser says `class, interface, enum, or record expected`: whether javac 25 gives that message there, or another, is settled on the oracle with a fixture (task 155n)
- a `-` before a decimal integer literal with a comment between them (task 163c's review, checked on the oracle): javac's term3 reads `-` and the literal as one negative literal, so `long x = - /*c*/ 3;` fails GJF's token check (`expected token: '3'; generated /*c*/ 3 instead`), where jeer formats it
- javac's literal() range errors, which jeer accepts (task 163aa's review): `2147483648` and `9223372036854775808L` (`integer number too large`), `1e999f` (`floating-point number too large`), `1e-999` (`floating-point number too small`), with `-2147483648` accepted through the SUB case's literal(names.hyphen)
- A type argument's type that stops at `.` or `[` (task 164c's review, checked on the oracle): javac reports the unfinished select or bracket (`List<b.` then `> x;`: `<identifier> expected` on line 3; `List<b[` then `> x;`: `']' expected`), where jeer's type-argument list reports `> or ',' expected`; the same through `x = a.<b.` then `>c();` and `x = a<b.` then `>::m;`; oracle fixtures first
- `::` after a type test's brackets read by term3Rest (task 164cb and its review): javac's term3Rest in TYPE mode continues in EXPR mode after `[` `]` when `::` follows, so `a instanceof B[].x[]::m`, `a instanceof B<T>[]::m` (the oracle formats it; jeer reports `';' expected`) and `a instanceof B<T>.C[]::m` read a method reference, where jeer stops at the `::`; oracle fixtures first
- type arguments after a type test's identifier brackets (task 164cb's review, checked on the oracle): term3's IDENTIFIER arm calls typeArgumentsOpt(t) in TYPE mode after its loop, `[` `]` included, so the oracle formats `a instanceof B[]<T>` and `a instanceof B[]<T>.x`, where jeer reports `illegal start of expression`; oracle fixtures first
- an annotated later dimension in a record pattern's type (task 164cb's review): javac's bracketsOptCont places the AnnotatedType of a second or later dimension at its `[`, so `a instanceof B [] @D [] ()` reports `annotations not allowed on record patterns` at the `[`, where jeer reports at the annotation; an oracle fixture with the `[` on the next line first

## Done when
- An oracle fixture for `long x = - /*c*/ 3;` is added in a fixtures commit first, and it passes with GJF's message and line
- Oracle fixtures for the cases above with no fixture yet are added in a fixtures task first
- Every rejected gjf fixture whose error is javac's gets its `expected.error` message at its line from `parse`, judged by a small test over the fixtures
- The first parser is gone: `parse` reads everything through the combinators
- Every fixture and the dev corpus pass
