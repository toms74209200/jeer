# Read a qualified name behind an ellipsis of a method parameter

Bounded contexts: `parser`, then `gjf`. Slice this task first: each slice changes one of them. Prerequisite: 217z65b.

javac refuses an ellipsis before the name of a receiver only while `allowThisIdent` holds. A lambda or a record in an annotation of the first formal parameter ends that. Then the first parameter is the receiver of the method, whatever its name, and google-java-format writes its type with the ellipsis and its whole name. A later parameter is written with its last name.

`Parameter::Receiver` has no place for the ellipsis or the annotations in front of it, so `NameOrReceiver` refuses every name behind one. The `Formal` of `src/gjf/visitor/declarations.rs` names every field of `Parameter::Receiver`, so a new field does not compile until `src/gjf` stops doing that. The walk has to read the annotations before the parser accepts them.

The oracle with unused-imports accepts every source but the marked ones, for which it reports the same as with gjf. jeer reports the same in both profiles:

| source | oracle, gjf | jeer |
| --- | --- | --- |
| `class A { void f(@X((int a) -> 1) A... b.c) { } }` | accepted | 1:43 varargs notation not allowed on receiver parameter |
| `class A { void f(@X((int a) -> 1) A... b.b) { } }` | accepted | 1:43 varargs notation not allowed on receiver parameter |
| `class A { void f(@X((int a) -> 1) A[]... b.c) { } }` | accepted | 1:45 varargs notation not allowed on receiver parameter |
| `class A { void f(@X((int a) -> 1) A @Y ... b.c) { } }` | accepted | 1:47 varargs notation not allowed on receiver parameter |
| `class A { void f(int a, A... b.c) { } }` | 1:25 expected token: 'b'; generated c instead | 1:33 ',', ')', or '[' expected |
| `class A { void f(@X((int a) -> 1) A... b.c, int d) { } }` (marked) | 1:40 varargs parameter must be the last parameter | 1:43 varargs notation not allowed on receiver parameter |
| `class A { void f(int a, A... b.c, int d) { } }` (marked) | 1:30 varargs parameter must be the last parameter | 1:33 ',', ')', or '[' expected |
| `class A { void f(A... b.c) { } }` (marked) | 1:26 varargs notation not allowed on receiver parameter | the same |

## Done when
- Every row is reported or written as the oracle does in both profiles, pinned by small tests, with oracle fixtures
- No source that the oracle refuses is accepted in the profile gjf
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
