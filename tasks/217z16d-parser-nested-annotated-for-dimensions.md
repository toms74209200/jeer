# Parse nested annotated dimensions of a variable of a for in near-linear time

Bounded context: `parser`.

The argument of an annotation can hold a class body, and that body can hold the next annotation at the same place. Where a grammar reads the annotation more than once from the same token, every level multiplies the time. `javac` parses such a file with 500 levels in 2 to 16 ms.

## Measured

At 18e81d306, a release build with the profile `cst-roundtrip`, least of three runs, limited to 1.5 GB of memory and 12 s. `#` is `@X`, or `@X(new A() { member })` with the member of the row again. Times in ms by the number of levels; an empty cell was not measured, because the row before it took over 1.5 s.

| place | member | 8 | 12 | 16 | factor per level |
| --- | --- | --- | --- | --- | --- |
| dimension in a `for` with `:` | `void f() { for (int a # [] : b) {} }` | 4.7 | 41 | 617 | 2 |
| dimension in a `for` with `;` | `void f() { for (int a # []; ; ) {} }` | 4.2 | 36 | 525 | 2 |

## Cause

`each` in `src/parser/blocks.rs` looks ahead over the dimensions for the `:` with `Peek(Ahead(LAX_IDENTIFIER, Ahead(DIMENSIONS, COLON)))`, and then the declarator reads them again, with a `:` or without one.

`javac` reads the declarators once and then looks at the token after them (`parseSimpleStatement` of `JavacParser`, JDK 25, at `FOR`).

## Done when
- Each row of the table takes at most 1.25 times the instructions per byte at 2000 levels over 500
- `scripts/check-parse-scaling.sh` has a shape with nested annotated dimensions of a variable of a `for`
- Every source gives the output or the message it gives now
- The dev corpus still matches every file, and every fixture passes
