# Push back the annotations before an ellipsis behind a name in an expression

Bounded context: `parser` (`LoopAnnotations` in `src/parser/names.rs`). Prerequisite: none. The profile gjf and the profile unused-imports refuse all of these sources in both; only the message and the place differ.

`term3` of `JavacParser` (JDK 25) reads the annotations behind a name in its loop over identifiers. With no `[` and no `...` behind them it refuses them at once. At an `...` it sets `typeAnnotationsPushedBack` to them when `permitTypeAnnotationsPushBack` holds, and leaves the loop, so the error is the one of what follows. Without the permission it refuses them where they start. The permission holds inside the annotations of the type of a parameter, as `formalParameter` sets it.

jeer refuses the annotations where they start in both cases. `RestSelectors` in `src/parser/selectors.rs` and `Refusing` in `src/parser/types.rs` already follow `pushback` of `Scan` and keep the place in `pushed`.

## Measured

At the head of 217z47, by message, line and column, the same in both profiles.

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f(int @X(B @C ...) [] ... c) { } }` | 1:29 ')' expected | 1:27 illegal start of expression |
| `class A { void f(int @X(a.B @C ...) [] ... c) { } }` | 1:31 ')' expected | 1:29 illegal start of expression |
| `class A { void f(int @X(B @C ... ) c) { } }` | 1:29 ')' expected | 1:27 illegal start of expression |
| `class A { void f(int @X(B @C ...` | 1:29 ')' expected | 1:27 illegal start of expression |
| `class A { void f(int @X(B<D> @C ...) [] ... c) { } }` | 1:33 illegal start of expression | the same |
| `class A { void f(int @X(B @C) [] ... c) { } }` | 1:27 illegal start of expression | the same |
| `class A { Object o = f(B @C ...); }` | 1:26 illegal start of expression | the same |

Seen among 10,500 generated sources with annotations that no bracket follows inside the type of a parameter.

## Done when
- Every row is reported as the oracle does, pinned by small tests, with an oracle fixture
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
