# Remove the first parser

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

`parse` reads everything through the combinators. Cut from task 167, after tasks 167a to 167c. These go:
- the bridges from the combinators into the first parser's procedures: `Legacy`, `bridged`, `Bridge` and the `Woven` nodes they weave mid-read
- `Parser`'s procedures behind them: `expression`, `block`, `arguments`, `primary`, `select`, `term`, `annotation`, `modifiers_node`, `pattern_modifiers`, `annotation_end`, `expect`, `expect_identifier` and `bump`

The grammars read typed outputs in their place, projected into the `Node` tree once, from the compilation unit.

## Done when
- `parse` reads the compilation unit through one grammar, and the first parser's procedures named above are gone
- Every fixture and the dev corpus pass, as before
