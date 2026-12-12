# Display a located rejection

Bounded context: `pipeline` (`src/pipeline.rs`). After task 168b8h1, which converts a parse error into a rejection.

The cst-roundtrip profile builds its rejection from `ParseError`'s fields; it converts with `Rejection::from` instead. `Located`'s fields are read outside the pipeline, and task 168b8h5 changes them: the cli prints its line and column (`src/cli.rs`), and gjf unpacks it back into a `Rejection` at its line and column (`gjf::step` and `format`'s `in_cleaned` in `src/gjf.rs`). The pipeline gives them what to read instead: `Located` gets `Display`, printing `line:column: message`, the form the cli prints now, and `impl From<Located> for Rejection` places a located rejection at its line and column. Trait impls wait for their callers (tasks 168b8h3 and 168b8h4) without a dead-code warning.

## Done when
- The cst-roundtrip profile reads no field of `ParseError`
- `Located`'s `Display` prints `line:column: message`, and `Rejection::from(located)` gives `Position::LineColumn` with its message, each guarded by a small test
- Every fixture and the dev corpus pass
