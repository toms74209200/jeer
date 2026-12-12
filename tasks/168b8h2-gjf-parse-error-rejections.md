# Read parse errors through their rejection in gjf

Bounded context: `gjf` (`src/gjf.rs`). After task 168b8h1, which converts a parse error into a rejection.

`gjf::step` builds `Rejection { position: Position::Offset(e.offset), message: e.message }` from a parse error, and `format` passes a reparse error's offset and message to `in_cleaned`. Both convert with `Rejection::from` instead, so gjf reads no field of `ParseError` and task 168b8h6 can change its shape without a gjf edit.

## Done when
- No gjf production code reads `ParseError`'s fields; both sites use `Rejection::from`
- Every fixture and the dev corpus pass
