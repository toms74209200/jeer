# Write the comma behind a parameter only where the source has it

Bounded context: `gjf`. Prerequisite: none.

google-java-format writes a method parameter or a record component with its last name alone. In `declareOne` of `JavaInputAstVisitor` it then writes the comma only when the comma is the next token of the source. When the last name is the same as the first, a dot is next. So no comma is written, and the parameter behind it reports the dot as not generated, at its own start. `typed_parameter` of `src/gjf/visitor/declarations.rs` always writes the comma, and reports that one.

The parser refuses the record component until 217z65e. The oracle writes the comma of a lambda without looking at the source, and jeer does the same.

| source | oracle, gjf | jeer |
| --- | --- | --- |
| `class A { void f(int a, A b.b, int c) { } }` | 1:32 did not generate token "." | 1:25 expected token: '.'; generated , instead |
| `class A { void f(int a, A b.b.b, int c) { } }` | 1:34 did not generate token "." | 1:25 expected token: '.'; generated , instead |
| `class A { void f(int a, A b.b, A c.c) { } }` | 1:32 did not generate token "." | 1:25 expected token: '.'; generated , instead |
| `class A { A(int a, A b.b, int c) { } }` | 1:27 did not generate token "." | 1:20 expected token: '.'; generated , instead |
| `record A(int c, int a.a, int d) { }` | 1:26 did not generate token "." | 1:24 ',', ')', or '[' expected |
| `class A { void f(int a, A b.b) { } }` | 1:25 expected token: '.'; generated ) instead | the same |
| `class A { void f(int a, A b.c, int d) { } }` | 1:25 expected token: 'b'; generated c instead | the same |

## Done when
- Every row that the parser accepts is reported as the oracle does, pinned by small tests, with oracle fixtures
- No generated source that agrees with the oracle today differs, compared by message, line and column
- The dev corpus still matches every file, and every fixture passes
