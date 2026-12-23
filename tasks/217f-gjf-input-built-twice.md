# Do each step of a formatting pass once

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/cleanups.rs`, `src/gjf/doc.rs`).

A pass repeats work it has already done:
- `cleanups::in_jls_order` and `format_cleaned` build the same input from the same tokens (`input::build` is 17.9%, 9.6% and 13.9% of the three files)
- `doc::solve` clones the whole tree of the document before it breaks it (without the clone it takes 12.5M instead of 39M on the p99 file)
- `ast_cleanups` collects `unit.tokens()` again
- `in_jls_order` searches twice for each token and copies its text

Measured together: 21%, 11% and 17% fewer instructions, 14% to 17% less time.

Numbers are instructions (callgrind) at master 3c3081ab, for the p50, p90 and p99 file of `scripts/benchmark.sh` (18.1M, 206.3M, 604.9M cold) and for every 50th dev corpus file by size (7474M). "Measured" means a throwaway prototype whose output matched the oracle on the whole dev corpus; "guessed" means read off the profile.

## Done when
- A pass builds the input of each text it holds once and clones no whole document
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
