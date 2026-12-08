# Format a call after a plain segment that follows an annotated segment

Bounded context: `gjf` (`src/gjf/`). Split from task 168b4d's review.

A call whose select ends in a plain segment after an annotated one (`a.@A b.c();`, `a.@A b.c.d();`, `a.@A b.c().d();`) still goes to the `Node` visitor from `typed_operand`'s `Operand::AnnotatedName` fallback. Its method select is a member select, so GJF's Trees.getMethodName may take it where it throws on `a.@A b();`; what GJF does with each (formats it, or fails another check) is not checked on the oracle yet.

## Done when
- Oracle fixtures of these cases are added in a fixtures commit first, and pass with the call visited from its type (or, where GJF rejects it, with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`)
- Every fixture and the dev corpus pass
