# Refuse a lambda parameter without a name in the first formal parameter

Bounded context: `parser` (`ImplicitName` in `src/parser/lambdas.rs`). Prerequisite: none.

`formalParameters` of `JavacParser` (JDK 25) sets `allowThisIdent` while it reads the first formal parameter of a method or a constructor. `variableDeclaratorId` then reads a name for a lambda parameter too, so a parameter that is missing in front of a comma is an error there, and `this` is read as a name. jeer reads the lambdas in the annotations of the first formal parameter as it does everywhere else, so the source has no syntax error. The profile unused-imports accepts it; the profile gjf refuses it in the formatter with another message and place.

| source | oracle, both profiles | unused-imports | gjf |
| --- | --- | --- | --- |
| `class A { void f(@X((, b) -> 1) int c) { } }` | 1:22 <identifier> expected | accepted | 1:21 expected token: ','; generated <error> instead |
| `class A { void f(@X((a, , b) -> 1) int c, int d) { } }` | 1:24 <identifier> expected | accepted | 1:21 expected token: ','; generated <error> instead |
| `class A { void f(@X(() -> (, b) -> 1) int c) { } }` | 1:28 <identifier> expected | accepted | 1:27 expected token: ','; generated <error> instead |
| `class A { void f(final @X((, b) -> 1) int c) { } }` | 1:28 <identifier> expected | accepted | 1:27 expected token: ','; generated <error> instead |
| `class A { void f(A<@Y((, b) -> 1) B> c) { } }` | 1:24 <identifier> expected | accepted | 1:23 expected token: ','; generated <error> instead |
| `class A { void f(int @Y((, b) -> 1) [] c) { } }` | 1:26 <identifier> expected | accepted | 1:25 expected token: ','; generated <error> instead |
| `class A { A(@X((, b) -> 1) int c) { } }` | 1:17 <identifier> expected | accepted | 1:16 expected token: ','; generated <error> instead |
| `interface A { void f(@X((, b) -> 1) A... c); }` | 1:26 <identifier> expected | accepted | 1:25 expected token: ','; generated <error> instead |
| `class A { void f(@X(new B() { int e = (, b) -> 1; }) int c) { } }` | 1:40 <identifier> expected | accepted | 1:39 expected token: ','; generated <error> instead |
| `class A { void f(@X((, b) -> 1) A this, int d) { } }` | 1:22 <identifier> expected | accepted | 1:21 expected token: ','; generated <error> instead |
| `class A { void f(@X((a, this) -> 1) int c) { } }` | 1:25 <identifier> expected | 1:24 ')' expected | 1:24 ')' expected |

`formalParameters` clears the flag behind the first formal parameter, and a list of parameters inside of it clears it too. These sources agree today:

| source | unused-imports | gjf |
| --- | --- | --- |
| `class A { void f(int c, @X((, b) -> 1) int d) { } }` | accepted | 1:28 expected token: ','; generated <error> instead |
| `class A { void f(@X(new B() { void g(int d) { } int e = (, b) -> 1; }) int c) { } }` | accepted | 1:57 expected token: ','; generated <error> instead |
| `class A { void f(@X((int c) -> (, b) -> 1) int d) { } }` | accepted | 1:32 expected token: ','; generated <error> instead |
| `record A(@X((, b) -> 1) int c) { }` | accepted | 1:13 expected token: ','; generated <error> instead |
| `class A { Object o = (@X((, b) -> 1) int c) -> 1; }` | accepted | 1:26 expected token: ','; generated <error> instead |
| `class A { void f(@X((this, b) -> 1) int c) { } }` | 1:26 ')' expected | 1:26 ')' expected |

## Done when
- Every row is reported as the oracle does in both profiles, pinned by small tests, with an oracle fixture
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
