# Convert a parse error into a pipeline rejection

Bounded context: `parser` (`src/parser.rs`). First of tasks 168b8h1 to 168b8h6, which report javac's crash on annotated referenced type tests at LINE_UNDEFINED.

`ParseError` (`src/parser.rs`) is `{ offset, message }`, and its readers outside the parser read both fields: `gjf::step` and `format`'s reparse (`src/gjf.rs`) and the cst-roundtrip profile (`src/pipeline.rs`). Task 168b8h6 turns `ParseError` into a sum type, which would break each of them in another context. This task gives the parser the one conversion they read instead: `impl From<ParseError> for pipeline::Rejection`, placing the error at its offset. A trait impl waits for its callers (tasks 168b8h2 and 168b8h3) without a dead-code warning.

## Done when
- `Rejection::from(error)` gives `Position::Offset(error.offset)` with the error's message, guarded by a small test over parse errors of the oracle-rejected fixtures
- No other production code changes
- Every fixture and the dev corpus pass
