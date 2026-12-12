# Read a dot chain's start and its links' ends from their types

Bounded context: `gjf` (`src/gjf/visitor/selectors.rs`, `primaries.rs`, `expressions.rs`).

`Visitor::span` walks a `Node` to its first and last token. Dot chains read their bounds from it: `typed_selectors` (`selectors.rs`) reads a chain's start from the operand's node, each link's end from the node of the access it closes (`typed_links`) and a receiver's end from the receiver's node, `typed_class` and `typed_selected_type` (`primaries.rs`) read a type's start, and `qualified_name` (`expressions.rs`) reads a name's start. Each bound is a token the typed chain already holds: a link ends at its last index's close, its call's close or its name, a receiver at its head index's close, its call's close or its name, and a chain starts where `Base::start` or `Qualifying::start` says, or at a type's first annotation or name.

## Done when
- No dot chain, type or qualified name calls `span`: `span` serves only `actual_size` and the array cells (`node_cell`, `array_layout`)
- Each end read from a link or receiver of several shapes (indices, a call, a name) is pinned by a white-box test over its shapes, and each start that differs from the node's first token by an oracle fixture where the output changes
- Every fixture and the dev corpus pass
