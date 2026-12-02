# Format expressions and types from the typed tree

Bounded context: `gjf` (`src/gjf/`).

GJF's JavaInputAstVisitor for expressions and types over the new parser's types, replacing the visitor's procedures for these constructs, with no deferral: dot chains, calls and arguments (hugging, tabular arguments, format strings), lambdas and method references, binary, conditional and casts, creators and array initializers, and annotated types through visitAnnotatedType's arms.

The cases the first parser's visitor tasks held, oracle against it:
- an annotated `void` or primitive type joined as an annotated primitive (157e): the void-*-annotated-* fixtures, and with no fixture yet `<T extends` then `@A void>`, `new B<` then `@A void>()`, `instanceof` then `@A void`, `(@A void & B) y`, `(A & @B @C void) y`, `(@A` then `int) y` and `(A &` then `@B int) y`
- an annotated method reference qualifier: visitAnnotatedType's expression arm joins `@A "s"::length` and the rest (157g; the annotated-*-method-reference-after-newline fixtures), and its member select and array type arms fail GJF's token check with `did not generate token "@"` on `@A int[]::new`, `@A a.b::m`, `@A B<C>.D::m`, `@A B<C>[]::new`, `@A B.this::m` and `@A B.super::m` (157f, no fixture yet)
- an annotated select in an expression, `a.` then `@A` then `B.c();` (157h; annotated-qualified-statement-*)
- GJF's token check on a type test's dropped annotations (task 164cb's review, checked on the oracle): javac drops the modifiers' annotations of `a instanceof @A B[].x` and the annotations before term3Rest's `.` in `a instanceof B[].x @A() .y` and `@A(1) .y`, so GJF fails with `did not generate token "@"` and `expected token: '@'; generated . instead`, where jeer formats them or reports `illegal start of type` after its cleanups turn `@A()` into `@A`; oracle fixtures first

## Done when
- Oracle fixtures for the cases above with no fixture yet are added in a fixtures task first
- The visitor formats every expression and type from the typed tree as GJF does, with no deferral, the fixtures above pass with their skip markers deleted, each rejected one (157f's token check) with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`, and the visitor calls the projection no more (cleanups and reflow do until task 168c)
- Every fixture and the dev corpus pass
