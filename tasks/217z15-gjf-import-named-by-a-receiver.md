# Keep an import that only the qualifier of a receiver names

Bounded context: `gjf` (`Walk` for `Parameter` in `src/gjf/walk.rs`).

GJF removes an import whose simple name no identifier of the file has. `RemoveUnusedImports` walks the tree with the `TreePathScanner` of javac, whose `visitVariable` also scans `getNameExpression`. For a receiver that is its qualifier with `this`, so the first name of the qualifier counts as used. The names after a `.` do not.

jeer walks the modifiers and the type of a `Parameter::Receiver` and leaves its qualifier out. It removes the import when nothing else names it.

This file compiles, and the oracle keeps its import:

```java
package p;

import p.A.B;

class A { class B { class C { C(A.B B.this) {} } } }
```

## Measured

With the parser that reads a qualifier of any length, with the profile gjf, over 25 sources. The class is `A` with `B` in it and `C` in `B`.

| import | parameter | oracle | jeer |
| --- | --- | --- | --- |
| `p.A.B` or `static q.D.B` | `A.B B.this` | keeps | removes |
| `q.C` | `p.A.B.C C.this` | keeps | removes |
| `p.A.B`, `p.A`, `q.C` or `static q.D.B` | `A.B A.B.this` | removes | removes |
| `p.A.B`, `p.A`, `q.C` or `static q.D.B` | `p.A A.this` | removes | removes |
| `q.*` | each of these | keeps | keeps |

## Done when
- Each row gives the oracle's output, also for a qualifier of two and of three names whose first name is the import
- An oracle fixture of our own in the gjf table and one in the unused-imports table cover a kept and a removed import, and a white-box test covers the walk of the qualifier
- The dev corpus still matches every file, and every fixture passes
