# Remove the boxed operand of an annotated operand

Bounded context: `parser` (`src/parser/`). After task 168b4g3c, the last gjf reader of the boxed operand.

Since task 168b4g3b the CST projection is the only reader of an annotated operand's annotations and boxed operand, the old form. This task removes the old form: `Operand::Annotated` holds only the split, `Monkeys` (`src/parser/annotated.rs`) builds no boxed operand, and the projection reads the split again, with the `From<AnnotatedReference>` and `From<Qualifier>` impls for `Tree` that task 168b4g3b removed. Task 168b4g3c leaves gjf binding the variant only through `Operand::Annotated(.., split)`, so the removal breaks no gjf site; `cargo check` on a scratch copy of the removal is run again before this task is taken, and any gjf site it breaks becomes a gjf task sorted before it.

## Done when
- `Operand::Annotated` holds only the split, the projection reads it, and no gjf file changes
- Every fixture and the dev corpus pass
