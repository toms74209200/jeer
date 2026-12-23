# Find the unused imports with fewer instructions

Bounded context: `gjf` (`src/gjf/unused_imports.rs`, `src/gjf/unused_imports/`, `src/gjf/walk.rs`).

Finding the unused imports is 9.2%, 26.6% and 18.4% of the three files (0.7M, 33.4M and 59.3M instructions). At the p90 and p99 file:

- 11.0M and 12.9M: each reference of a javadoc comment goes through the parser as the superclass of a wrapper class, and 4.4M of it builds the syntax tree of that wrapper only to find where its extends clause ends
- 9.3M and 12.7M: the javadoc parser takes one step for each character of a comment's text
- 4.5M and 5.6M: a traditional comment is split into lines one character at a time, and each line is copied before the lines are joined
- 7.5M and 18.6M in the allocator: `Walk` gives a vector for each node and joins them at each level, and the join clones the `String` of each name

A prototype that skipped comments without the name of an import saved 3% and 5% at p90 and p99, but nobody has shown that a used name is always a part of the comment's text, so it is not a way to go without that proof.

Numbers are instructions (callgrind) at master 151ee78e, for the p50, p90 and p99 file of `scripts/benchmark.sh` (7.7M, 125.5M, 323.2M cold).

## Done when
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
