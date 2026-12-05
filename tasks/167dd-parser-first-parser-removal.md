# Remove the first parser

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

`parse` reads everything through the combinators. Cut from task 167d, after tasks 167da to 167dc, which removed the bridges (`Legacy`, `bridged`, `Bridge`, `Bridged`, `Woven`) and the procedures only they called (`expect`, `expect_identifier`, `bump`). These go:
- `Parser`'s remaining procedure `annotation_end`, read by the lookahead in `src/parser/case_labels.rs` and `src/parser/parens.rs`
- the small tests that drive it; they run the grammars through `Parser::read` and project the result instead

The tree is projected into `Node` once, from the compilation unit.

## Done when
- `parse` reads the compilation unit through one grammar, and `annotation_end` is gone
- Every fixture and the dev corpus pass, as before
