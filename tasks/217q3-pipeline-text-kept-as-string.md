# Keep a text without lone surrogates as a string through the pipeline

Bounded context: `pipeline` (`src/pipeline.rs`).

`Text` holds UTF-16 units. Every step decodes them to a `String` (`Lens::of`) and encodes its result again (`Lens::back`), and `converging` encodes the source and decodes the settled text. A pass of the `gjf` profile is two decodings and two encodings of the whole file, although the units only say more than the string when the text has a lone surrogate.

Measured at a642e34e on the p99 file of `scripts/benchmark.sh` (ModuleDescriptor.java, 102795 bytes, 226.0M instructions cold): 8.9M and 7.6M before the `gjf` step of the two passes, 3.9M after the last pass, 20.4M in all (9.0%). In the `--check` run of the hook it is 12.2M of 102.4M.

A prototype that keeps the `String` beside the units and never converts a text without a lone surrogate gives the same output for all 5717 files of the dev corpus:

| | master | prototype |
|---|---|---|
| cold sample, instructions | 2793.0M | 2572.3M (0.921x) |
| cold p50 / p90 / p99 | 6.80M / 73.47M / 224.70M | 6.10M / 65.90M / 211.58M |
| hook, Files.java (33734 bytes) | 110.75M | 99.27M |
| hook, ModuleDescriptor.java | 327.37M | 297.09M |
| cold wall, ModuleDescriptor.java, median of 40 | 47.1 ms | 45.3 ms |

- A text is either a string or units with a lone surrogate: a sum type, so that a text without one cannot be held as units
- `settle` orders the texts of a cycle by their UTF-16 units. That order differs from the order of UTF-8 bytes, so it stays a comparison of units, made only when a cycle is found

## Done when
- No step of a text without a lone surrogate converts between UTF-16 and UTF-8
- `scripts/benchmark.sh` shows the cold sample at 0.93x of its merge-base or less
- The dev corpus still matches every file
