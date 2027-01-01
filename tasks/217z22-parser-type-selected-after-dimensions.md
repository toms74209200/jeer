# Read a type selected after a primitive type or dimensions in a declaration

Bounded contexts: `gjf` first, then `parser`. Slice the task before the first change.

The oracle formats `class A { int.x y; }` and `class A { a[]<T> x; }`, while jeer rejects them.

javac's rule (`JavacParser` of JDK 25): `parseType` reads every type with `term3` in the mode `TYPE`. After a primitive type or a name with dimensions, `bracketsSuffix` returns to it, and

- `typeArgumentsOpt` takes type arguments after the dimensions of a name
- `term3Rest` takes dots with names, type arguments and dimensions. It is `TypeRestGrammar` in `src/parser/instanceof.rs`

A type with type arguments ends with its dimensions, so `class A { a<b>[].c x; }` stays rejected.

jeer reads such a type (`ArgumentType`, a type with its `TypeRest`) in a parameter, a record component, a cast, a pattern and a type argument, but without type arguments after dimensions. A target of `instanceof` has both (`TestedType`). The other places hold a `Type` or a `TypeOrVoid`: `Field`, `Returns`, `LocalVariable`, `Superclass`, `Clause`, `Bound` and `Catch`. There `Unselected` in `src/parser/types.rs` reads the names after the dot only for their errors, then refuses the type at the dot.

`gjf` reads those fields as a `Type` or a `TypeOrVoid` (`typed_type`, `typed_type_or_void` and `typed_clause` in `src/gjf/visitor/`, and `src/gjf/walk.rs`). It prints an `ArgumentType` already. A first slice can make its readers take either, so that the parser can widen the fields one by one.

Measured at master eb1310bcb with the profile gjf. The oracle formats every source of the tables.

A dot after a primitive type or after dimensions:

| source | jeer |
| --- | --- |
| `class A { int.x y; }` | 1:14: <identifier> expected |
| `class A { B[].c y; }` | 1:14: <identifier> expected |
| `class A { B[].@X c y; }` | 1:14: <identifier> expected |
| `class A { int.x<D>[] f() { } }` | 1:14: <identifier> expected |
| `class A extends int.x { }` | 1:20: '{' expected |
| `class A implements B[].c { }` | 1:23: '{' expected |
| `class A<T extends B[].c> { }` | 1:22: > expected |
| `class A { void f() { final int.x y; } }` | 1:31: <identifier> expected |
| `class A { void f() { try (final int.x y = z) { } } }` | 1:36: <identifier> expected |
| `class A { void f() { for (final int.x y : z) { } } }` | 1:36: <identifier> expected |
| `class A { void f() { try { } catch (int.x y) { } } }` | 1:40: <identifier> expected |
| `int.x f() { }` | 1:1: class, interface, annotation type, enum, record, method or field expected |
| `int . x y;` | 1:1: class, interface, annotation type, enum, record, method or field expected |
| `A[] . x y;` | 1:1: class, interface, annotation type, enum, record, method or field expected |
| `A[] . x f() { }` | 1:1: class, interface, annotation type, enum, record, method or field expected |

Measured at the head of 217z63, the same in the profile unused-imports:

| source | jeer |
| --- | --- |
| `class A<Q extends int.x> { }` | 1:22: > expected |
| `class A { <Q extends int.x> void f() { } }` | 1:25: > expected |
| `class A { <Q extends int.@X x> void f() { } }` | 1:25: > expected |
| `class A { <Q extends A & int.x> void f() { } }` | 1:29: > expected |

Type arguments after dimensions:

| source | jeer |
| --- | --- |
| `class A { a[]<T> x; }` | 1:14: <identifier> expected |
| `class A { a[]<T>.b[] x; }` | 1:14: <identifier> expected |
| `class A { void f() { B[]<D> y; } }` | 1:23: not a statement |
| `class A { void f(B[]<D> y) { } }` | 1:21: <identifier> expected |
| `class A { B f = (B[]<D>) x; }` | 1:21: ')' expected |
| `class A { boolean f = x instanceof D(B[]<D> y); }` | 1:41: <identifier> expected |
| `class A { B<C[]<D>> y; }` | 1:16: > or ',' expected |
| `record A(B[]<D> y) { }` | 1:13: <identifier> expected |

## Shared with 217z3b to 217z3d and 217z78

A switch expression and a lambda stand where javac reads a type as well (`case SWITCH` and the lambda of `term3` return in any mode). 217z3b puts such an expression beside `Void` and `Type` in `TypeOrVoid`, so that every field that holds a `TypeOrVoid` gets it at once. Two things follow for this task:

- Widen a field to a type with its `TypeRest` by keeping its `TypeOrVoid` (as `ArgumentType`, `Parameter::Formal` and `Component` do), not by a type of its own. `LocalVariable`, `Superclass`, `Clause`, `Bound` and `Catch` hold a `TypeOrVoid` already (measured at 202b03ff0); `Field::ty` and `Returns::Value` hold a `Type`, and both tasks need them widened: `switch (a) { } x;` and `switch (a) { } f() { }` at the top level of a file are formatted by the oracle. Whichever task comes first widens the two
- `src/gjf` reads these fields through `DeclaredType` (`typed_type_or_void`, `typed_declared` in `src/gjf/visitor/declared.rs`). One slice that makes every reader of a declared type go through it serves both tasks, and 217z3c can then add the expression in that one place

The tables below were measured long before; measure them again first.

## Done when
- Every row has an oracle fixture and passes
- An error after such a type is reported at javac's line and column, such as 1:18 for `class A { int.x y z; }`
- The dev corpus still matches every file, and every fixture passes
