# Judge a rejection fixture on its line and message

Bounded context: `scripts` (`scripts/test-fixtures.sh`).

The fixtures rule (`.shampoo/rules/fixtures.toml`) says a fixture without a skip marker passes when jeer "rejects the input as expected.error says", and `expected.error` says the line and the message. `scripts/test-fixtures.sh` checks only that jeer rejects the input (exit 2, no output). So a rejection fixture whose line or message jeer gets wrong passes without a skip marker, against the compatibility policy, and every fixtures task has to argue why its fixtures carry none (#98, #107, #109), while each implementation task adds its fixtures to a hand-made Rust test table to judge them. Found by shampoo's review-workflow: task 155aa's fixtures PR took four review rounds, and its first round found that argument missing from the commit.

The check cannot be made strict before the fixtures that differ today match: none of them is new, and a skip marker is added only with its new fixture (`.shampoo/rules/fixture-commit.toml`). Those 22 fixtures are in the Done-when of tasks 155c (14), 155j (3), 155l (1), 155m (3) and 155n (1), so this task sorts after them.

## Done when
- `scripts/test-fixtures.sh` passes a rejection fixture only when jeer's line and message are those of `expected.error`, and every fixture without a skip marker passes
- The Rust tests that judge a fixture's message or line by hand (`when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` in `src/parser.rs`, `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line` in `src/gjf.rs`) are settled by task files added in this PR, one per context, each saying which rows the script now judges and which a small test still needs
- The row of `scripts/test-fixtures.sh` in docs/development.md §8.1 says what it judges
