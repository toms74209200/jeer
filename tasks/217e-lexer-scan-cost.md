# Scan a file with fewer instructions

Bounded context: `lexer` (`src/lexer/scan.rs`, `src/lexer/unicode_escapes.rs`, `src/lexer/identifier.rs`).

Scanning is about 9% of the instructions:
- `unicode_escapes::translate` decodes a source without any escape into three vectors, one character at a time
- `identifier::class` searches two tables for each character, ASCII too
- `scan` makes a `String` of each word and compares it with 54 keywords in turn, and a symbol with 50 others

Measured with a short way for ASCII: 5.5%, 7.8% and 5.5%, and 3% to 4% less time; 75 instructions per byte of a scan remain. Scanning the bytes directly, guessed: 4% more on the p99 file.

Numbers are instructions (callgrind) at master 3c3081ab, for the p50, p90 and p99 file of `scripts/benchmark.sh` (18.1M, 206.3M, 604.9M cold) and for every 50th dev corpus file by size (7474M). "Measured" means a throwaway prototype whose output matched the oracle on the whole dev corpus; "guessed" means read off the profile.

## Done when
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
