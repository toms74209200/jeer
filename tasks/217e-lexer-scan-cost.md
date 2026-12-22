# Scan a file with fewer instructions

Bounded context: `lexer` (`src/lexer/scan.rs`, `src/lexer/unicode_escapes.rs`, `src/lexer/identifier.rs`). Depends on tasks 217a and 217b.

`scripts/benchmark.sh` asks for a cold single file under 50.0M instructions (10 ms) and a post-edit hook under 100.0M (20 ms). At p90 of every 50th dev corpus file by size they take 274M and 447M, at p99 1079M and 1620M. Tasks 217a and 217b take the copies of the parser and the repeated reading away; the scanning that remains counts for every file.

`lexer::scan` is 14.5% of the instructions of the sample, callees included, and 20.5% for `Process.java` of the JDK, the p90 file, which is mostly comments. There `unicode_escapes::translate` is 11.7%: it decodes the source one character at a time into three vectors, for a source without any escape too. By their own code, `unicode_escapes::translate` is 4.8% of the sample, `scan::next_token` 4.1% and `identifier::class` 3.5%.

## Done when
- `scripts/benchmark.sh` reports `pass` for the cold single file and the post-edit hook at p50, p90 and p99, or, if this context cannot give that alone, a new task holds the measured numbers and the profile of what remains, in its own bounded context
- It reports no regression in any other row
- The dev corpus still matches every file
