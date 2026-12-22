# Run the steps after one that rejects

Bounded context: `pipeline` (`src/pipeline.rs`). Depends on task 216c1.

When a step rejects its input, Spotless records the failure, gives the text unchanged to the next step and goes on. A run whose failure is gone from its result ends without an error. `compose_text` (`src/pipeline.rs`) stops at the first rejection instead, so jeer rejects input that Spotless formats: for a file of two spaces with the steps `importOrder()`, `endWithNewline()`, the oracle writes a single newline without an error, while jeer reports the rejection of `importOrder`.

Where the failure stays, Spotless reports it and still writes what the other steps made of the file: for `class A {  ` with a newline and the steps `googleJavaFormat("2.0.0")`, `trimTrailingWhitespace()`, it writes the line without its trailing spaces and ends with an error. jeer keeps to its own rule there: a file it rejects is not written. This difference is deliberate, and the README (task 218) names it.

## Done when
- A step that rejects passes its input on, and the pipeline rejects only where Spotless ends with an error, by the condition Spotless itself uses, convergence included
- A pipeline that rejects reports the failure Spotless reports, and gives no text to write
- The input above and close ones are pinned by oracle fixtures of a profile that lists such steps, and small tests cover a failure that goes away, one that stays, and two failing steps
- Every fixture and the dev corpus pass
