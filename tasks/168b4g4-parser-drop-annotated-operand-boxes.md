# Remove the boxed operand of an annotated operand

Bounded context: `parser` (`src/parser/`). After task 168b4g3, the last reader of the boxed operand.

Task 168b4g2 carries an annotated operand's split beside its annotations and boxed operand, the old form, which gjf stops reading in task 168b4g3. This task removes the old form: `Operand::Annotated` holds only the split, and `Monkeys` (`src/parser/annotated.rs`) builds no boxed operand. Task 168b4g3 leaves gjf binding the variant only through `Operand::Annotated(.., split)`, so the removal breaks no gjf site; `cargo check` on a scratch copy of the removal is run again before this task is taken, and any gjf site it breaks becomes a gjf task sorted before it.

## Done when
- `Operand::Annotated` holds only the split, and no gjf file changes
- Every fixture and the dev corpus pass

## Cannot pass on its own
Pending issue #442. Once gjf stops reading `Operand::Annotated`'s annotations (`Vec<Annotation>`) and boxed operand (`Box<Operand>`), no production code reads them, as the parser's own projection reads only the split, so clippy `-D warnings` fails with `dead_code` in `src/parser/operators.rs`. This task and task 168b4g3 cannot pass separately; neither is taken until #442 is answered.
