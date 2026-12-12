# Locate a rejection without a line

Bounded context: `pipeline` (`src/pipeline.rs`). After tasks 168b8h3 and 168b8h4, which leave no production reader of `ParseError`'s or `Located`'s fields outside the parser and the pipeline.

Spotless reports an exception that escapes the formatter without a diagnostic at LINE_UNDEFINED. `Position` gets a line-less case, `Located` keeps it line-less instead of placing a line and column, its `Display` prints the message alone, `From<Located> for Rejection` keeps it line-less, and padded-cell and compose carry it unchanged. Nothing outside the pipeline's tests builds the case until task 168b8h6, the next task; the two cannot be one task, as the parser builds it and the pipeline defines it.

Test code is outside the one-context rule, so this task also updates the tests that read `Located`'s line or column to the new shape:
- in `src/pipeline.rs`: `when_located_at_with_an_offset_then_returns_its_line_and_column_clamped_to_the_text`, `when_format_with_lexer_roundtrip_then_returns_the_source_or_the_lexical_error`, `when_format_with_cst_roundtrip_then_returns_the_source_or_the_syntax_error`, `when_format_with_gjf_then_returns_formatted_or_kept_text_or_the_rejection`, `when_format_with_a_step_profile_then_returns_the_step_output_or_the_rejection` and `when_padded_cell_with_a_rejecting_pass_then_returns_the_rejection`
- in `src/gjf.rs`: `when_gjf_pipeline_with_a_var_led_receiver_type_then_returns_its_sync_rejection`, `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line` and `when_gjf_pipeline_with_an_escaped_parameter_then_returns_the_oracle_line`

## Done when
- A line-less rejection is located, displayed and converted back without a line, guarded by small tests
- The tests above read the new shape
- Every fixture and the dev corpus pass
