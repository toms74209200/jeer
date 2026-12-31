# Report an annotated array type selected in a statement as javac does

Bounded context: `parser`. Prerequisite: none.

A statement that starts with a name, a dot, annotations, a name, brackets and a method reference is read by javac as a type with a method reference, so its error is the one of an expression statement or of what follows the reference. jeer refuses the annotation behind the dot. This has nothing to do with the trial parse: a class body shows it too.

Measured at the head of 217z37a, profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { a.@X b[]::m; } }` | 1:22 not a statement | 1:29 illegal start of expression |
| `class A { void f() { a.@X b[]::new(); } }` | 1:22 not a statement | 1:29 illegal start of expression |
| `class A { void f() { String.@X b[]:: <D, E>new::m; } }` | 1:22 not a statement | 1:34 illegal start of expression |
| `class A { void f() { x.b.x.@X E[]::<D>m.this; } }` | 1:41 as of release 8, 'this' is allowed as the parameter name for the receiver type only (...) | 1:33 illegal start of expression |
| `class A { void f() { x = a.@X b[]::new; } }` | 1:28 <identifier> expected | the same |
| `class A { void f() { g(D<?> @Y []::m); } }` | 1:26 illegal start of expression | the same |

Both sides refuse every row. Rare: met in the generated sources of 215 and 217z73 only.

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
