# Format members from the typed tree

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

GJF's JavaInputAstVisitor ported over the new parser's types (tasks 161 to 167) instead of the first parser's `Node`: each visit takes the construct's type, so a shape it cannot hold is not representable and no visit checks a shape again or defers (`Unformatted::Deferred`). It replaces the `Node` visitor's procedures for these constructs, hands what it does not visit yet to the `Node` visitor by its token span, and reads an expression through the parser's projection into `Node` until task 168b, so it runs on every fixture and the dev corpus from its first commit. The parser exposes the types it reads since task 167k (docs/design.md §7.1); a type it needs that is not exposed yet is exposed in a parser task first.

Fields, methods, constructors, compact constructors, initializers and enum constants (visitMethod, visitVariables for fields, the formal parameters and their dimensions); their bodies' statements go to the `Node` visitor until task 168a4.

The cases the first parser's visitor tasks held, oracle against it, with their fixtures where they have one:
- annotated varargs: `void f(a` then `@A` then `... x) {}` joins to `void f(a @A ... x) {}` (157c, no fixture yet); a lambda's `(String @A` then `... xs) -> {}` (157ca; lambda-annotated-varargs-parameter-*)
- annotated dimensions as maybeAddDims writes them: lambda-var-annotated-trailing-dimension-parameter-after-newline, and a field, a local and a parameter with an annotated dimension before and after the name (157i, no fixture yet)
- annotations after type parameters (annosAfterParams): `<T>` then `@Q int m()`, annotated-generic-void-method-after-newline, and `<T>` then `@Q B() {}` in `class Ma` (`expected token: 'Q'; generated ( instead`) (157j); at top level, the same three forms (`<T> @Q B() {}` in an implicit class, `<T> @A void f() {}` and `<T> @A int f() {}`) are task 168aa's, as the parser rejects them until it reads them
- a varargs parameter whose type holds a creator with annotations after its brackets (task 166d, checked on the oracle): javac's formalParameter takes the pushed-back annotations as varargs annotations, so its parser accepts `void f(String @A(x = new int[] @B {}) ... y)` and `void f(List<@A(new int[] @B {}) String> ... y)`, and GJF's token check rejects both (`expected token: '@'; generated { instead`), as javac's tree moves or drops those annotations; jeer's parser refuses them (`illegal start of type` at the annotations) until this visitor reports GJF's token check, when the parser accepts them as javac does; reject-varargs-annotation-creator-pushback and reject-varargs-type-argument-annotated-creator

## Done when
- Oracle fixtures for the cases above with no fixture yet are added in a fixtures task first, and the fixtures above pass with their skip markers deleted, each rejected one (GJF's token check at its last sync) with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every member is visited from the typed tree, with no deferral
- Every fixture and the dev corpus pass
