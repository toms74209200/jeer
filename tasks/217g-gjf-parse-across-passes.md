# Use the parse of the last pass in the next one

Bounded context: `gjf` (`src/gjf.rs`). Depends on task 217f.

A file that needs formatting goes through the steps again until its text settles. The first pass ends with the parse of its output in hand, and the second parses that text again. The step itself can keep its last parse, so `pipeline` need not change.

Measured: 2.1% of the sample, up to 17% of a file, and nothing where the import order changes the text.

Numbers are instructions (callgrind) at master 3c3081ab, for the p50, p90 and p99 file of `scripts/benchmark.sh` (18.1M, 206.3M, 604.9M cold) and for every 50th dev corpus file by size (7474M). "Measured" means a throwaway prototype whose output matched the oracle on the whole dev corpus; "guessed" means read off the profile.

## Done when
- A pass that starts from the text the last one ended with uses its parse
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
