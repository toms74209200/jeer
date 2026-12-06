# Format try statements from the typed tree

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

GJF's JavaInputAstVisitor ported over the new parser's types (tasks 161 to 167) instead of the first parser's `Node`: each visit takes the construct's type, so a shape it cannot hold is not representable and no visit checks a shape again or defers (`Unformatted::Deferred`). It replaces the `Node` visitor's procedures for these constructs, hands what it does not visit yet to the `Node` visitor by its token span, and reads an expression through the parser's projection into `Node` until task 168b, so it runs on every fixture and the dev corpus from its first commit. The parser exposes the types it reads since task 167k (docs/design.md §7.1); a type it needs that is not exposed yet is exposed in a parser task first.

Try statements with their resources, catches and finally (visitTry, visitCatch).

The cases the first parser's visitor tasks held, oracle against it, with their fixtures where they have one:
- a try resource's declarator dimensions: `try (A` then `x[] = null) {}` joins to one line (157k, no fixture yet)
- a catch parameter's declarator dimensions (task 165b's parser reads them, as javac's variableDeclaratorId does): `try {} catch (E e[]) {}` breaks its blocks as GJF does, where the visitor, finding a dimension after the name, leaves the statement as written; try-catch-array-parameter

## Done when
- Oracle fixtures for the cases above with no fixture yet are added in a fixtures task first, and the fixtures above pass with their skip markers deleted, each rejected one (GJF's token check at its last sync) with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every try statement is visited from the typed tree, with no deferral
- Every fixture and the dev corpus pass
