# Keep an import that only the name of an enum with a constant names

Bounded context: `gjf` (`Walk` for `TypeDeclaration` in `src/gjf/walk.rs`).

GJF removes an import whose simple name no identifier of the file has. The name of a declared type is no identifier of the tree, but javac gives each enum constant the name of its enum twice: `enumeratorDeclaration` builds a variable whose type is `Ident(enumName)`, with a `JCNewClass` of the same `Ident(enumName)` as its initializer. `TreeScanner.visitVariable` scans both, so the name of an enum with at least one constant counts as used.

jeer walks the annotations, the arguments and the body of an `EnumConstant` and never reads the name of the enum. It removes the import when nothing else names it.

This file compiles when `q.State` exists, and the oracle keeps its import:

```java
package p;

import q.State;

class A { enum State { ON } }
```

## Measured

With the profile gjf, in a file of the package `p`. The import is `q.State` or `static q.D.State`.

| declaration | oracle | jeer |
| --- | --- | --- |
| `class A { enum State { ON } }` | keeps | removes |
| `enum State { ON }` | keeps | removes |
| `enum State { ON, OFF; int x; }` | keeps | removes |
| `class A { enum State { ON(1) { int f() { return 1; } }; State(int a) {} } }` | keeps | removes |
| `class A { void f() { enum State { ON } } }` | keeps | removes |
| `interface I { @X enum State implements J { @Y ON } }` | keeps | removes |
| `class A { enum State {} }` | removes | removes |
| `class A { enum State { ; int x; } }` | removes | removes |
| `class A { enum State { ; State a; } }` | keeps | keeps |
| `class A { class State {} }` | removes | removes |

For each of these declarations both remove `q.r.Other` and `p.State`, and both keep `q.*`.

## Done when
- Each row gives the oracle's output
- An oracle fixture of our own in the gjf table and one in the unused-imports table cover a kept and a removed import, and a white-box test covers the walk of an enum with a constant and of one without
- The dev corpus still matches every file, and every fixture passes
