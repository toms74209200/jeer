# Keep annotation array element values and record component types typed

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

After task 167m, two typed constructs still hold projected pieces: `ElementValue::Array`'s `values: Vec<Piece>` holds its nested element values and commas as projected trees (`src/parser/modifiers.rs`), and a record `Component`'s `ty: Piece` holds its type projected (`src/parser/type_declarations.rs`). The gjf visitor over the typed tree (tasks 168a3e and 168b) needs them typed. This task keeps the nested `ElementValue`s with their commas and the component's `TypeOrVoid` in those fields, and projects them into `Tree` where `From<&Unit> for Node` projects the whole tree. Found by the review of task 167m.

## Done when
- `ElementValue::Array` and `Component` hold no projected `Piece` or `Tree`, and the parser's small tests read the same trees
- Every fixture and the dev corpus pass
