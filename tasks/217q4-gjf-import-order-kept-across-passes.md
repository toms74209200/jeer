# Keep the import order of a parsed text across passes

Bounded context: `gjf` (`src/gjf.rs`).

When a pass changes the layout, `pass` parses its output and `order_imports` walks that tree for the unused imports and orders the rest. If that leaves the text as it is, `step` keeps the parse, and the next pass, which finds the layout settled, calls `order_imports` on the very same parsed text again: the same walk, the same parses of the javadoc references, the same result.

Measured at a642e34e on the p90 file of `scripts/benchmark.sh` (Files.java, 33734 bytes, 74.2M instructions cold): the walk of the second pass is 5.0M, its 129 parses of javadoc references 2.0M, the import order 0.3M, 7.3M in all (9.8%).

A prototype that marks the kept parse as ordered and skips `order_imports` for it gives the same output for all 5717 files of the dev corpus:

| | master | prototype |
|---|---|---|
| cold, Files.java | 73.44M | 66.42M |
| hook, Files.java | 110.75M | 103.64M |
| cold sample, instructions | 2793.0M | 2769.6M (0.992x) |
| cold p90 | 73.47M | 66.60M |
| cold wall, Files.java, median of 40 | 16.5 ms | 15.1 ms |

A file whose imports change in the first pass gains nothing (ModuleDescriptor.java: 225.02M to 224.82M), since its second pass reads another text.

- That the imports of a parsed text are in order is a fact the first pass has established: it is carried in the type of the kept parse (a sum type), not in a flag beside it

## Done when
- A pass over a parsed text whose imports the pass before has ordered does not walk it for unused imports again
- `scripts/benchmark.sh` shows the cold p90 at 0.92x of its merge-base or less (0.906x measured alone, 0.908x on top of task 217q3's prototype)
- The dev corpus still matches every file
