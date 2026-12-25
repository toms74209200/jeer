# Read empty brackets after a lambda at the start of a statement

Bounded context: `parser`.

The oracle rejects `class A { void f() { () -> { }[]; } }` with "not a statement" at 1:31, while jeer rejects it with "illegal start of expression" at 1:32.

javac's rule (`JavacParser` of JDK 25): a statement, the parts of a `for` and a resource are read with `term(EXPR | TYPE)`. Most primaries of `term3` select the expression mode, but the case of a lambda does not, so `term3Rest` still runs in both modes after it. There `[` followed by `]` is the dimension of an array type, and an annotation may follow a dot. An index or a method reference selects the expression mode, after which empty brackets are an error again.

Measured at master 9ee47bbc, each as the only statement of `class A { void f() { ... } }`:

| statement | oracle | jeer |
| --- | --- | --- |
| `() -> { }[];` | 1:31 not a statement | 1:32 illegal start of expression |
| `b -> { }[]::g;` | 1:22 not a statement | 1:31 illegal start of expression |
| `b -> { }[].g;` | 1:30 not a statement | 1:31 illegal start of expression |
| `b -> { }.g[];` | 1:32 not a statement | 1:33 illegal start of expression |
| `b -> { }.@A g;` | 1:31 not a statement | 1:31 <identifier> expected |
| `for (b -> { }[]; ; ) { }` | 1:35 not a statement | 1:36 illegal start of expression |
| `try (b -> { }[]) { }` | 1:35 the message of a resource that is no variable | 1:36 illegal start of expression |

Both agree on `b -> { }[0][];`, `b -> { }::g[];`, `x = b -> { }[];`, `f(b -> { }[]);` and `x = b -> { }.@A g;`.

## Done when
- Every statement of the table is rejected with the oracle's message, line and column, pinned by a small test
- The dev corpus still matches every file, and every fixture passes
