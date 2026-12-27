# Push back the annotations inside the type arguments of a parameter

Bounded context: `parser`. Prerequisite: 217z30.

`formalParameter` of `JavacParser` (JDK 25) sets `permitTypeAnnotationsPushBack` while it reads the type of a parameter. The flag holds for everything the type contains: the types between its `<` and `>`, and the expressions in its annotations. There `bracketsOpt` and `term3Rest` do not refuse annotations that no `[` follows. They keep them in `typeAnnotationsPushedBack`, over those kept before, and read on. The parameter refuses the last ones when no `...` follows. In front of a `...` they are accepted, and google-java-format then misses them. `term3` still refuses the annotations behind a plain name at once.

`BracketsOpt` in `src/parser/types.rs` hands such annotations to the caller, and `TYPE` refuses them at once inside the type arguments. `brackets` in `src/parser/creators.rs` already follows `pushback` of `Scan`.

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f(A<int @B` | 1:26 reached end of file while parsing | 1:24 reached end of file while parsing |
| `class A { void f(A<A<B> @C` | 1:27 reached end of file while parsing | 1:25 reached end of file while parsing |
| `class A { void f(A<int @B ; x) { } }` | 1:27 > or ',' expected | 1:24 illegal start of type |
| `class A { void f(A<int @B> @C x) { } }` | 1:28 illegal start of type | 1:24 illegal start of type |
| `class A { void f(A<int @B> @C` | 1:28 reached end of file while parsing | 1:24 illegal start of type |
| `class A { void f(A<int @B> x, A<int> ... @C y) { } }` | 1:24 illegal start of type | the same |
| `class A { void f(A<int @B> ... x) { } }` | 1:20 expected token: '@'; generated > instead | 1:24 illegal start of type |
| `class A { Object o = (A<int @B> ... x) -> 1; }` | 1:25 expected token: '@'; generated > instead | 1:29 illegal start of type |
| `record R(A<int @B> ... x) { }` | 1:12 expected token: '@'; generated > instead | 1:16 illegal start of type |
| `class A { void f(int[] @B() .x` | 1:24 reached end of file while parsing | 1:24 illegal start of type |
| `class A { void f(A<@C(x = (int @B` | 1:34 reached end of file while parsing | 1:32 reached end of file while parsing |
| `class A { void f(A<int @B> x) { } }` | 1:24 illegal start of type | the same |
| `class A { void f(A<B @C> x) { } }` | 1:22 illegal start of type | the same |
| `class A { void f(A<B @C` | 1:22 reached end of file while parsing | the same |
| `class A { List<int @B> x; }` | 1:20 illegal start of type | the same |

Seen among 60,000 generated sources with type annotations at every place (`genannos.py`, seeds 1 and 2). No prefix of a fixture input differs this way.

## Done when
- Every row is reported as the oracle does, pinned by small tests, those that google-java-format refuses by an oracle fixture
- No prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
