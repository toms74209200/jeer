# Judge a rejection fixture on its line and message

Bounded context: `scripts` (`scripts/test-fixtures.sh`).

`scripts/test-fixtures.sh` passes a rejection fixture when jeer rejects the input at all (exit 2), so a fixture whose line or message jeer gets wrong passes without a skip marker, and each parser task judges messages in a Rust test of its own. Task 167 makes javac's messages match and tasks 168a, 168aa and 168b google-java-format's own (its token check), through the jeer binary from task 168c on, so the script can check them. (From task 155p.)

## Done when
- `scripts/test-fixtures.sh` passes a rejection fixture only when jeer's line and message are those of `expected.error`, and every fixture without a skip marker passes
- The Rust tests that judge a fixture's message or line by hand (`when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` in `src/parser.rs`, `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line` in `src/gjf.rs`) are settled by task files added in this PR, one per context, each saying which rows the script now judges and which a small test still needs
- The row of `scripts/test-fixtures.sh` in docs/development.md §8.1 says what it judges
