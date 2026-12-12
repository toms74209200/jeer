# Find long string literals for reflow from the typed tree

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/reflow.rs`). After task 168c2.

`reflow_strings` projects the unit into `Node`, strips its trivia (`significant`) and hands it to `reflow::wrap`, which finds string literals running past the column limit, skips a literal that is the receiver of a call or field access, and joins it with its neighbours in the enclosing chain of `+` operations, matching them by pointer identity. On the typed tree the literals are read from the operands that hold them, and the `+` chain from the binary operations that contain it, so neither the projection nor pointer identity is needed.

## Done when
- `reflow::wrap` takes the typed tree; `significant` is removed and gjf calls `Node::from` nowhere
- Each new function that finds a literal, a receiver or a `+` chain is pinned by a white-box test over its shapes
- Every gjf-reflow and gjf fixture and the dev corpus pass
