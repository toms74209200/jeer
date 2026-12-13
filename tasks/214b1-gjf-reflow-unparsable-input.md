# Reject a reflow input that does not parse

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/reflow.rs`).

`reflow_strings` parses its own input, the gjf step's output after the import steps, and returns `Unformatted::Deferred` when that does not parse, so `settle` returns the step's input unchanged. GJF's Reflower parses the same text and throws a `FormatterException` with javac's diagnostics, located in that text. No dev corpus file reaches this deferral.

## Done when
- An oracle fixture of our own in `tests/fixtures/gjf-reflow` reaches the parse failure and jeer gives the oracle's error; if no input reaches it, a small test shows why and the deferral is removed as unreachable
- `reflow_strings` returns no `Unformatted::Deferred` for an input that does not parse
