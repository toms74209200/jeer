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
| `class A { void f() { this: int a = 1; } }` | 1:32 variable declaration not allowed here | 1:22 not a statement |
| `class A { void f() { this: } }` | 1:28 illegal start of statement | 1:22 not a statement |

A jump to such a label is refused, in the first formal parameter too. These were measured with the profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { this: while (true) { break this; } } }` | 1:48 ';' expected | 1:22 not a statement |
| `class A { void f() { this: while (true) { continue this; } } }` | 1:51 ';' expected | 1:22 not a statement |
| `class A { void f(@X(() -> { this: while (true) { break this; } }) int c) { } }` | 1:55 ';' expected | 1:29 not a statement |
| `class A { void f(@X(() -> { this: while (true) { continue this; } }) int c) { } }` | 1:58 ';' expected | 1:29 not a statement |
| `class A { void f() { super: a(); } }` | 1:27 '.' expected | the same |
| `class A { void f() { (this): a(); } }` | 1:22 not a statement | the same |
| `class A { void f() { this.b: a(); } }` | 1:26 not a statement | the same |

## Done when
- Every row is reported or written as the oracle does in both profiles, pinned by small tests, with an oracle fixture
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- The dev corpus still matches every file, and every fixture passes
