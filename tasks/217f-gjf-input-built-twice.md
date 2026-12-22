# Build the input of a text once in each formatting pass

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/cleanups.rs`, `src/gjf/input.rs`). Depends on task 217d.

`input::build` turns the tokens of a whole file into the input of the formatter. For a text that the cleanups leave as it is, a pass calls it twice with the same tokens: in `cleanups::in_jls_order` and in `format_cleaned`. For `ToStringBuilderTest.java` of commons-lang, the p99 file, the calls took 13.8% of the instructions before task 217b. Measure the share again first.

## Done when
- A pass builds the input of each text it holds once
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the hook sample and no regression in any other row
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
