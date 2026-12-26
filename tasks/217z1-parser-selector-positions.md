# Report a statement expression at the position javac gives its last selector

Bounded context: `parser`.

The oracle rejects `class A { void f() { a.g() @A [0]; } }` with "not a statement" at 1:28, the `@`, while jeer reports it at 1:31, the `[`. It rejects `class A { void f() { try (a.new B()) { } } }` at 1:29, the `new`, while jeer reports it at 1:28, the `.`.

javac's rule (`JavacParser` of JDK 25, `term3Rest`): it reads `pos1` before `typeAnnotationsOpt`, and gives it to an array access (`Indexed`) and to a field access (`Select`). Both are therefore at the first annotation before the bracket or the dot, and at the bracket or the dot itself only without one. An inner creation takes `pos2`, the position of the `new` after the dot, here and in the identifier loop of `term3`. A call is at its `(` and a method reference at the start of its qualifier, whatever annotations stand before them; the annotations in front of a whole reference are inserted into the qualifier afterwards (`term3`, `MONKEYS_AT`), so they do not move it. `checkExprStat` reports "not a statement" and `resource` the resource error at the position of that tree.

Measured at master 9dca40503, each as the only statement of `class A { void f() { ... } }`. The messages agree, only the position differs:

| statement | oracle | jeer |
| --- | --- | --- |
| `a.g() @A [0];` | 1:28 | 1:31 |
| `(a) @A [0];` | 1:26 | 1:29 |
| `a[0] @A @B [1];` | 1:27 | 1:33 |
| `for (b[0] @A [0]; ; ) { }` | 1:32 | 1:35 |
| `for (; ; (a) @A [0]) { }` | 1:35 | 1:38 |
| `switch (x) { case 1 -> (a) @A [0]; }` | 1:49 | 1:52 |
| `r = x -> { (a) @A [0]; };` | 1:37 | 1:40 |
| `a.g() @A() .b;` | 1:28 | 1:33 |
| `(a) @A(1) @B() .b;` | 1:26 | 1:37 |
| `for (; ; @A B::m) { }` | 1:34 | 1:31 |
| `for (; ; @A @B(1) p.B::m) { }` | 1:40 | 1:31 |
| `try ((a) @A [0]) { }` | 1:31 | 1:34 |
| `try (a.new B()) { }` | 1:29 | 1:28 |
| `try ((a).new B()) { }` | 1:31 | 1:30 |
| `try (a.g().new B()) { }` | 1:33 | 1:32 |
| `try ((a) @A(1) .new B()) { }` | 1:38 | 1:37 |

The annotation before a dot needs its parentheses here: `@A .b` is one annotation named `A.b`.

`resource` also reads the `=` of a declared resource itself: `variableDeclaratorRest` reports "= expected" at the token found there (`token.pos`), while jeer reports the end of the token before it. The two differ when anything stands between them:

| statement | oracle | jeer |
| --- | --- | --- |
| `try (B a c = b) { }` | 1:31 | 1:30 |
| `try ( var _ ) { }` | 1:34 | 1:33 |
| `try (B a : b) { }` | 1:31 | 1:30 |

## Done when
- Every statement of the tables is rejected at the oracle's line and column, pinned by a small test
- The dev corpus still matches every file, and every fixture passes
