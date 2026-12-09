# Open an array initializer's rows that start with an array creation at zero

Bounded context: `gjf` (`src/gjf/`).

GJF's visitArrayInitializer opens each row of a tabular array initializer with `ZERO` when the row's first item is a `NEW_ARRAY`, which is both a bare `{...}` and a `new T[]` creation, and with `plusFour` otherwise. jeer's array_layout (`src/gjf/visitor/expressions.rs`) opens `ZERO` only for an `ArrayInitializer` or `ElementValueArray` node, not a `NewArray` node. A tabular array initializer whose rows start with `new int[] {1}` and are too long for one line, `Object[] g = {` then `new int[] {1}, h, i, j,` then `new int[] {2}, h, i, j,` then `};` with long names, is written by GJF with every item on its own line, where jeer fills each row and indents its continuation by four (checked on the oracle, found by task 168b4b-gjf-array-creation-row-length).

## Done when
- An oracle fixture of tabular array initializers whose rows start with array creations, with and without initializers, and wrap, is added in a fixtures commit first, and passes with its skip marker deleted
- Every fixture and the dev corpus pass
