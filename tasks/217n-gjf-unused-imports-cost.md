# Find the unused imports with fewer instructions

Bounded context: `gjf` (`src/gjf/unused_imports.rs`, `src/gjf/unused_imports/`, `src/gjf/walk.rs`).

Finding the unused imports is 4.5%, 18.7% and 11.1% of the three files. `Walk` gives a vector for each node and joins them at each level, a name is a vector of one `String`, and each reference of a javadoc comment goes through the parser with its text turned into UTF-16.

Guessed: 41M to 15M on the p99 file. A prototype that skipped comments without the name of an import saved 3% and 5% at p90 and p99, but nobody has shown that a used name is always a part of the comment's text, so it is not a way to go without that proof.

Numbers are instructions (callgrind) at master 3c3081ab, for the p50, p90 and p99 file of `scripts/benchmark.sh` (18.1M, 206.3M, 604.9M cold) and for every 50th dev corpus file by size (7474M). "Measured" means a throwaway prototype whose output matched the oracle on the whole dev corpus; "guessed" means read off the profile.

## Done when
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
