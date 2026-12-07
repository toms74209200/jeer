# Reject a call made on an annotated segment as GJF does

Bounded context: `gjf` (`src/gjf/`). Split from task 168b4 so that slice stays small.

GJF's AssertionError on a call made on an annotated segment (task 164d's review, checked on the oracle): `a.@A b();`, `a.@A b().c();` and `a.@A b.c.@D e();` fail GJF with `java.lang.AssertionError: a.@A b (...)` (the segments up to the call), where jeer formats them; oracle fixtures first

## Done when
- Oracle fixtures for these cases are added in a fixtures commit first, and pass, each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every fixture and the dev corpus pass
