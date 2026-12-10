# Reject a parameter type that starts with `var` and has selects, as GJF does

Bounded context: `gjf` (`src/gjf/`). Found while cutting task 168b8f5; sorted after task 168b8f5c, which visits a parameter type's rest. The pattern form of the same mismatch is task 168b8f6.

The oracle (`scripts/oracle.sh gjf`, JDK 25) refuses these, where GJF prints `var` for the type and fails its token check on the next token; jeer formats each unchanged (on master for the first two, from task 168b8f5c on for the third, which task 168b8f5b's parser accepts):
- `class A { void m(var.x a) {} }`: oracle `L1 google-java-format(google-java-format) error: expected token: '.'; generated a instead`
- `record R(var.x a) {}`: oracle `expected token: '.'; generated a instead` (L1)
- `class A { void m(var[].x a) {} }`: oracle `expected token: '['; generated a instead` (L1)

## Done when
- jeer refuses each case above with the oracle's message, each in a rejected fixture added in a fixtures commit first, skipped, with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every fixture and the dev corpus pass
