# Read an annotated operand's method reference from its split

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`). After task 168b4g2, which carries the split.

Task 168b4g2 carries an annotated operand's annotations, method reference and qualifier in `Operand::Annotated`'s third field, beside the boxed operand. gjf still reads the boxed operand and finds the reference again, falling back on shapes the split cannot hold: `typed_operand` (`src/gjf/visitor/primaries.rs`) returns `Unformatted::Deferred` for an operand without its reference, `based` returns it for a cast, prefix, postfix or annotated operand and for a `Read::Referenced` name without its reference, reached from a selected qualifier, `operand_start` (`src/gjf/visitor/expressions.rs`) reads the qualifier's first token when there are no annotations, and `operand_kind` reads the kind from the boxed operand. Each fallback is guarded only by a white-box test that builds the shape by hand (`when_compilation_unit_with_an_annotated_operand_without_its_reference_then_returns_deferred` in `src/gjf.rs`).

## Done when
- gjf reads an annotated operand's annotations, qualifier, reference, start and kind from the split, with none of the fallbacks above, and the white-box test of those shapes goes
- gjf names `Operand::Annotated` only through patterns that keep compiling when the boxed operand and the annotations before it go (`Operand::Annotated(.., split)`), so task 168b4g4 breaks no gjf site
- Every fixture and the dev corpus pass

## Cannot pass on its own
Pending issue #442. Once gjf stops reading `Operand::Annotated`'s annotations (`Vec<Annotation>`) and boxed operand (`Box<Operand>`), no production code reads them, as the parser's own projection reads only the split, so clippy `-D warnings` fails with `dead_code` in `src/parser/operators.rs`. This task and task 168b4g4 cannot pass separately; neither is taken until #442 is answered. A gjf patch for this task, which passes the tests, fixtures and dev corpus apart from that lint, was kept from the attempt.
