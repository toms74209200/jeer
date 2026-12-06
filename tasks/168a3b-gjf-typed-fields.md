# Format fields from the typed tree

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

GJF's JavaInputAstVisitor ported over the new parser's types (tasks 161 to 167) instead of the first parser's `Node`: each visit takes the construct's type, so a shape it cannot hold is not representable and no visit checks a shape again or defers (`Unformatted::Deferred`). It replaces the `Node` visitor's procedures for these constructs, hands what it does not visit yet to the `Node` visitor by its token span, and reads an expression through the parser's projection into `Node` until task 168b, so it runs on every fixture and the dev corpus from its first commit. The parser exposes the types it reads since task 167k (docs/design.md §7.1); a type it needs that is not exposed yet is exposed in a parser task first.

Fields (visitVariables for a field: the modifiers' annotations, the type, the declarators, their dimensions and initializers); the initializers go to the `Node` visitor until task 168b.

The cases the first parser's visitor tasks held, oracle against it, with their fixtures where they have one:
- annotated dimensions as maybeAddDims writes them on a field, before and after the name (157i, no fixture yet): `class A { int @B [] x; }`, which the `Node` visitor defers

## Done when
- Oracle fixtures for the cases above with no fixture yet are added in a fixtures task first, and the fixtures above pass with their skip markers deleted, each rejected one (GJF's token check at its last sync) with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every field is visited from the typed tree, with no deferral
- Every fixture and the dev corpus pass
