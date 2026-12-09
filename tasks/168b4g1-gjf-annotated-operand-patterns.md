# Read annotated operands through patterns that survive a third field

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`). Needed by task 168b4g2.

Task 168b4g2 carries an annotated operand's method reference in `Operand::Annotated` (`src/parser/operators.rs`) as a third field beside the boxed operand gjf reads, `Operand::Annotated(Vec<Annotation>, Box<Operand>, Box<AnnotatedReference>)`, so that the parser's change compiles without an edit to gjf (docs/development.md §8.7). `cargo check` on a scratch copy of that type change breaks these gjf sites, each naming the variant's two fields:
- `operand_start`'s `Operand::Annotated(annotations, operand)` arm (`src/gjf/visitor/expressions.rs`)
- `operand_kind`'s `Operand::Annotated(_, operand)` arm (`src/gjf/visitor/expressions.rs`)
- `typed_operand`'s `Operand::Annotated(annotations, operand)` arm (`src/gjf/visitor/primaries.rs`)
- the white-box test `when_compilation_unit_with_an_annotated_operand_without_its_reference_then_returns_deferred` (`src/gjf.rs`), which builds `Operand::Annotated(Vec::new(), Box::new(..))` for its nested case and binds `Operand::Annotated(_, operand)` to reach the operand it changes

## Done when
- gjf names `Operand::Annotated` only through patterns that keep compiling with a third field (`Operand::Annotated(annotations, operand, ..)`), and the white-box test builds its nested annotated operand without naming the variant's fields (from a clone of the parsed annotated operand whose annotations it then empties through `if let Operand::Annotated(annotations, ..) = &mut nested { annotations.clear() }`, so the nested case keeps the empty annotation list it has today), with no change of behaviour; `cargo check` on a scratch copy of task 168b4g2's type change breaks no gjf site
- Every fixture and the dev corpus pass
