# Parse nested annotations of a type segment in near-linear time

Bounded context: `parser`.

The argument of an annotation can hold a class body, and that body can hold the next annotation at the same place. Where a grammar reads the annotation more than once from the same token, every level multiplies the time. `javac` parses such a file with 500 levels in 2 to 16 ms.

## Measured

At 18e81d306, a release build with the profile `cst-roundtrip`, least of three runs, limited to 1.5 GB of memory and 12 s. `#` is `@X`, or `@X(new A() { member })` with the member of the row again. Times in ms by the number of levels; an empty cell was not measured, because the row before it took over 1.5 s.

| place | member | 8 | 12 | 16 | factor per level |
| --- | --- | --- | --- | --- | --- |
| segment of a field type | `A.# B a;` | 3.6 | 25 | 354 | 2 |
| segment of a parameter type | `void f(A.# B a) {}` | 4.2 | 32 | 454 | 2 |
| segment of a record component type | `record B(A.# B a) {}` | 4.1 | 32 | 482 | 2 |
| segment of an extended class | `class B extends A.# C {}` | 3.9 | 29 | 417 | 2 |
| segment of a thrown type | `void f() throws B.# C {}` | 3.6 | 25 | 360 | 2 |
| segment of a cast | `Object o = (A.# B) b;` | 4.7 | 41 | 606 | 2 |
| segment of a lambda parameter | `Object o = (A.# B a) -> 1;` | 5.5 | 48 | 726 | 2 |
| segment of an `instanceof` | `Object o = a instanceof A.# B;` | 5.0 | 41 | 609 | 2 |
| segment of a type argument | `B<A.# C> a;` | 4.3 | 36 | 520 | 2 |

## Cause

`class_type!` in `src/parser/types.rs` looks ahead with `Peek(Ahead(Seq(DOT, ANNOTATIONS), MEMBER_START))` and then reads the segment, so the annotations of every segment are read twice.

`javac` reads the annotations after the `.` once and then takes the identifier (`term3` of `JavacParser`, JDK 25).

## Done when
- Each row of the table takes at most 1.25 times the instructions per byte at 2000 levels over 500
- `scripts/check-parse-scaling.sh` has a shape with nested annotated segments of a type
- Every source gives the output or the message it gives now
- The dev corpus still matches every file, and every fixture passes
