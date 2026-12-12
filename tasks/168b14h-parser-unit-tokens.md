# Give a unit's tokens without the projection

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

gjf builds its token input from `Node::from(unit).tokens()`: every token of the file in order, trivia included, with a split `>>` or `>>>` as the `>` tokens the typed tree reads. `Unit` gives no other way to them, as its scanned tokens are private.

## Done when
- `Unit` gives its tokens in order, trivia and split tokens included, without building a `Node`, and a property test finds them equal to `Node::from(unit).tokens()` over generated inputs that hold nested type arguments
- Every fixture and the dev corpus pass
