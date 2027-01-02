# Read a type selected after a primitive type or dimensions before a field or a method

Bounded context: `parser`. Prerequisite: 217z22b.

javac's rule (`JavacParser` of JDK 25): `parseType` reads every type with `term3` in the mode `TYPE`. After a primitive type or a name with dimensions, `bracketsSuffix` returns to it, and `term3Rest` takes dots with names, type arguments and dimensions. It is `TypeRestGrammar` in `src/parser/instanceof.rs`. A type with type arguments ends with its dimensions, so `class A { a<b>[].c x; }` stays rejected (1:17: <identifier> expected).

`Finished` in `src/parser/types.rs` reads such a type already for casts and type arguments (`PARSED_ARGUMENT`), and `ArgumentType` holds it: a `TypeOrVoid` with its `TypeRest`. The places of this task read `Unselected`, which reads the names behind the dot only for their errors and then refuses the type at the dot.

`src/gjf` needs no change: it reads each of these fields as a `DeclaredType` and walks it as any `Walk`, so an `ArgumentType` in the place of the `Type` or `TypeOrVoid` compiles. A prototype that widened all fields of 217z22c to 217z22e at once wrote every row below as the oracle does.

Widen `Field::ty` and `Returns::Value` to an `ArgumentType`. At the top level of a file the decision that a member starts has to take the dot as well. The annotations between type parameters and the return type are its first ones and stay in `Base::annotations`, where `src/gjf` writes them apart.

Measured at master fce6b0ee0 with the profile gjf. The oracle formats every source but the two with a name that is not `var` behind `var[].c`.

| source | jeer |
| --- | --- |
| `class A { int.x y; }` | 1:14: <identifier> expected |
| `class A { B[].c y; }` | 1:14: <identifier> expected |
| `class A { B[].@X c y; }` | 1:14: <identifier> expected |
| `class A { int.x<D>[] f() { } }` | 1:14: <identifier> expected |
| `class A { int.F c() { } }` | 1:14: <identifier> expected |
| `class A { int[].F c() { } }` | 1:16: <identifier> expected |
| `class A { int.F c, d; }` | 1:14: <identifier> expected |
| `class A { int.F[] c[], d; }` | 1:14: <identifier> expected |
| `class A { int.F @X [] c, d; }` | 1:14: <identifier> expected |
| `class A { B[].F @X [] c @Y [] = d; }` | 1:14: <identifier> expected |
| `class A { @X int.y c; }` | 1:17: <identifier> expected |
| `class A { @X B @Y [].y c; }` | 1:21: <identifier> expected |
| `class A { @X int.y f() { } }` | 1:17: <identifier> expected |
| `class A { <T> @X int.y f() { } }` | 1:21: <identifier> expected |
| `class A { <T> @X B[].y[] f() { } }` | 1:21: <identifier> expected |
| `class A { <T> int.@X y f() { } }` | 1:18: <identifier> expected |
| `class A { <T> @X B @Y [].y c() { } }` | 1:25: <identifier> expected |
| `int.x f() { }` | 1:1: class, interface, annotation type, enum, record, method or field expected |
| `int . x y;` | 1:1: class, interface, annotation type, enum, record, method or field expected |
| `A[] . x y;` | 1:1: class, interface, annotation type, enum, record, method or field expected |
| `A[] . x f() { }` | 1:1: class, interface, annotation type, enum, record, method or field expected |
| `class A { var[].c var; }` | 1:14: 'var' is not allowed here |

The oracle refuses these:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { int.x y z; }` | 1:18: ';' expected | 1:14: <identifier> expected |
| `class A { var[].c y; }` | expected token: '['; generated y instead | 1:14: 'var' is not allowed here |

## Shared with 217z22d, 217z22e, 217z3b to 217z3d and 217z78

A switch expression and a lambda stand where javac reads a type as well (`case SWITCH` and the lambda of `term3` return in any mode). 217z3b puts such an expression beside `Void` and `Type` in `TypeOrVoid`, so that every field that holds a `TypeOrVoid` gets it at once. So

- widen a field to a type with its `TypeRest` by keeping its `TypeOrVoid` (as `ArgumentType`, `Parameter::Formal` and `Component` do), not by a type of its own. `LocalVariable`, `Superclass`, `Clause`, `Bound` and `Catch` hold a `TypeOrVoid`; `Field::ty` and `Returns::Value` hold a `Type`, and 217z3b needs them widened as well: `switch (a) { } x;` and `switch (a) { } f() { }` at the top level of a file are formatted by the oracle. Whichever task comes first widens the two
- `src/gjf` reads all of them through `DeclaredType`, so 217z3c can add the expression in that one place

## Done when
- Every row has an oracle fixture in gjf, and the sources of the kind `import a.B; class A { int.@B x y; }` have one in unused-imports
- An error after such a type is reported at javac's line and column
- No generated source that agrees with the oracle today differs, no nesting shape takes more stack, and ordinary sources are parsed no more slowly
- The dev corpus still matches every file, and every fixture passes
