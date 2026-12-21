# Format an annotated operand's method reference from its split

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`). After task 168b4g2, which carries the split.

Task 168b4g2 carries an annotated operand's annotations, method reference and qualifier in `Operand::Annotated`'s third field, beside the old form: the annotations (`Vec<Annotation>`) and the boxed operand. `typed_operand` (`src/gjf/visitor/primaries.rs`) still formats an annotated operand from the boxed operand: it runs `based` on it and finds the reference again, returning `Unformatted::Deferred` for an operand without its reference, and `based` returns it for a cast, prefix, postfix or annotated operand and for a `Read::Referenced` name without its reference.

This task has `typed_operand` read the annotations, the qualifier and the reference from the split, every qualifier included: the names of a referenced operand, `super`, a qualified `super` (with its dot) and a selected operand (a class literal with its literal among them), with none of the fallbacks above. `operand_start` and `operand_kind` (`src/gjf/visitor/expressions.rs`) still read the old form; task 168b4g3c moves them. So the old form keeps a reader in gjf, and the split's dot of a qualified `super` and literal of a class literal, which only the CST projection reads today, gain one in gjf before task 168b4g3b moves the projection off the split.

## Done when
- `typed_operand` formats an annotated operand from the split alone, with none of the fallbacks above, and the cases of `when_compilation_unit_with_an_annotated_operand_without_its_reference_then_returns_deferred` (`src/gjf.rs`) whose fallback goes go with it
- gjf reads the split's `dot` of a qualified `super` and `literal` of a class literal, each covered by a test that fails when the read is removed, so task 168b4g3b leaves no split field unread
- Every fixture and the dev corpus pass
