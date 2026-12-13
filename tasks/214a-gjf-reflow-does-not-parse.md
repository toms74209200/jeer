# Reject a reflow that would not parse as GJF does

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/reflow.rs`).

With `reflowLongStrings`, a field initialized with a literal longer than the line, joined with `+` to a text block, is rejected by the oracle at `LINE_UNDEFINED` with `google-java-format(com.google.googlejavaformat.java.FormatterException) error: Something has gone terribly wrong. We planned to make the below formatting change, but have aborted because it would produce code that does not parse (3:119: error: ';' expected). (...)`. jeer returns the file unchanged: `reflow_strings` (`src/gjf.rs`) returns `Unformatted::Deferred` when the wrapped text does not reparse, and `settle` turns that into the input.

## Done when
- An oracle fixture of our own in `tests/fixtures/gjf-reflow` covers the construct above, and jeer rejects it with the oracle's message at `LINE_UNDEFINED`
- `reflow_strings` returns no `Unformatted::Deferred` for wrapped text that does not reparse
