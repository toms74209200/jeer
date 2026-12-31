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

Rows of the type itself, where `speculated` does not know what javac's `unannotatedType` read behind an error, or that `term3` reads type arguments in front of any type and a whole switch expression as one. Measured at the head of 217z25d, the same in the profile unused-imports:

| source | oracle | jeer |
| --- | --- | --- |
| `x [ ( ; class A { } #` | 1:4 ']' expected | 1:21 illegal character: '#' |
| `A<B x; class A { } #` | 1:5 > or ',' expected | 1:20 illegal character: '#' |
| `x [ 1 class A { } #` | 1:1 class, interface, annotation type, enum, record, method or field expected | 1:19 illegal character: '#' |
| `A<B> @interface #` | 1:1 class, interface, annotation type, enum, record, method or field expected | 1:17 illegal character: '#' |
| `A[] :: #` | 1:1 class, interface, annotation type, enum, record, method or field expected | 1:8 illegal character: '#' |
| `A<B> [ x ] a #` | 1:1 class, interface, annotation type, enum, record, method or field expected | 1:14 illegal character: '#' |
| `static a.b.*. #` | 1:8 class, interface, annotation type, enum, record, method or field expected | 1:15 illegal character: '#' |
| `package a.b; record [ (int a) { char ch; }` | 1:22 ']' expected | 1:14 class, interface, enum, or record expected |
| `int @A(1 + ) x;` | 1:12 illegal start of expression | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `int @A x = 1, y; #` | 1:18 illegal character: '#' | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `<T> switch 1 #` | 1:14 illegal character: '#' | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `switch < transitive abstract #` | 1:30 illegal character: '#' | 1:7 '(' expected |
| `< <T> #` | 1:7 illegal character: '#' | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `<T> < sealed #` | 1:14 illegal character: '#' | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `< this` | 1:3 as of release 8, 'this' is allowed as the parameter name for the receiver type only (...) | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `< T extends _ > x;` | 1:13 underscore not allowed here | 1:1 class, interface, annotation type, enum, record, method or field expected |

Of 12,000 sources drawn from the 187,921 sequences of up to three tokens at the start of a definition 12 differ, all of these kinds.

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column; every accepted source stays accepted and every refused one refused
- Accepted sources are not parsed more slowly, no nesting shape takes more stack, and a refused long file stays linear
- The dev corpus still matches every file, and every fixture passes
