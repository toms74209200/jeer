# Remove the first parser

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

`parse` reads everything through the combinators. Cut from task 167d, after tasks 167da to 167dc. These go:
- the bridges: `Legacy`, `bridged`, `Bridge`, `Bridged` and `Woven`
- `Parser`'s remaining procedures: `annotation_end` (read by the lookahead in `src/parser/case_labels.rs` and `src/parser/parens.rs`), `expect`, `expect_identifier` and `bump`
- the small tests that drive them; they run the grammars through `Parser::read` and project the result instead

The tree is projected into `Node` once, from the compilation unit.

## Done when
- `parse` reads the compilation unit through one grammar, and the bridges and procedures named above are gone
- Every fixture and the dev corpus pass, as before
