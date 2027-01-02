# Read a type selected after a primitive type or dimensions before a local variable

Bounded context: `parser`. Prerequisite: none. What 217z3b says under "Shared with" holds here too.

javac's rule (`JavacParser` of JDK 25): `parseType` reads every type with `term3` in the mode `TYPE`. After a primitive type or a name with dimensions, `bracketsSuffix` returns to it, and `term3Rest` takes dots with names, type arguments and dimensions. It is `TypeRestGrammar` in `src/parser/instanceof.rs`. A type with type arguments ends with its dimensions, so `class A { a<b>[].c x; }` stays rejected (1:17: <identifier> expected).

`Finished` in `src/parser/types.rs` reads such a type already for casts and type arguments (`PARSED_ARGUMENT`), and `ArgumentType` holds it: a `TypeOrVoid` with its `TypeRest`. The places of this task read `Unselected`, which reads the names behind the dot only for their errors and then refuses the type at the dot.

`src/gjf` needs no change: it reads each of these fields as a `DeclaredType` and walks it as any `Walk`, so an `ArgumentType` in the place of the `Type` or `TypeOrVoid` compiles. A prototype that widened all fields of 217z22c to 217z22e at once wrote every row below as the oracle does. 217z22c did so for fields and methods: compare the stack again, since `Finished::run` had to stay out of line.

Widen `LocalVariable::ty` and the types of `Catch` to an `ArgumentType`. Only a type behind modifiers and that of a catch clause are read as a type: without modifiers `int.x y;` is an expression first, and javac refuses it with "class expected" as jeer does.

Measured at master fce6b0ee0 with the profile gjf. The oracle formats every source.

| source | jeer |
| --- | --- |
| `class A { void f() { final int.x y; } }` | 1:31: <identifier> expected |
| `class A { void f() { final int.x y, z; } }` | 1:31: <identifier> expected |
| `class A { void f() { for (final int.x y : z) { } } }` | 1:36: <identifier> expected |
| `class A { void f() { try (final int.x y = z) { } } }` | 1:36: <identifier> expected |
| `class A { void f() { try (final int.x y[] = z) { } } }` | 1:36: <identifier> expected |
| `class A { void f() { try (final int.x @Y [] y = z) { } } }` | 1:36: <identifier> expected |
| `class A { void f() { try { } catch (int.x y) { } } }` | 1:40: <identifier> expected |
| `class A { void f() { try { } catch (int.x \| b[].c y) { } } }` | 1:40: <identifier> expected |
| `class A { void f() { final var[].c var; } }` | 1:33: <identifier> expected |

The oracle refuses these:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { final var[].c y; } }` | expected token: '['; generated y instead | 1:33: <identifier> expected |
| `class A { void f() { try (final int.x y @Y [] = z) { } } }` | com.google.common.base.VerifyException (...) | 1:36: <identifier> expected |

## Done when
- Every row has an oracle fixture in gjf, and the sources of the kind `import a.B; class A { void f() { final int.@B x y; } }` have one in unused-imports
- An error after such a type is reported at javac's line and column
- No generated source that agrees with the oracle today differs, no nesting shape takes more stack, and ordinary sources are parsed no more slowly
- The dev corpus still matches every file, and every fixture passes
