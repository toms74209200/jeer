# Build and break the document with fewer allocations

Bounded context: `gjf` (`src/gjf/doc.rs`, `src/gjf/builder.rs`). Depends on task 217k.

`Builder::build` is 11.9%, 6.2% and 9.3% of the three files and `doc::solve` 7.1%, 5.6% and 6.5%:
- `Group::new` makes the flat text of every group beforehand; google-java-format makes it only for a level it lays out on one line
- `huggable` holds a subtree twice
- `Action::Append` clones its text, a single space too

Guessed for this task and 217m: 15% to 20% on the p99 file.

Numbers are instructions (callgrind) at master 3c3081ab, for the p50, p90 and p99 file of `scripts/benchmark.sh` (18.1M, 206.3M, 604.9M cold) and for every 50th dev corpus file by size (7474M). "Measured" means a throwaway prototype whose output matched the oracle on the whole dev corpus; "guessed" means read off the profile.

## Done when
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
