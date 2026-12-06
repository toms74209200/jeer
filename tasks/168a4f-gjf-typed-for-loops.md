# Format for statements from the typed tree

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

GJF's JavaInputAstVisitor ported over the new parser's types (tasks 161 to 167) instead of the first parser's `Node`: each visit takes the construct's type, so a shape it cannot hold is not representable and no visit checks a shape again or defers (`Unformatted::Deferred`). It replaces the `Node` visitor's procedures for these constructs, hands what it does not visit yet to the `Node` visitor by its token span, and reads an expression through the parser's projection into `Node` until task 168b, so it runs on every fixture and the dev corpus from its first commit. The parser exposes the types it reads since task 167k (docs/design.md §7.1); a type it needs that is not exposed yet is exposed in a parser task first.

For and enhanced for statements (visitForLoop, visitEnhancedForLoop), their headers, init, update and bodies; the expressions go to the `Node` visitor until task 168b. If, while and do statements are visited from the typed tree since task 168a4b.

## Done when
- Every for and enhanced for statement is visited from the typed tree, with no deferral
- Every fixture and the dev corpus pass
