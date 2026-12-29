# Remove an import that only the `var` of a declaration names

Bounded context: `gjf` (`Walk` for the declarations that can have the type `var`, in `src/gjf/walk.rs`).

GJF removes an import whose simple name no identifier of the file has. The `var` of a declaration without a type is no identifier of javac's tree:

- `variableDeclaratorRest` reads the type, and sets it to null when it is the name `var` (local variables, `for`, resources)
- `parsePattern` does the same for a binding of a record pattern
- a lambda whose parameters are declared with `var` is implicit, so its parameters have no type

`TreeScanner.visitVariable` then has no type to scan. jeer walks the type `var` as a name like any other, so it keeps the import.

Only a static import can have this name in code that compiles, since no type is called `var`. This file compiles when the class `q.D` has a static method `var`, and the oracle removes its import:

```java
import static q.D.var;

class A { void f() { var x = 1; } }
```

## Measured

With the profile gjf at 6ec49ead0, for the import `static q.D.var`. No file of the dev corpus imports the name.

| declaration | oracle | jeer |
| --- | --- | --- |
| `var x = 1;`, `final var x = 1;`, `@X var x = 1;` as a local variable | removes | keeps |
| `for (var i = 0; ; ) {}`, `for (var x : y) {}` | removes | keeps |
| `try (var x = y) {}` | removes | keeps |
| `(var x) -> 1`, `(final var x, var y) -> 1`, `(@X var _) -> 1` | removes | keeps |
| `o instanceof R(var x)`, `o instanceof R(S(var x), T t)`, `case R(var x, var _) ->` | removes | keeps |
| `int x = var(1);`, `var x = var(1);`, `int x = var;`, `var = 1;`, `var.g();` | keeps | keeps |
| `new var()`, `var::new`, `@var int x;` | keeps | keeps |
| `int var = 1;`, `void var() {}` | removes | removes |

The oracle rejects `var` as the type of a field, a parameter of a method, a `catch`, a record component, a method, a cast, a type argument and an `instanceof` without a record, and jeer gives the same message for each. For each declaration above both remove `q.D.other`.

The dimensions of such a type are gone with it, so an annotation on them is no use of its import either. Measured with the profile unused-imports at 37b3b7f40, for the import `a.N`; the profile gjf refuses the declarations that the oracle removes the import for, with the same message in both:

| declaration | oracle | jeer |
| --- | --- | --- |
| `var @N [] x = y;`, `var x @N [] = y;`, `var @N [] x;` as a local variable | removes | keeps |
| `for (var @N [] x : y) { }`, `for (var x @N [] : y) { }`, `for (var @N [] x = y; ; ) { }` | removes | keeps |
| `try (var @N [] x = y) { }`, `try (var x @N [] = y) { }` | removes | keeps |
| `var @N(B.c) [] x = y;` with the import `a.B` | removes both | keeps both |
| `(var @N [] x) -> 1`, `(var x @N []) -> 1` | keeps | keeps |
| `@N var x = y;`, `int @N [] x = y;`, `int x @N [] = y;` | keeps | keeps |

## Done when
- Each row gives the oracle's output
- An oracle fixture of our own in the gjf table and one in the unused-imports table cover a removed import and one that a call of `var` keeps, and a white-box test covers the walk of each kind of declaration
- The dev corpus still matches every file, and every fixture passes
