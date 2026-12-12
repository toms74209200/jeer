# Read parse errors and located rejections through the pipeline in gjf

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`). After tasks 168b8h1, which converts a parse error into a rejection, and 168b8h2, which converts a located rejection back into one.

gjf reads fields that tasks 168b8h5 and 168b8h6 change:
- `gjf::step` builds `Rejection { position: Position::Offset(e.offset), message: e.message }` from a parse error, and `format` passes a reparse error's offset and message to `in_cleaned`; both convert with `Rejection::from(error)` instead
- `gjf::step` unpacks `Located { line, column, message }` from the import steps and from reflow's rejection into `Position::LineColumn`, and `in_cleaned` unpacks it into `Unformatted::RejectedAt { line, column, message }`; these convert with `Rejection::from(located)` instead, and `Unformatted::RejectedAt` carries the converted rejection rather than its line and column

## Done when
- No gjf production code reads a field of `ParseError` or `Located`
- Every fixture and the dev corpus pass
