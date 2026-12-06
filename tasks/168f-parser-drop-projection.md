# Remove the projection into Node

Bounded context: `parser` (`src/parser.rs`, `src/parser/`). Depends on tasks 168a to 168e.

Once no context outside the parser reads `Node` (task 168e), `From<&Unit> for Node`, the per-construct projection and `parser::syntax` are left only for the parser's own tests. This task removes them, and the parser's tests read the typed tree instead.

## Done when
- `From<&Unit> for Node`, the projection and `parser::syntax` are removed, and the parser's tests assert on the typed tree
- Every fixture and the dev corpus pass
