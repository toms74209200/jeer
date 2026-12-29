# Read a qualified name of a parameter as javac does

Bounded contexts: `parser`, then `gjf`. Slice this task first: each slice changes one of them. Prerequisite: none.

`variableDeclaratorId` of `JavacParser` (JDK 25) reads a qualified name for every parameter. While `allowThisIdent` holds, it refuses a name that is no receiver. Elsewhere it returns the parameter without an error, and only google-java-format refuses most of these sources, since it writes the last name alone. jeer refuses them in the parser, in the profile unused-imports too. It reads such a name only for the first formal parameter, and not with an ellipsis. In a catch parameter it does not read `a.this`, which javac allows while the flag holds.

Measured at the head of 217z54b. The oracle with unused-imports accepts every source, and jeer reports the same in both profiles:

| source | oracle, gjf | jeer |
| --- | --- | --- |
| `class A { void f(@X(() -> { try { } catch (E a.this) { } }) int c) { } }` | 1:44 expected token: 'a'; generated this instead | 1:52 ')' expected |
| `class A { void f(@X(() -> { try { } catch (E this.this) { } }) int c) { } }` | 1:44 expected token: '.'; generated ) instead | 1:55 ')' expected |
| `class A { void f() { try { } catch (E a.b) { } } }` | 1:37 expected token: 'a'; generated b instead | 1:42 ')' expected |
| `class A { void f(int a, A b.c) { } }` | 1:25 expected token: 'b'; generated c instead | 1:30 ',', ')', or '[' expected |
| `class A { void f(int a, A b.c, int d) { } }` | 1:25 expected token: 'b'; generated c instead | 1:30 ',', ')', or '[' expected |
| `class A { void f(int a, A... b.c) { } }` | 1:25 expected token: 'b'; generated c instead | 1:33 ',', ')', or '[' expected |
| `class A { void f(@X((int a) -> 1) A... b.c) { } }` | accepted | 1:43 varargs notation not allowed on receiver parameter |
| `record A(int a.b) { }` | 1:1 expected token: 'int'; generated ) instead | 1:17 ',', ')', or '[' expected |
| `record A(int c, int a.b) { }` | 1:17 expected token: 'a'; generated b instead | 1:24 ',', ')', or '[' expected |
| `class A { Object o = (int a.b) -> 1; }` | 1:22 expected token: 'int'; generated ) instead | 1:30 ',', ')', or '[' expected |
| `class A { Object o = (int a, int a.b) -> 1; }` | 1:30 expected token: 'a'; generated b instead | 1:37 ',', ')', or '[' expected |
| `class A { Object o = (final int a.b) -> 1; }` | 1:22 expected token: 'final'; generated ) instead | 1:36 ',', ')', or '[' expected |

## Done when
- Every row is reported or written as the oracle does in both profiles, pinned by small tests, with oracle fixtures
- No slice makes the profile gjf accept a source that the oracle refuses
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
