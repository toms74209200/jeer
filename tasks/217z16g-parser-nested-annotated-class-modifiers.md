# Parse nested annotations of a class in near-linear time

Bounded context: `parser`.

The argument of an annotation can hold a class body, and that body can hold the next annotation at the same place. Where a grammar reads the annotation more than once from the same token, every level multiplies the time. `javac` parses such a file with 500 levels in 2 to 16 ms.

## Measured

At 18e81d306, a release build with the profile `cst-roundtrip`, least of three runs, limited to 1.5 GB of memory and 12 s. `#` is `@X`, or `@X(new A() { member })` with the member of the row again. Times in ms by the number of levels; an empty cell was not measured, because the row before it took over 1.5 s.

| place | member | 8 | 12 | 16 | factor per level |
| --- | --- | --- | --- | --- | --- |
| member class | `# class B {}` | 3.5 | 23 | 319 | 2 |
| local class | `void f() { # class B {} }` | 35 | 2684 |  | 3 |
| local record | `void f() { # record B() {} }` | 36 | 2725 |  | 3 |

## Cause

`MemberGrammar` in `src/parser/declarations.rs` and `LocalStatement` with `class` in `src/parser/blocks.rs` read the modifiers to find a class, and `TypeDeclarationGrammar` reads them again.

`javac` passes the modifiers it read to the class: `classOrInterfaceOrRecordBodyDeclaration` and `blockStatement` of `JavacParser` (JDK 25) call `classOrRecordOrInterfaceOrEnumDeclaration(mods, dc)`.

## Done when
- Each row of the table takes at most 1.25 times the instructions per byte at 2000 levels over 500
- `scripts/check-parse-scaling.sh` has a shape with nested annotations of a member class and of a local class
- Every source gives the output or the message it gives now
- The dev corpus still matches every file, and every fixture passes
