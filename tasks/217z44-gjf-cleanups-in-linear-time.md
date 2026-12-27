# Collect the deletions of the cleanups in linear time

Bounded context: `gjf` (`merge` and `semicolon_range` in `src/gjf/cleanups.rs`).

`ast_cleanups` adds its deletions one by one. `merge` sorts all of them again for each one and copies the merged list once for each of its entries, so the time grows with the third power of their number. `semicolon_range` looks through all of them as well.

Measured with a release build at the head of 217z41, with the profile gjf on a class of n fields. A field is followed by a redundant `;`, or has the annotation `@B()`:

| deletions | 1,000 | 2,000 | 4,000 | 8,000 |
| --- | --- | --- | --- | --- |
| redundant `;` | 0.13 s | 0.83 s | 6.0 s | 49 s |
| `@B()` | 0.13 s | 0.83 s | 6.0 s | 46 s |

Generated files have such numbers. The parentheses of a lambda parameter, as in `(a) -> a`, are deletions as well.

`CleanupScanner` (GJF 2.0.0) keeps its deletions in a `TreeRangeSet`, which joins ranges that touch and finds the ranges around a position without looking at the others. The order of the deletions matters: `semicolon_range` asks what was deleted before it. Keep the result, not the way to it.

Note that `cleanups` also scans the comments or semicolons for each annotation; if that is not linear either, it belongs to this task.

## Done when
- Four times the deletions take about four times as long, for each kind of deletion and for a mix, up to 32,000. `scripts/check-parse-scaling.sh` or its like has a row for it if that check can hold one
- Generated sources with many deletions of every kind, next to each other and nested, give the same output as before
- Sources without a deletion are not formatted more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
