# Scan a file with fewer instructions

Bounded context: `lexer` (`src/lexer/scan.rs`, `src/lexer/unicode_escapes.rs`, `src/lexer/identifier.rs`).

Scanning is about 15% of the instructions, and decoding the text of the tokens 1% to 4% more:
- `unicode_escapes::translate` decodes a source without any escape into three vectors, one character at a time, and the scan then reads characters of four bytes with an offset of eight bytes each
- `identifier::class` searches two tables for each character, ASCII too
- `scan` makes a `String` of each word and compares it with 54 keywords in turn, and a symbol with 50 others
- `Translated::decoded` searches the offsets twice for each token and collects its characters into a `String`

Measured: `lexer::scan` with what it calls is 15.6%, 15.5% and 14.9%, which is 309, 463 and 560 instructions for each byte of the file, and `Translated::decoded` 3.9%, 1.3% and 2.3%. A throwaway prototype with a short way for ASCII left 75 instructions per byte of a scan.

Numbers are instructions (callgrind) at master 8ca3fece, for the files that were the p50, p90 and p99 file of `scripts/benchmark.sh` at 3c3081ab (9.4M, 152.0M, 387.1M cold).

## Done when
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
