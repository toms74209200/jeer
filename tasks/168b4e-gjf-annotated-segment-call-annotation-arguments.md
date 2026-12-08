# Print annotation arguments in the AssertionError of a call on an annotated segment

Bounded context: `gjf` (`src/gjf/`). Split from task 168b4d so that slice stays small.

GJF's AssertionError on a call made on an annotated segment carries javac's printed form of the call's select (Pretty.visitAnnotatedType, visitAnnotation), and javac prints an annotation's arguments with its expression printer: `a.@A(x) b();` fails GJF with `java.lang.AssertionError: a.@A(x) b (...)` (checked on the oracle). Task 168b4d prints annotations without arguments (`@A`, `@A()`, `@x.B`) and defers an annotation with arguments (`when_format_with_constructs_of_later_tasks_then_returns_deferred`), so jeer leaves `a.@A(x) b();` unformatted where GJF rejects it; oracle fixtures first

## Done when
- Oracle fixtures of calls on segments whose annotations have arguments (a single value, `name = value` pairs, an array of values) are added in a fixtures commit first, and pass, each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- `a.@A(x) b();` is no longer a case of `when_format_with_constructs_of_later_tasks_then_returns_deferred`
- Every fixture and the dev corpus pass
