# Build and break the document with fewer allocations

Bounded context: `gjf` (`src/gjf/doc.rs`, `src/gjf/builder.rs`). Depends on task 217k.

`Builder::build` is 18.1%, 7.1% and 12.6% of the three files, dropping the document 3.6%, 1.4% and 2.5%, and `doc::solve` 3.4%, 3.5% and 2.8%, of which rewriting the comments is 72% and 63% on the p90 and p99 files:
- `Group::new` makes the flat text of every group beforehand (3.5%, 1.4% and 2.6%); google-java-format makes it only for a level it lays out on one line
- `Builder::build` copies the text of every token and comment, though the input borrows the source, and clones every event when it splices the comments in
- `Action::Append` clones its text, a single space too
- `huggable` holds a subtree twice. The three files hardly have one (4 in the p99 file, 0.01%), but each level of a lambda that is the only argument of a call doubles the document: 14 levels take 0.28 s and 117 MB, 18 levels 4.4 s and 1.9 GB, and 20 levels are killed for their memory. google-java-format shares the subtree

Measured: 13%, 5% and 8% fewer instructions on the three files. The output side is task 217m.

Numbers are instructions (callgrind) at master caa27488, for the p50, p90 and p99 file of `scripts/benchmark.sh` (11.5M, 168.9M, 437.4M from `--stdin`). "Measured" means a throwaway prototype whose output matched the oracle on the whole dev corpus.

## Done when
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
- A fixture pins lambdas that are each the only argument of a call, 20 levels deep
