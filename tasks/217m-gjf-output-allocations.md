# Write the output of the formatter in whole pieces

Bounded context: `gjf` (`src/gjf/output.rs`). Depends on task 217l.

Replaying the document into the output is 3.9%, 4.8% and 3.3% of the three files. It pushes one character at a time and looks positions up in a `HashMap`.

Numbers are instructions (callgrind) at master 3c3081ab, for the p50, p90 and p99 file of `scripts/benchmark.sh` (18.1M, 206.3M, 604.9M cold) and for every 50th dev corpus file by size (7474M). "Measured" means a throwaway prototype whose output matched the oracle on the whole dev corpus; "guessed" means read off the profile.

## Done when
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
