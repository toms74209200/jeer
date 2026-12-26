# Parse nested annotations of a local type in near-linear time

Bounded context: `parser`. Depends on task 217z16b.

The argument of an annotation can hold a class body, and that body can hold the next annotation at the same place. Where a grammar reads the annotation more than once from the same token, every level multiplies the time. `javac` parses such a file with 500 levels in 2 to 16 ms.

## Measured

At 18e81d306, a release build with the profile `cst-roundtrip`, least of three runs, limited to 1.5 GB of memory and 12 s. `#` is `@X`, or `@X(new A() { member })` with the member of the row again. Times in ms by the number of levels; an empty cell was not measured, because the row before it took over 1.5 s.

| place | member | 8 | 12 | 16 | factor per level |
| --- | --- | --- | --- | --- | --- |
| dimension of a local type | `void f() { int # [] a; }` | 4.0 | 31 | 448 | 2 |
| dimension of a class as a local type | `void f() { B # [] a; }` | 41 | 3106 |  | 3 |
| second dimension of a class as a local type | `void f() { B[] # [] a; }` | 4.2 | 35 | 524 | 2 |
| dimension of a class in a `for` | `void f() { for (B # [] a; ; ) {} }` | 46 | 3514 |  | 3 |
| type argument of a local type | `void f() { B<# C> a; }` | 5.4 | 50 | 767 | 2 |
| segment of a local type | `void f() { A.# B a; }` | 40 | 3037 |  | 3 |

## Cause

`Classify` in `src/parser/blocks.rs` reads a type to decide what a statement is, and `LocalStatement` and `ForInitGrammar` read it again with `TYPE`. For a class it also looks ahead with `Peek(Ahead(ANNOTATIONS, ..))`.

`javac` decides from the tokens it has read: `blockStatement` of `JavacParser` (JDK 25) reads a term once and then sees whether a declarator follows.

The segment of a local type is also read twice by `class_type!`, which is why this task comes after the one of the type segments.

## Done when
- Each row of the table takes at most 1.25 times the instructions per byte at 2000 levels over 500
- `scripts/check-parse-scaling.sh` has a shape with nested annotated dimensions of a local type
- Every source gives the output or the message it gives now
- The dev corpus still matches every file, and every fixture passes
