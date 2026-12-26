# Parse nested annotations pushed back from a creator in near-linear time

Bounded context: `parser`.

The argument of an annotation can hold a class body, and that body can hold the next annotation at the same place. Where a grammar reads the annotation more than once from the same token, every level multiplies the time. `javac` parses such a file with 500 levels in 2 to 16 ms.

## Measured

At 18e81d306, a release build with the profile `cst-roundtrip`, least of three runs, limited to 1.5 GB of memory and 12 s. `#` is `@X`, or `@X(new A() { member })` with the member of the row again. Times in ms by the number of levels; an empty cell was not measured, because the row before it took over 1.5 s.

| place | member | 8 | 12 | 16 | factor per level |
| --- | --- | --- | --- | --- | --- |
| annotation after the brackets of a creator in a parameter type | `void f(B<@Y(new int[] # {}) C> ... a) {}` | 5.7 | 54 | 823 | 2 |

## Cause

`brackets` in `src/parser/creators.rs` reads the annotations that no `[` follows and keeps only their position (`pushed` of `Scan`). `varargs` in `src/parser/declarations.rs` reads them again from that position with `Pushing(ANNOTATIONS)` when an ellipsis follows the type.

`javac` keeps the annotations it read in `typeAnnotationsPushedBack` and `formalParameter` of `JavacParser` (JDK 25) takes them from there. `BracketsOpt` in `src/parser/types.rs` already hands the annotations it read to the ellipsis as `Unbracketed`.

## Done when
- Each row of the table takes at most 1.25 times the instructions per byte at 2000 levels over 500
- `scripts/check-parse-scaling.sh` has a shape with nested annotations pushed back from a creator
- Every source gives the output or the message it gives now
- The dev corpus still matches every file, and every fixture passes
