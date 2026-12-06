# Format formal parameters from the typed tree

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

GJF's JavaInputAstVisitor ported over the new parser's types (tasks 161 to 167) instead of the first parser's `Node`: each visit takes the construct's type, so a shape it cannot hold is not representable and no visit checks a shape again or defers (`Unformatted::Deferred`). It replaces the `Node` visitor's procedures for these constructs, hands what it does not visit yet to the `Node` visitor by its token span, and reads an expression through the parser's projection into `Node` until task 168b, so it runs on every fixture and the dev corpus from its first commit. The parser exposes the types it reads since task 167k (docs/design.md §7.1); a type it needs that is not exposed yet is exposed in a parser task first.

Formal and receiver parameters, their varargs and dimensions (visitFormalParameter, the receiver parameter, maybeAddDims), for methods, constructors and record headers; the types and annotations inside them go to the `Node` visitor until task 168b.

The cases the first parser's visitor tasks held, oracle against it, with their fixtures where they have one:
- annotated varargs: `void f(a` then `@A` then `... x) {}` joins to `void f(a @A ... x) {}` (157c, no fixture yet); a lambda's `(String @A` then `... xs) -> {}` (157ca; lambda-annotated-varargs-parameter-*)
- annotated dimensions as maybeAddDims writes them on a parameter, before and after the name (157i, no fixture yet); a field's are task 168a3b's, a local's task 168a4's
- a varargs parameter whose type holds a creator with annotations after its brackets (task 166d, checked on the oracle): javac's formalParameter takes the pushed-back annotations as varargs annotations, so its parser accepts `void f(String @A(x = new int[] @B {}) ... y)` and `void f(List<@A(new int[] @B {}) String> ... y)`, and GJF's token check rejects both (`expected token: '@'; generated { instead`), as javac's tree moves or drops those annotations; jeer's parser refuses them (`illegal start of type` at the annotations) until this visitor reports GJF's token check, when the parser accepts them as javac does; reject-varargs-annotation-creator-pushback and reject-varargs-type-argument-annotated-creator
- a receiver parameter: `class A { void f(A this) {} }`, which the `Node` visitor defers

## Done when
- Oracle fixtures for the cases above with no fixture yet are added in a fixtures task first, and the fixtures above pass with their skip markers deleted, each rejected one (GJF's token check at its last sync) with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every formal and receiver parameter is visited from the typed tree, with no deferral
- Every fixture and the dev corpus pass
