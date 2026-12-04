# Format declarations and statements from the typed tree

Bounded context: `gjf` (`src/gjf/`).

GJF's JavaInputAstVisitor for declarations and statements, ported over the new parser's types (tasks 161 to 167) instead of the first parser's `Node`: each visit takes the construct's type, so a shape it cannot hold is not representable and no visit checks a shape again or defers (`Unformatted::Deferred`). It replaces the visitor's procedures for these constructs as it goes, and reads an expression through the parser's projection into `Node` until task 168b, so it runs on every fixture and the dev corpus from its first commit. Where an expression the `Node` visitor still formats holds a statement or a declaration (a lambda body, an anonymous class body, a switch expression's cases), the `Node` visitor finds the construct's typed node by its token span and hands it to this visitor; task 168b removes that lookup with the `Node` visitor.

The cases the first parser's visitor tasks held, oracle against it, with their fixtures where they have one:
- annotated varargs: `void f(a` then `@A` then `... x) {}` joins to `void f(a @A ... x) {}` (157c, no fixture yet); a lambda's `(String @A` then `... xs) -> {}` (157ca; lambda-annotated-varargs-parameter-*)
- annotated dimensions as maybeAddDims writes them: lambda-var-annotated-trailing-dimension-parameter-after-newline, and a field, a local and a parameter with an annotated dimension before and after the name (157i, no fixture yet)
- annotations after type parameters (annosAfterParams): `<T>` then `@Q int m()`, annotated-generic-void-method-after-newline, and `<T>` then `@Q B() {}` in `class Ma` (`expected token: 'Q'; generated ( instead`) (157j); at top level, the same three forms (`<T> @Q B() {}` in an implicit class, `<T> @A void f() {}` and `<T> @A int f() {}`) are task 168aa's, as the parser rejects them until it reads them
- an implicit var with annotated dimensions: the twenty-one reject-*var-annotated-array-* fixtures, reject-var-annotated-array-after-{brace,final,for}-line among them, GJF's token check at its last sync; `final var x @A [] = null;` (`L2 ... expected token: '@'; generated = instead`, no fixture yet) (157d)
- a try resource's declarator dimensions: `try (A` then `x[] = null) {}` joins to one line (157k, no fixture yet)
- a catch parameter's declarator dimensions (task 165b's parser reads them, as javac's variableDeclaratorId does): `try {} catch (E e[]) {}` breaks its blocks as GJF does, where the visitor, finding a dimension after the name, leaves the statement as written; try-catch-array-parameter
- an annotation type with type parameters or an extends clause (task 166c, checked on the oracle): javac's interfaceDeclaration reads both after `@interface`, and GJF's token check rejects `@interface A<T> extends B {}` (`expected token: '<'; generated { instead`), where jeer formats it; oracle fixture first

## Done when
- Oracle fixtures for the cases above with no fixture yet are added in a fixtures task first
- The visitor formats every declaration and statement from the typed tree as GJF does, with no deferral, and the fixtures above pass with their skip markers deleted, each rejected one (GJF's token check at its last sync), the top-level forms excepted, which task 168aa's rows hold, with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every fixture and the dev corpus pass
