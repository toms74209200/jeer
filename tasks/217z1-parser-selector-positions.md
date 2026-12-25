# Report a statement expression at the position javac gives its last selector

Bounded context: `parser`.

The oracle rejects `class A { void f() { a.g() @A [0]; } }` with "not a statement" at 1:28, the `@`, while jeer reports it at 1:31, the `[`. It rejects `class A { void f() { try (a.new B()) { } } }` at 1:29, the `new`, while jeer reports it at 1:28, the `.`.

javac's rule (`JavacParser` of JDK 25, `term3Rest`): an array access takes `pos1`, read before `typeAnnotationsOpt`, so its position is the first annotation before the bracket. An inner creation takes `pos2`, the position of the `new` after the dot and the type arguments.

Measured at master 9ee47bbc, each as the only statement of `class A { void f() { ... } }`. The messages agree, only the column differs:

| statement | oracle | jeer |
| --- | --- | --- |
| `a.g() @A [0];` | 1:28 | 1:31 |
| `(a) @A [0];` | 1:26 | 1:29 |
| `for (b[0] @A [0]; ; ) { }` | 1:32 | 1:35 |
| `try (a.new B()) { }` | 1:29 | 1:28 |
| `try ((a).new B()) { }` | 1:31 | 1:30 |
| `try (a.g().new B()) { }` | 1:33 | 1:32 |

## Done when
- Every statement of the table is rejected at the oracle's line and column, pinned by a small test
- The dev corpus still matches every file, and every fixture passes
