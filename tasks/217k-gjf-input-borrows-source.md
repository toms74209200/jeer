# Let the input of the formatter borrow the source

Bounded context: `gjf` (`src/gjf/input.rs`, `src/gjf/imports.rs`). Depends on task 217f.

`input::build` gives each token a `String` of its text and vectors of its comments and spaces, and clones tokens it could move. `imports::ordered` then builds the same tokens of the whole file once more. The text can be a slice of the source and what surrounds a token a range.

Moving instead of cloning, measured: 5% on the p99 file. Borrowing, guessed: 6% more, with the import order from 27M to about 3M.

Numbers are instructions (callgrind) at master 3c3081ab, for the p50, p90 and p99 file of `scripts/benchmark.sh` (18.1M, 206.3M, 604.9M cold) and for every 50th dev corpus file by size (7474M). "Measured" means a throwaway prototype whose output matched the oracle on the whole dev corpus; "guessed" means read off the profile.

## Done when
- Building the input copies no text of a token, and the import order uses the input the pass already has
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
