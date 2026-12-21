# Project an annotated operand from its boxed operand

Bounded context: `parser` (`src/parser/`). After task 168b4g3a.

Task 168b4g2 moved the CST projection (`src/parser/projection.rs`) to the split of `Operand::Annotated` while gjf still read the old form, so once gjf moves to the split nothing reads the annotations and the boxed operand, and clippy fails with `dead_code` in `src/parser/operators.rs`. The old form has to keep a reader in the parser until gjf has moved, so the projection reads it again: the arm projects the boxed operand and puts the annotations on its first child, as it did before task 168b4g2, and the split's projection (`From<AnnotatedReference>` and `From<Qualifier>` for `Tree`) goes, since it would have no reader. Task 168b4g4 brings it back when it removes the old form.

Before task 168b4g3a, the split's dot of a qualified `super` and literal of a class literal are read only by the split's projection, so this task alone would leave them unread; on a scratch copy at 55f5d5d, moving the projection reported `dead_code` for those two fields and nothing else.

## Done when
- The projection reads an annotated operand from its annotations and boxed operand, and no split field is left unread
- Every fixture and the dev corpus pass
