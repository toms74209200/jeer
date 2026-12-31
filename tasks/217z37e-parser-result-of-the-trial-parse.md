# Decide by the result of javac's trial parse how a top level member is read

Bounded context: `parser`. Prerequisite: 217z37c.

`parseCompilationUnit` reads the tokens as a member when the trial gave a `METHODDEF` or a `VARDEF`, whatever errors it met, and as a type declaration (or a statement) otherwise. `speculated` in `src/parser/compilation_unit.rs` decides it by a strict read of the type and the tokens behind it, so a member whose type is illegal gets the message of a definition instead of its own error. Take the decision from the recovered head of 217z37c: the tag of what `topLevelMethodOrFieldDeclaration` returns.

Measured at the head of 217z37a, profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `int @A x;` | 1:5 illegal start of type | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `int @A x = 1;` | 1:5 illegal start of type | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `int @A f() { }` | 1:5 illegal start of type | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `B<C> @A x;` | 1:6 illegal start of type | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `B<> x;` | 1:3 illegal start of type | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `B<> f() { }` | 1:3 illegal start of type | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `sealed <T> @X non() { }` | 1:12 illegal start of type | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `<T> @X(new B() { int y @A; }) void f() { }` | 1:24 illegal start of expression | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `<T> @A(() -> { 1; }) void f() { }` | 1:16 not a statement | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `<T> @X((a, b) -> { 1; }) int f() { }` | 1:20 not a statement | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `B<> x` | 1:1 class, interface, annotation type, enum, record, method or field expected | the same |
| `sealed void f() { x + 1; }` | 1:1 class, interface, annotation type, enum, record, method or field expected | the same |

Of 12,000 generated top level members, 127 differ this way (129 with the 6,000 sources with one late error). `<T> @A(new B() { int x; }) void f() { }` makes the oracle throw (`IllegalArgumentException: Invalid range`), jeer answers 1:18 `expected token: 'void'; generated @ instead`: leave it.

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column; every accepted source stays accepted and every refused one refused
- Accepted sources are not parsed more slowly, no nesting shape takes more stack, and a refused long file stays linear
- The dev corpus still matches every file, and every fixture passes
