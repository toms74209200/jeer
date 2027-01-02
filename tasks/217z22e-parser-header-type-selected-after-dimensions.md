# Read a type selected after a primitive type or dimensions in the head of a class

Bounded context: `parser`. Prerequisite: none. What 217z3b says under "Shared with" holds here too.

javac's rule (`JavacParser` of JDK 25): `parseType` reads every type with `term3` in the mode `TYPE`. After a primitive type or a name with dimensions, `bracketsSuffix` returns to it, and `term3Rest` takes dots with names, type arguments and dimensions. It is `TypeRestGrammar` in `src/parser/instanceof.rs`. A type with type arguments ends with its dimensions, so `class A { a<b>[].c x; }` stays rejected (1:17: <identifier> expected).

`Finished` in `src/parser/types.rs` reads such a type already for casts and type arguments (`PARSED_ARGUMENT`), and `ArgumentType` holds it: a `TypeOrVoid` with its `TypeRest`. The places of this task read `Unselected`, which reads the names behind the dot only for their errors and then refuses the type at the dot.

`src/gjf` needs no change: it reads each of these fields as a `DeclaredType` and walks it as any `Walk`, so an `ArgumentType` in the place of the `Type` or `TypeOrVoid` compiles. A prototype that widened all fields of 217z22c to 217z22e at once wrote every row below as the oracle does. 217z22c did so for fields and methods: compare the stack again, since `Finished::run` had to stay out of line.

Widen `Superclass::ty`, the types of `Clause` and those of `Bound` to an `ArgumentType`.

Measured at master fce6b0ee0 with the profile gjf. The oracle formats every source.

| source | jeer |
| --- | --- |
| `class A extends int.x { }` | 1:20: '{' expected |
| `class A extends @X int.y implements @X B @Y [].c, int.x<int.y> { }` | 1:23: '{' expected |
| `class A implements B[].c { }` | 1:23: '{' expected |
| `interface A extends int.x, b[].c { }` | 1:24: '{' expected |
| `enum A implements int.x { }` | 1:22: '{' expected |
| `record A() implements int.x { }` | 1:26: '{' expected |
| `class A<T extends B[].c> { }` | 1:22: > expected |
| `class A<Q extends int.x> { }` | 1:22: > expected |
| `class A<T extends @X int.y & B[].c> { }` | 1:25: > expected |
| `class A { <Q extends int.x> void f() { } }` | 1:25: > expected |
| `class A { <Q extends int.@X x> void f() { } }` | 1:25: > expected |
| `class A { <Q extends A & int.x> void f() { } }` | 1:29: > expected |

## Done when
- Every row has an oracle fixture in gjf, and the sources of the kind `import a.B; class A extends int.@B x { }` have one in unused-imports
- An error after such a type is reported at javac's line and column
- No generated source that agrees with the oracle today differs, no nesting shape takes more stack, and ordinary sources are parsed no more slowly
- The dev corpus still matches every file, and every fixture passes
