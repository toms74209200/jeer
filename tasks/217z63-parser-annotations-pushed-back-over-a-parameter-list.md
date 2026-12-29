# Refuse annotations before an ellipsis that hold a parameter list

Bounded context: `parser` (`Pushing` in `src/parser/grammar.rs`). Prerequisite: none.

`formalParameter` of `JavacParser` (JDK 25) sets `permitTypeAnnotationsPushBack` while it reads the type of a parameter, clears it behind the type and empties `typeAnnotationsPushedBack` there. A parameter that is read inside this type, in an annotation of it, does the same. Behind it the outer type is read without the permission, so annotations that no `[` follows are refused, also in front of an ellipsis. `Pushing` gives the outer type its permission back, so jeer accepts these sources and formats them. An empty list and the implicit parameters of a lambda do not touch the flag.

Measured at the head of 217z54b, the same in the profiles unused-imports and gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f(A @X((int a) -> 1) ... c) { } }` | 1:20 illegal start of type | accepted |
| `class A { void f(A<B> @X((int a) -> 1) ... c) { } }` | 1:23 illegal start of type | accepted |
| `class A { void f(int b, int @X((int a) -> 1) ... c) { } }` | 1:29 illegal start of type | accepted |
| `class A { void f(int b, int @X((int a, int c) -> 1) @Y ... c) { } }` | 1:29 illegal start of type | accepted |
| `class A { void f(A<B> @X(new B() { void g(int a) { } }) ... c) { } }` | 1:23 illegal start of type | accepted |
| `class A { void f(int @X(new B() { record R(int a) { } }) ... c) { } }` | 1:22 illegal start of type | accepted |
| `class A { void f(A.@X((int a) -> 1) B @Y ... c) { } }` | 1:39 illegal start of type | accepted |
| `class A { void f(A<@X((int a) -> 1) B> @Y ... c) { } }` | 1:40 illegal start of type | accepted |
| `class A { void f(int @X((int a) -> 1) [] @Y ... c) { } }` | 1:42 illegal start of type | accepted |
| `record A(int @X((int a) -> 1) ... c) { }` | 1:14 illegal start of type | accepted |
| `class A { Object o = (int @X((int a) -> 1) ... c) -> 1; }` | 1:27 illegal start of type | accepted |
| `class A { void f(int @X(new B() { void g(int a) { } }) @Y() ... c, int d) { } }` | 1:22 illegal start of type | 1:65 varargs parameter must be the last parameter |
| `class A { void f(int @X((int a) -> 1) ... c` | 1:22 illegal start of type | 1:44 reached end of file while parsing |
| `class A { void f(@X((int a) -> 1) A @Y ... c) { } }` | accepted | the same |
| `class A { void f(A<B> @X(new B() { void g() { } }) ... c) { } }` | accepted | the same |
| `class A { void f(int @X(() -> 1) ... c) { } }` | accepted | the same |
| `class A { void f(int @X((a, d) -> 1) ... c) { } }` | accepted | the same |

`varargs` in `src/parser/declarations.rs` reads pushed back annotations a second time, with the state behind the type. Once these sources are refused, no list of parameters stands in annotations that are read again.

## Done when
- Every row is reported as the oracle does in both profiles, pinned by small tests, with an oracle fixture
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
