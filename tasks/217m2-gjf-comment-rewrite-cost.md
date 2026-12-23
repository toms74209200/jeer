# Rewrite a comment without a string for each piece

Bounded context: `gjf` (`src/gjf/javadoc/writer.rs`, `src/gjf/comments.rs`, the `rewrite` closure of `format_cleaned` in `src/gjf.rs`). Depends on task 217o, which changes the tokens the writer reads.

Rewriting the comments while the layout is solved is 0.6%, 2.7% and 1.8% of the three files, which is 82% and 71% of `doc::solve` for the p90 and p99 file. Rendering the javadoc tokens is 0.1%, 1.9% and 1.2%: the writer builds a string for every indent and line start, and counts the UTF-16 length of every token. The rest looks each comment up by its text in a `HashMap` (0.03%, 0.13% and 0.08% for the hash alone) and rewrites the other comments through a vector of lines and a UTF-16 copy of each line. Guessed: half of it.

Numbers are instructions (callgrind) at master 9ae70902, for the p50, p90 and p99 file of `scripts/benchmark.sh` formatted from stdin (10.0M, 160.4M and 401.0M). "Guessed" means read off the profile.

## Done when
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
