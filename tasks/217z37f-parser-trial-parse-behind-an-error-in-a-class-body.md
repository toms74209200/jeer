# Read a class body on behind a syntax error as javac's trial does

Bounded context: `parser`. Prerequisite: 217z37d.

Inside the body of a top level member the trial meets class bodies: anonymous classes, local classes, enums and records. `classInterfaceOrRecordBody` and `enumBody` skip with `skip(false, true, false, false)` behind an error, and a member behind it is read on. Port them as recovered productions over the head of 217z37c and the block of 217z37d.

Measured at the head of 217z37a, profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `void f() { (B) new C() { int 1; }; }` | 1:12 not a statement | 1:29 <identifier> expected |
| `void f() { a + new C() { int x }; }` | 1:14 not a statement | 1:31 ';' expected |
| `void f() { x = new C() { int 1; }; y + 1; }` | 1:38 not a statement | 1:29 <identifier> expected |
| `void f() { class B { int 1; } x + 1; }` | 1:33 not a statement | 1:25 <identifier> expected |
| `void f() { enum E { A; B } x + 1; }` | 1:30 not a statement | 1:25 <identifier> expected |

Of 80,000 sources generated for the bodies of anonymous classes and enum constants at the head of 217z28, 406 differed by a "not a statement" javac reports before another error, nearly all at the top level; that count is shared with 217z37d. Both sides refuse every one of them, and a class body with a syntax error inside a top level method of a compact source file is rare: if the productions of this task come out larger than those of 217z37d, say so with the count measured then and leave the task.

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column; every accepted source stays accepted and every refused one refused
- Accepted sources are not parsed more slowly, no nesting shape takes more stack, and a refused long file stays linear
- The dev corpus still matches every file, and every fixture passes
