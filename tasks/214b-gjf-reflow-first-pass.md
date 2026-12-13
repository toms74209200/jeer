# Reflow the first pass on GJF's replacement ranges

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/reflow.rs`). Depends on task 214a.

GJF's StringWrapper formats only the replacement ranges of its first pass (`formatter.getFormatReplacements(input, ranges)`) and recomputes the replacements on the result. jeer has no range formatting, so `reflow_strings` returns `Unformatted::Deferred` when formatting the whole wrapped input changes it, and `settle` returns the input unchanged. It also defers when its own input, the gjf step's output, does not parse.

## Done when
- An oracle fixture of our own in `tests/fixtures/gjf-reflow` covers a first pass that changes a region outside the replacement ranges, and jeer gives the oracle's output; if no input reaches the deferral, a small test shows why and the deferral is removed as unreachable
- `reflow_strings` returns no `Unformatted::Deferred`: an unparsable input is a rejection or is shown unreachable by a small test
