# Reject a lambda parameter type that starts with `var` and has selects, as GJF does

Bounded context: `gjf` (`src/gjf/`). Last of the staged tasks 168b8f5e1-168b8f5e3, after task 168b8f5e2, which visits a lambda parameter's type rest. The formal parameter form of the same mismatch is task 168b8f5d, the pattern form task 168b8f6.

The oracle (`scripts/oracle.sh gjf`, JDK 25) refuses these, each as `class A { void m() { F f = (<parameter>) -> {}; } }`, where GJF prints `var` for the type and fails its token check on the next token; jeer formats each unchanged (on afffd85 for the first, from task 168b8f5e2 on for the second, which task 168b8f5e1's parser accepts):
- `var.x a`: oracle `L1 google-java-format(google-java-format) error: expected token: '.'; generated a instead`
- `var[].x a`: oracle `expected token: '['; generated a instead` (L1)

## Done when
- jeer refuses each case above with the oracle's message, each in a rejected fixture added in a fixtures commit first, skipped, with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every fixture and the dev corpus pass
