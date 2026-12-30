# Refuse an annotated method reference that starts a binary expression as the oracle does

Bounded context: `gjf` (`src/gjf/visitor/operators.rs`, `src/gjf/visitor/primaries.rs`). Prerequisite: none. An acceptance difference: jeer formats what the oracle refuses.

A method reference whose qualifier is an annotated type is formatted by the oracle when it stands alone. As the first operand of a binary expression, of `instanceof` or of a conditional expression the oracle refuses it at the annotation: the enclosing expression starts behind the annotation for javac, so the annotation is no token of it. jeer refuses only where the qualifier has dimensions or a member of a generic type, and formats the others.

## Measured

With the Spotless oracle at 8dd2de6eb, in the profile gjf.

| source | oracle | jeer |
| --- | --- | --- |
| `class A { Object o = @X D::m instanceof D; }` | 1:25 did not generate token "@" | accepted |
| `class A { Object o = @X D<?>::m instanceof D; }` | 1:25 did not generate token "@" | accepted |
| `class A { Object o = @X D<?>::<D>m instanceof D; }` | 1:25 did not generate token "@" | accepted |
| `class A { Object o = @X a.D<?>::m instanceof D; }` | 1:25 did not generate token "@" | accepted |
| `class A { Object o = @X @Y D<?>::m instanceof D; }` | 1:28 did not generate token "@" | accepted |
| `class A { Object o = @X D<?>::m instanceof D d; }` | 1:25 did not generate token "@" | accepted |
| `class A { Object o = @X D<?>::m instanceof D && b; }` | 1:25 did not generate token "@" | accepted |
| `class A { Object o = @X D<?>::m + 1; }` | 1:25 did not generate token "@" | accepted |
| `class A { Object o = @X D<?>::m == null; }` | 1:25 did not generate token "@" | accepted |
| `class A { Object o = @X D::m ? a : b; }` | 1:25 did not generate token "@" | accepted |
| `class A { Object o = b ? @X D<?>::m instanceof D : c; }` | 1:29 did not generate token "@" | accepted |
| `class A { void f() { g(@X D<?>::m instanceof D); } }` | 1:27 did not generate token "@" | accepted |
| `class A { Object o = @X D[]::m instanceof D; }` | 1:25 did not generate token "@" | the same |
| `class A { Object o = @X D<?>.E<?>::m instanceof D; }` | 1:25 did not generate token "@" | the same |
| `class A { Object o = @X D<?>::m; }` | accepted | the same |
| `class A { Object o = (@X D<?>::m) instanceof D; }` | accepted | the same |
| `class A { Object o = 1 + @X D::m; }` | accepted | the same |
| `class A { Object o = a = @X D::m; }` | accepted | the same |
| `class A { Object o = !@X D::m; }` | accepted | the same |

## Done when
- Each row gives the oracle's answer, message and place, pinned by small tests and by oracle fixtures in the gjf table
- The place where the enclosing expression starts is carried from the operand, not read again from the text
- No generated source that agrees with the oracle today differs
- The dev corpus still matches every file, and every fixture passes
