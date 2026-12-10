# Print annotations with the parser's printer in gjf

Bounded context: `gjf` (`src/gjf/`). Last stage of moving gjf's printer into the parser (168b8b0a-168b8b0d), after task 168b8b0c, whose parser prints every tree gjf's printer prints.

gjf prints an annotated segment call's annotations for GJF's AssertionError message with its own printer (`pretty::annotation` in `src/gjf/visitor/selectors.rs`, from `src/gjf/visitor/pretty.rs` and `pretty/floating.rs`). The parser now has the same printer (`src/parser/pretty.rs`). gjf reads it, `String::try_from(Printing(annotation, decoded))` with `Unprinted` mapped to `Unformatted::Deferred`, and deletes its own printer and `mod pretty;` from `src/gjf/visitor.rs`. The move was checked on a scratch copy in task 168b8b0a: it passes `cargo check`, `scripts/lint.sh` and the tests.

Task 168b8c, which changes how a type test's leading annotations are printed in these messages, then changes the parser's printer: its cut is checked again, as docs/development.md §8.7 asks, before it is taken.

## Done when
- gjf has no printer of its own: `src/gjf/visitor/pretty.rs` and `src/gjf/visitor/pretty/` are gone, and gjf prints annotations with the parser's
- Every fixture and the dev corpus pass, with `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line` unchanged
