# Pass a smaller input through the grammar

Bounded context: `parser` (`src/parser.rs`, `src/parser/grammar.rs`).

The `Input` of the grammar is 152 bytes and passed by value. Measured with one of 64 bytes, which holds one reference to the scanned source in place of seven: 107.6M fewer instructions over the cold sample, 3.4% of it, 12.9% of the grammar's 837.4M. `Scan::split` makes a vector for each token: 135.9M, 4.3% of the cold sample, for the one call of `Unit::tokens` on each parse the formatter keeps. The source is copied twice at the start of a parse, its text and its translated text: 4.6M, 0.14%, in the copying `parse` calls.

Numbers are instructions (callgrind) at master d5910914 over the cold sample of `scripts/benchmark.sh`, every 50th dev corpus file by size: 3189.8M for its 114 files. The script names a quantile by the file at that rank of the counts, so the file differs between masters. Here p50 is DescendingMultiset.java (4150 B, 7.4M), p90 Process.java (50908 B, 80.8M), p99 ToStringBuilderTest.java (59824 B, 264.6M; 254.1M with the smaller input). "Measured" means a throwaway prototype whose output matched the merge-base on the whole sample.

## Done when
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
