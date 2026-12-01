# Run gjf's cleanups and string reflow on the typed tree

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

gjf's cleanups (semicolons, empty annotation arguments, a lambda's single parenthesized parameter) and its string reflow find what they change through offsets, pointer identity and `Node`; on the typed tree each reads the construct it changes. With every construct's type, no construct is left to defer.

## Done when
- Cleanups and reflow take the typed tree, and gjf calls the parser's projection into `Node` nowhere
- No input to `gjf::step` comes back unchanged because of a construct jeer does not handle; a small test runs every gjf fixture input and finds none deferred for a construct (deferrals of StringWrapper's first pass and of markdown javadoc stay outside this re-architecture)
- Every gjf and gjf-reflow fixture and the dev corpus pass
