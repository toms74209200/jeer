# Stop copying large values for every term

Bounded context: `parser` (`src/parser/operators.rs`, `src/parser/grammar.rs`). Depends on task 217.

`scripts/benchmark.sh` asks for a cold single file under 10 ms, judged as 50.0M instructions, and does not get it for the larger files. Over every 50th dev corpus file by size:

| quantile | instructions | against 50.0M |
|---|---|---|
| p50 | 27.4M | holds |
| p90 | 274M | 5.5 times as many |
| p99 | 1079M | 21.6 times as many |

The same profile is behind the post-edit hook (p90 447M, p99 1620M, target 100.0M) and the whole dev corpus.

34.2% of all the instructions of the sample are `memcpy`. `Term3::run` alone causes 27.3%: each of its 232,684 calls spends 15,495 instructions on copying, whatever the term is. For `ToStringBuilderTest.java` of commons-lang, the p99 file, it is 31.0%. The profile does not show which value is copied. A likely one is the result of the nested `Alt`, `Map` and `Seq` that `Term3::run` builds, whose alternatives are held by value and moved at every level.

Profile: `scripts/valgrind.sh --tool=callgrind --callgrind-out-file=<file> target/release/jeer --stdin --profile gjf`, then `callgrind_annotate --tree=caller`, which is in `out/tools/valgrind-*/usr/bin`.

## Done when
- The copying caused by `Term3::run` is under 2% of the instructions of the p99 file
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold sample and no regression in any other row
- The dev corpus still matches every file and `scripts/check-parse-scaling.sh` passes
