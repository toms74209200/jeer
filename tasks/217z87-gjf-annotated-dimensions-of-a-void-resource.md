# Refuse annotated dimensions behind the name of a resource of the type void

Bounded context: `gjf`. Prerequisite: none.

google-java-format writes the type of a resource whole: `visitTry` of `JavaInputAstVisitor` calls `declareOne` without the dimensions, so the type is scanned with those behind the name in it. `visitAnnotatedArrayType` writes only the dimensions that come next in the source, and its `Verify.verify(dims.isEmpty())` throws for an annotated one behind the name. `resource_type` in `src/gjf/visitor/declarations.rs` does this for every type but `void`, which it writes without the dimensions of the name.

Measured at master fce6b0ee0 with the profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { try (final void y @Y [] = z) { } } }` | com.google.common.base.VerifyException (...) | accepted |
| `class A { void f() { try (final void y[] @Y [] = z) { } } }` | com.google.common.base.VerifyException (...) | accepted |
| `class A { void f() { try (@X void y @Y [] = z; w) { } } }` | com.google.common.base.VerifyException (...) | accepted |
| `class A { void f() { try (w; final void y @Y [] = z) { } } }` | com.google.common.base.VerifyException (...) | accepted |
| `class A { void f() { try (final void y[] = z) { } } }` | formats | the same |
| `class A { void f() { final void y @Y [] = z; } }` | formats | the same |
| `class A { void f() { for (final void y @Y [] : z) { } } }` | formats | the same |

With `DeclaredType::Selected(_)` in the first arm of `resource_type` widened to every type, all rows agree.

## Done when
- Every row has an oracle fixture
- No generated source that agrees with the oracle today differs
- The dev corpus still matches every file, and every fixture passes
