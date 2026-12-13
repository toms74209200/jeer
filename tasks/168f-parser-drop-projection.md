# Remove the projection into Node

Bounded context: `parser` (`src/parser.rs`, `src/parser/`). Depends on tasks 168a to 168e.

Once no context outside the parser reads `Node` (task 168e), `From<&Unit> for Node`, the per-construct projection and `parser::syntax` are left only for the parser's own tests. This task removes them, and the parser's tests read the typed tree instead.

## Done when
- `From<&Unit> for Node`, the projection and `parser::syntax` are removed, and the parser's tests assert on the typed tree
- Every fixture and the dev corpus pass

## Cannot pass on its own
Removing `Node` breaks the pipeline's `cst-roundtrip` profile, its last reader, while task 168e alone leaves the projection without a production reader, which clippy `-D warnings` rejects as `dead_code` in the parser (see task 168e). The two cannot pass separately; this pair stays held under the ruling of #442, which rejected both a one-context exception and a transitional `dead_code` rule. Revisit when a single-context change removes the dependency. `gjf` also imports `parser::syntax::NodeKind` (`src/gjf/visitor/expressions.rs`), so removing `parser::syntax` here needs `NodeKind` kept or moved first.
