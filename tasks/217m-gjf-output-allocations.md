# Write the output of the formatter in whole pieces

Bounded context: `gjf` (`src/gjf/output.rs`, with the replay in `src/gjf/doc.rs` and the replacements in `src/gjf/partial.rs`). Depends on task 217l.

Replaying the document into the output (`JavaOutput::append`) is 5.8%, 5.9% and 4.3% of the three files. It pushes one character at a time, grows a string of its own for every line (1.1%, 1.3% and 1.0%) and looks every position up in a `HashMap` (0.6%, 0.2% and 0.2% for the hash alone). Turning the lines into the replacements is another 1.3%, 1.2% and 1.1%: every line is formatted into a new string before it is joined. The replay itself builds a string for every group laid out flat (0.3%, 0.1% and 0.2% before its allocation) and one for every indent.

The rewriting of comments is 82% and 71% of `doc::solve` for the p90 and p99 file, but it lives in other files: task 217m2.

Numbers are instructions (callgrind) at master 9ae70902, for the p50, p90 and p99 file of `scripts/benchmark.sh` formatted from stdin (10.0M, 160.4M and 401.0M).

## Done when
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
