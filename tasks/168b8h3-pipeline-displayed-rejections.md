# Display a located rejection

Bounded context: `pipeline` (`src/pipeline.rs`). After task 168b8h1, which converts a parse error into a rejection.

The cst-roundtrip profile builds its rejection from `ParseError`'s fields; it converts with `Rejection::from` instead. The cli prints a rejection by reading `Located`'s line and column, which task 168b8h5 changes; `Located` gets `Display`, printing `line:column: message`, the form the cli prints now, which task 168b8h4 reads. A trait impl waits for that caller without a dead-code warning.

## Done when
- The cst-roundtrip profile reads no field of `ParseError`
- `Located`'s `Display` prints `line:column: message`, guarded by a small test
- Every fixture and the dev corpus pass
