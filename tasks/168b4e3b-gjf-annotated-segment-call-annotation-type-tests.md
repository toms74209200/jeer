# Print type tests in segment call annotation values

Bounded context: `gjf` (`src/gjf/`). Split from task 168b4e3a.

Task 168b4e3a prints casts to any type among an annotation's values in GJF's AssertionError of a call on an annotated segment, and leaves type tests to this task. javac's Pretty prints a type test (`x instanceof T`, with its binding or record pattern) with its expression printer (visitTypeTest and the pattern visits). jeer defers `a.@A(x instanceof T) b();` (`when_format_with_constructs_of_later_tasks_then_returns_deferred`) where GJF rejects it with an AssertionError; oracle fixtures first

## Done when
- Oracle fixtures of calls on segments whose annotation values are type tests are added in a fixtures commit first, and pass, each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- `a.@A(x instanceof T) b();` is no longer a case of `when_format_with_constructs_of_later_tasks_then_returns_deferred`
- Every fixture and the dev corpus pass
