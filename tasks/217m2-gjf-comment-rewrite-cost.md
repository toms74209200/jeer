# Rewrite a comment without a string for each piece

Bounded context: `gjf` (`src/gjf/javadoc/writer.rs`, `src/gjf/comments.rs`, the `rewrite` closure of `format_cleaned` in `src/gjf.rs`). Depends on task 217o, which changes the tokens the writer reads.

Rewriting the comments while the layout is solved is 3.3%, 5.1% and 0.3% of the three files, which is 64%, 82% and 22% of `doc::solve`, and 1.5% of the whole cold sample (47.6M of 3215.5M, 47% of `doc::solve`). Rendering the javadoc tokens is 1.8%, 3.5% and 0.2% (0.75% of the sample): the writer builds a string for every indent and line start, counts the newlines of every whitespace token, counts the UTF-16 length of every token and grows its output as it goes. The rest looks each comment up by its text in a `HashMap` (0.19%, 0.26% and 0.01% for the hash alone, 0.07% of the sample) and rewrites the other comments through a vector of lines and a UTF-16 copy of each line. Guessed: half of it.

Numbers are instructions (callgrind) at master 596563d0, formatted from stdin, for the cold sample of `scripts/benchmark.sh` (114 files) and for its p50, p90 and p99 file: `jdk-java-base/src/java.base/share/classes/java/security/spec/ECParameterSpec.java` (7.5M), `jdk-java-base/src/java.base/share/classes/java/lang/Process.java` (82.9M) and `commons-lang/src/test/java/org/apache/commons/lang3/builder/ToStringBuilderTest.java` (265.2M). The quantile is taken over the instruction counts, so another master has other files there. "Guessed" means read off the profile.

## Done when
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
