# Read a lambda where javac takes it for the type of a variable

Bounded context: `parser`. If the layout of such a variable needs a change in `gjf` as well, slice the task. Prerequisites: 217z3b and 217z3c; 217z2b and 217z2c are about the same mode of the parser.

javac (`JavacParser` of JDK 25) reads the start of a statement, the first part of a `for` and a resource with `term(EXPR | TYPE)`. Most cases of `term3` select the expression mode, but the case of a lambda does not, and that of a switch expression returns before it could. So `wasTypeMode` holds behind them, and a name there makes a variable of which the lambda is the type. A colon behind a lambda in a `for` is a bad initializer for the same reason. In front of a statement a `switch` is a statement of its own.

The oracle leaves each accepted source as it is but for its line breaks. Measured at master 65dbd9883 with the profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { q -> q a; } }` | accepted | 1:22 not a statement |
| `class A { void f() { q -> { } a = b; } }` | accepted | 1:22 not a statement |
| `class A { void f() { (int q) -> q a; } }` | accepted | 1:22 not a statement |
| `class A { void f() { (p, q) -> q a, b; } }` | accepted | 1:22 not a statement |
| `class A { void f() { for (q -> q a; ;) g(); } }` | accepted | 1:27 not a statement |
| `class A { void f() { for (q -> q a : b) g(); } }` | accepted | 1:27 not a statement |
| `class A { void f() { for (switch (x) { } a; ;) g(); } }` | accepted | 1:27 not a statement |
| `class A { void f() { try (q -> q a = b) { } } }` | accepted | 1:27 the message of a resource that is no variable |
| `class A { void f() { try (switch (x) { } a = b) { } } }` | accepted | 1:27 the message of a resource that is no variable |
| `class A { void f() { for (() -> { } : b) g(); } }` | 1:27 bad initializer for for-loop | 1:27 not a statement |
| `class A { void f() { b -> { }[] x; } }` | accepted | 1:30 not a statement |
| `class A { void f() { b -> { }.@A g x = c; } }` | accepted | 1:31 not a statement |
| `class A { void f() { b -> { }.g<D> x; } }` | accepted | 1:34 not a statement |
| `class A { void f() { for (b -> { }[] x : c) { } } }` | accepted | 1:35 not a statement |
| `class A { void f() { try (b -> { }[] x = c) { } } }` | accepted | 1:35 the message of a resource that is no variable |
| `class A { void f() { for (b -> { }.g : c) { } } }` | 1:27 bad initializer for for-loop | 1:35 not a statement |
| `class A { void f() { switch (x) { } a; } }` | 1:37 not a statement | the same |
| `class A { void f() { x = q -> q a; } }` | 1:32 ';' expected | the same |

`Mode::ExpressionOrType` holds that mode while a lambda at such a start is read, and `StartSelectors` refuses what ends as a type: brackets, an annotated name. The rows with them were measured at master 92b6a1022 with that change, the others before it.

The tree that holds an expression where a type stands comes with 217z3b (parser) and is written by `src/gjf` with 217z3c; a lambda needs the same alternative, so take this task after them. The rows with a switch expression behind `for (` and `try (` stay here: they are read with `term(EXPR | TYPE)`, while 217z3d has the places that read a type. Errors inside such a switch expression are javac's already (the grammar of an expression reads it).

## Done when
- Every accepted source of the table has an oracle fixture, and every rejection its message, line and column in a small test
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
