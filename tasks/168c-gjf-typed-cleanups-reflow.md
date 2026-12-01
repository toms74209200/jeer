# Run gjf's cleanups and string reflow on the typed tree, with no deferral

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

gjf's cleanups (semicolons, empty annotation arguments, a lambda's single parenthesized parameter) and its string reflow find what they change through offsets, pointer identity and `Node`; on the typed tree each reads the construct it changes. With every construct's type, nothing is left to defer (former task 159): a deferral on a later `pipeline::padded_cell` run, such as a markdown fence's info settling over runs, is decided where GJF decides it.

## Done when
- Cleanups and reflow take the typed tree, and gjf calls the parser's projection into `Node` nowhere
- `Unformatted::Deferred` is gone, and no input to `gjf::step` comes back unchanged because of a construct jeer does not handle; a small test runs every gjf fixture input and finds none deferred
- Every gjf and gjf-reflow fixture and the dev corpus pass
