# Format if, while, do and for statements from the typed tree

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

GJF's JavaInputAstVisitor ported over the new parser's types (tasks 161 to 167) instead of the first parser's `Node`: each visit takes the construct's type, so a shape it cannot hold is not representable and no visit checks a shape again or defers (`Unformatted::Deferred`). It replaces the `Node` visitor's procedures for these constructs, hands what it does not visit yet to the `Node` visitor by its token span, and reads an expression through the parser's projection into `Node` until task 168b, so it runs on every fixture and the dev corpus from its first commit. The parser exposes the types it reads since task 167k (docs/design.md §7.1); a type it needs that is not exposed yet is exposed in a parser task first.

If, while, do, for and enhanced for statements (visitIf, visitWhileLoop, visitDoWhileLoop, visitForLoop, visitEnhancedForLoop), their headers and bodies; the conditions go to the `Node` visitor until task 168b.

## Done when
- Every if, while, do, for and enhanced for statement is visited from the typed tree, with no deferral
- Every fixture and the dev corpus pass
