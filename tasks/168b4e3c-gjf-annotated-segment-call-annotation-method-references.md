# Print method references in segment call annotation values

Bounded context: `gjf` (`src/gjf/`). Split from task 168b4e3a.

Task 168b4e3a prints casts to any type among an annotation's values in GJF's AssertionError of a call on an annotated segment, and leaves method references to this task. javac's Pretty prints a method reference (`int[]::new`, `String[]::new`, `x::y`, `(x)::y`) with its expression printer (visitReference). jeer defers `a.@A(int[]::new) b();`, `a.@A(String[]::new) b();`, `a.@A(x::y) b();` and `a.@A((x)::y) b();` (`when_format_with_constructs_of_later_tasks_then_returns_deferred`) where GJF rejects each with an AssertionError; oracle fixtures first

## Done when
- Oracle fixtures of calls on segments whose annotation values are method references are added in a fixtures commit first, and pass, each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- `a.@A(int[]::new) b();`, `a.@A(String[]::new) b();`, `a.@A(x::y) b();` and `a.@A((x)::y) b();` are no longer cases of `when_format_with_constructs_of_later_tasks_then_returns_deferred`
- Every fixture and the dev corpus pass
