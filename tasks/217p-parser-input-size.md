# Pass a smaller input through the grammar

Bounded context: `parser` (`src/parser.rs`, `src/parser/grammar.rs`).

The `Input` of the grammar is 152 bytes and passed by value; copying it is 21% of the instructions of the grammar. Measured with a slim one: 16% of the grammar, 2.2% of the p99 file. `Scan::split` also makes a vector for each token, and the source is copied twice at the start of a parse.

Numbers are instructions (callgrind) at master 3c3081ab, for the p50, p90 and p99 file of `scripts/benchmark.sh` (18.1M, 206.3M, 604.9M cold) and for every 50th dev corpus file by size (7474M). "Measured" means a throwaway prototype whose output matched the oracle on the whole dev corpus; "guessed" means read off the profile.

## Done when
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
