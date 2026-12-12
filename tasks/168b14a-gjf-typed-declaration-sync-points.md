# Sync declarations and statements at their own first token

Bounded context: `gjf` (`src/gjf/visitor/declarations.rs`).

`Visitor::sync` (`src/gjf/visitor.rs`) takes a construct's `Node`, checks its kind against the list of kinds GJF syncs at, and adds `Op::Sync` at the node's first token. The typed visits in `declarations.rs` (type declarations, members, fields, parameters, statements, blocks, catch clauses, switch groups and rules, local variables) call it with the node they walk beside their type, and `typed_formals` calls `sync_start` on a parameter's elements.

## Done when
- Every sync in `declarations.rs` adds `Op::Sync` at the first token read from the construct's type, only for the constructs whose node kind is in `sync`'s list, and none of them calls `sync` or `sync_start`
- A construct whose first token depends on its shape (modifiers or annotations present or not, an empty modifier list) is pinned by a white-box test over its shapes
- Every fixture and the dev corpus pass
