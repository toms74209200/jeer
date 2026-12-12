# Build gjf's token input from the unit's tokens

Bounded context: `gjf` (`src/gjf.rs`). After task 168b14h.

`format_cleaned` builds its token input from `Node::from(unit).tokens()`.

## Done when
- `format_cleaned` builds the input from the tokens `Unit` gives (task 168b14h), and reads `Node::from(unit)` only for the tree the visitor walks
- Every fixture and the dev corpus pass
