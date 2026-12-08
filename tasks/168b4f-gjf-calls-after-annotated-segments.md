# Format a call after a plain segment that follows an annotated segment

Bounded context: `gjf` (`src/gjf/`). Split from task 168b4d's review.

A call whose select ends in a plain segment after an annotated one (`a.@A b.c();`, `a.@A b.c.d();`, `a.@A b.c().d();`) still goes to the `Node` visitor from `typed_operand`'s `Operand::AnnotatedName` call arm. Its method select is a member select, so GJF's Trees.getMethodName may take it where it throws on `a.@A b();`; what GJF does with each (formats it, or fails another check) is not checked on the oracle yet. A qualified `super(...)` after an annotated segment (`a.@A b.super();`) takes the same arm. A call in the selectors after an index (`a.@A b[0].c();`, `a.@A b.c[0].d();`) is already visited from its type with the annotated name (task 168b4), as the oracle writes them.

## Done when
- An oracle fixture of the calls the typed visit already writes after an annotated name (`a.@A b[0].c();`, `a.@A b.c[0].d();`, `a.@A b.super.c();`, `a.@A b.class.cast(z);`, `a.@A b.new C().d();`, `a.@A b::m.f();` and a long chain that breaks) is added in a fixtures commit, and passes
- Oracle fixtures of these cases are added in a fixtures commit first, and pass with the call visited from its type (or, where GJF rejects it, with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`)
- `typed_operand`'s `Operand::AnnotatedName` call arm goes, and `a.@A b.c();` and `a.@A b.super();` are no longer cases of `when_format_with_constructs_of_later_tasks_then_returns_deferred`
- Every fixture and the dev corpus pass
