# Count an array creation's initializers in an array initializer's rows

Bounded context: `gjf` (`src/gjf/`).

GJF's argumentsAreTabular takes a first row only when its rowLength is more than one, and rowLength counts an array creation (`NEW_ARRAY`) by its initializers, nested ones recursively, so `new int[] {}` counts none. An array initializer whose rows start with array creations with empty initializers, `Object[] a = {` then `new int[] {}, b,` then `new int[] {}, c,` then `};`, is not tabular for GJF, which writes `new int[] {}, b, new int[] {}, c,` on one line, where jeer counts each creation as one item and keeps the two rows (checked on the oracle, found by task 168b4-gjf-typed-dot-chains). A typed argument list counts them as GJF does (`row_length` in `src/gjf/visitor/expressions.rs`); an array initializer still reads its nodes (`node_cell`), which count a `NewArray` node as one.

## Done when
- An oracle fixture of array initializers whose rows start with array creations, with empty, filled and nested initializers, is added in a fixtures commit first, and passes with its skip marker deleted
- Every fixture and the dev corpus pass
