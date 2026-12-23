# Let the tokens of a javadoc comment borrow it

Bounded context: `gjf` (`src/gjf/javadoc/lexer.rs`).

Reading the javadoc comments into tokens is 0.6%, 18.1% and 9.1% of the three files. Each token holds a copy of its text. Guessed: half of that with slices of the comment.

Numbers are instructions (callgrind) at master 3c3081ab, for the p50, p90 and p99 file of `scripts/benchmark.sh` (18.1M, 206.3M, 604.9M cold) and for every 50th dev corpus file by size (7474M). "Measured" means a throwaway prototype whose output matched the oracle on the whole dev corpus; "guessed" means read off the profile.

## Done when
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
