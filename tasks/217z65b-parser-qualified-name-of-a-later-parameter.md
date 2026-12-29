# Read a qualified name of a later method parameter

Bounded context: `parser`. Prerequisite: none.

`variableDeclaratorId` of `JavacParser` (JDK 25) reads a qualified name for every parameter. While `allowThisIdent` holds, it refuses a name that is no receiver. The flag holds for the first formal parameter alone, so behind it javac returns the parameter without an error. google-java-format then writes the last name alone and refuses the source by its token check. RemoveUnusedImports accepts it, and keeps an import of the first name.

`parameters` in `src/parser/declarations.rs` refuses such a name. `NameOrReceiver` reads it already, and `Parameter::Receiver` holds it. `src/gjf` is ready: it writes a receiver behind the first parameter with its last name, and its walk reads the first name. The form has no place for an ellipsis, so a name behind one stays refused until 217z65f.

The oracle with unused-imports accepts every source, and jeer reports the same in both profiles:

| source | oracle, gjf | jeer |
| --- | --- | --- |
| `class A { void f(int a, A b.c) { } }` | 1:25 expected token: 'b'; generated c instead | 1:30 ',', ')', or '[' expected |
| `class A { void f(int a, A b.c, int d) { } }` | 1:25 expected token: 'b'; generated c instead | 1:30 ',', ')', or '[' expected |
| `class A { void f(int a, A b /* c */ . c) { } }` | 1:25 expected token: 'b'; generated c instead | 1:40 ',', ')', or '[' expected |
| `class A { A(int a, A b.c) { } }` | 1:20 expected token: 'b'; generated c instead | 1:25 ',', ')', or '[' expected |
| `import x.b; class A { void f(int a, A b.c) { } }` | 1:37 expected token: 'b'; generated c instead | 1:42 ',', ')', or '[' expected |

With unused-imports the oracle keeps the import of the last row.

A throwaway build that reads later parameters with `NameOrReceiver` gave the oracle's answer for 106 of 8,000 generated sources that differ today, and changed none that agrees.

## Done when
- Every row is reported as the oracle does in both profiles, pinned by small tests, with oracle fixtures
- No source that the oracle refuses is accepted in the profile gjf
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
