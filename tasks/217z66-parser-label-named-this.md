# Read a label named this as javac does

Bounded context: `parser` (`Classify` in `src/parser/blocks.rs`). Prerequisite: none.

javac reads a statement that starts with `this` as an expression. The term is an identifier tree of the name `this`, and a colon behind an expression that is an identifier makes it the label of the statement, so `this` is accepted as a label. jeer refuses it. The answer is the same in the profiles gjf and unused-imports:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f(int c) { this: a(); } }` | accepted | 1:27 not a statement |
| `class A { void f() { this : a(); } }` | accepted | 1:22 not a statement |
| `class A { void f() { this: while (true) { break; } } }` | accepted | 1:22 not a statement |
| `class A { void f() { this: { } } }` | accepted | 1:22 not a statement |
| `class A { A() { this: this(); } }` | accepted | 1:17 not a statement |
| `class A { void f() { a: this: b(); } }` | accepted | 1:25 not a statement |
| `class A { void f() { if (b) this: a(); } }` | accepted | 1:29 not a statement |
| `class A { void f() { switch (a) { case 1: this: b(); } } }` | accepted | 1:43 not a statement |
| `class A { void f(@X(() -> { this: a(); }) int c) { } }` | accepted | 1:29 not a statement |
| `class A { void f() { this: int a = 1; } }` | line 1 variable declaration not allowed here | 1:22 not a statement |
| `class A { void f() { this: } }` | line 1 illegal start of statement | 1:22 not a statement |
| `class A { void f() { super: a(); } }` | line 1 '.' expected | 1:27 '.' expected |

The columns of the last rows are to be measured, and so are `break this;` and `continue this;`.

## Done when
- Every row is reported or written as the oracle does in both profiles, pinned by small tests, with an oracle fixture
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- The dev corpus still matches every file, and every fixture passes
