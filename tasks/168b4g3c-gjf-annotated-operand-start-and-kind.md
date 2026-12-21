# Read an annotated operand's start and kind from its split

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`). After task 168b4g3b.

After task 168b4g3a, `operand_start` (`src/gjf/visitor/expressions.rs`) still reads an annotated operand's first annotation from the old form and the boxed operand's first token when there are none, and `operand_kind` reads the kind from the boxed operand. Since task 168b4g3b the CST projection reads the old form, so gjf can stop reading it without leaving it unread: on a scratch copy at 55f5d5d with the projection moved, removing gjf's reads of the annotations and the boxed operand reported no `dead_code` in `src/parser/operators.rs`.

## Done when
- `operand_start` and `operand_kind` read an annotated operand from the split, with no fallback on the boxed operand, and `when_compilation_unit_with_an_annotated_operand_without_its_reference_then_returns_deferred` (`src/gjf.rs`) goes
- gjf names `Operand::Annotated` only through patterns that keep compiling when the boxed operand and the annotations before it go (`Operand::Annotated(.., split)`), so task 168b4g4 breaks no gjf site
- Every fixture and the dev corpus pass
