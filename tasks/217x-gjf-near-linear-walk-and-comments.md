# Format long conditions, `else if` chains, imports and line comments in near-linear time

Bounded context: `gjf` (`src/gjf/walk.rs`, `src/gjf/imports.rs`, `src/gjf/comments.rs`, `src/gjf/visitor/declarations.rs`).

Six shapes that `scripts/benchmark.sh` does not have take more than 1.25 times the instructions per byte (input and output) when the input grows four times. Measured at b858dfe1:

| shape | n | instructions per byte | time | grows |
|---|---|---|---|---|
| one line comment `// word word ...` | 20000 to 80000 words | 3.94x | 0.260 s to 4.044 s | rewriting the comment, inlined into `format_cleaned` |
| `a && b \|\| a && b ...` | 2000 to 8000 | 2.60x | 0.071 s to 0.544 s | the `concat` calls of `walk` for `unused_imports::Used` |
| `if ... else if ...` | 1000 to 4000 | 2.52x | 0.074 s to 0.534 s | the same `concat` calls, and `Visitor::typed_clauses` (2.4%) |
| `+` chain of long identifiers | 1000 to 4000 | 2.08x | 0.015 s to 0.094 s | the same `concat` calls |
| `a instanceof B && ...` | 1000 to 4000 | 2.04x | 0.031 s to 0.188 s | the same `concat` calls |
| static imports | 2000 to 8000 | 1.87x | 0.097 s to 0.707 s | `imports::ordered`, and the same `concat` calls |

- `Walk::walk` returns a new `Vec` at each level, so a name found at the bottom of a deep tree is copied once for each level above it.
- `typed_clauses` puts one element in front of the later ones by collecting a new `Vec` at each step.

## Done when
- Each of the six shapes takes at most 1.25 times the instructions per byte at the larger n
- `scripts/benchmark.sh` has the six shapes among its growing inputs
- The dev corpus still matches every file
