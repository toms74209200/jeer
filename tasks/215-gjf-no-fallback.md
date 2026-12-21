# Never return the input unchanged from the gjf step

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`). Depends on tasks 168b4g3a, 168b4g3c, 213a3b, 214b1, 214b2 and 214b3.

`gjf::step` returns the input unchanged whenever formatting yields `Unformatted::Deferred` (`settle`, `src/gjf.rs`). After tasks 168b4g3a and 168b4g3c (annotated operand references in `src/gjf/visitor/primaries.rs` and `src/gjf/visitor/expressions.rs`), 213a3b (markdown comments) and 214b1 to 214b3 (string reflow), two sites remain, and neither is reached by an input jeer accepts: `token` (`src/gjf/visitor.rs`) for a trivia or end-of-file token kind, and `package` (`src/gjf/visitor/declarations.rs`) for a package modifier that is not an annotation, which the parser rejects (`public package a;` is rejected with `class, interface, annotation type, enum, record, method or field expected`).

## Done when
- `Unformatted::Deferred` is gone, and `settle` never returns the input
- The package annotations are read as the module declaration's are; if the trivia token kinds can only be ruled out by a type of another context, that narrowing becomes a task of its own sorted before this one
- Every fixture and the dev corpus pass
