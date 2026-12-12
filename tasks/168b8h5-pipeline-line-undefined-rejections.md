# Locate a rejection without a line

Bounded context: `pipeline` (`src/pipeline.rs`). After tasks 168b8h2 to 168b8h4, which leave no reader of `ParseError`'s fields or `Located`'s fields outside the parser and the pipeline.

Spotless reports an exception that escapes the formatter without a diagnostic at LINE_UNDEFINED. `Position` gets a line-less case, `Located` keeps it line-less instead of placing a line and column, its `Display` prints the message alone, and padded-cell and compose carry it unchanged. Nothing outside the pipeline's tests builds the case until task 168b8h6, the next task; the two cannot be one task, as the parser builds it and the pipeline defines it.

## Done when
- A line-less rejection is located and displayed without a line, guarded by small tests
- Every fixture and the dev corpus pass
