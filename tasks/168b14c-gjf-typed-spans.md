# Read spans and sizes from a construct's own tokens

Bounded context: `gjf` (`src/gjf/visitor.rs`, `src/gjf/visitor/`).

`Visitor::span` walks a `Node` to its first and last token, and `actual_size` measures that span with its comments. Dot chains (`typed_selectors`, `typed_class`, `typed_selected_type` in `selectors.rs` and `primaries.rs`) read a chain's start and a receiver's end from it, `qualified_name` reads a name's start, and `short_items` sizes the argument and operand nodes it is given (`arguments` in `expressions.rs`, binary operands in `operators.rs`).

## Done when
- Starts, ends and sizes come from the typed construct's first and last tokens, and `span` and `actual_size` take token offsets, not a `Node`
- `short_items` takes the typed items it sizes
- Each start or end read from a construct of several shapes is pinned by a white-box test over its shapes, or by an oracle fixture where the shape changes the output
- Every fixture and the dev corpus pass
