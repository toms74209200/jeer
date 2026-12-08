# Print casts to generic types, type tests and method references in segment call annotation values

Bounded context: `gjf` (`src/gjf/`). Split from task 168b4e3.

Task 168b4e3 prints operations, casts to primitive and qualified class types, class literals and selectors among an annotation's values in GJF's AssertionError of a call on an annotated segment, and defers the rest. javac's Pretty prints a cast to an intersection (`(A & B)x`), annotated (`(@B A)x`, `(x.@B Y)x`, `(int @B [])x`) or parameterized type (`(List<T>)x`), a type test (`x instanceof T`) and a method reference (`int[]::new`, `String[]::new`, `x::y`, `(x)::y`) with its expression printer. jeer defers each of them (`when_format_with_constructs_of_later_tasks_then_returns_deferred`) where GJF rejects each with an AssertionError; oracle fixtures first

## Done when
- Oracle fixtures of calls on segments whose annotation values are casts to intersection, annotated and parameterized types, type tests and method references are added in a fixtures commit first, and pass, each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- `a.@A((A & B) x) b();`, `a.@A((@B A) x) b();`, `a.@A((List<T>) x) b();`, `a.@A((x.@B Y) x) b();`, `a.@A((int @B []) x) b();`, `a.@A(x instanceof T) b();`, `a.@A(int[]::new) b();`, `a.@A(String[]::new) b();`, `a.@A(x::y) b();` and `a.@A((x)::y) b();` are no longer cases of `when_format_with_constructs_of_later_tasks_then_returns_deferred`
- Every fixture and the dev corpus pass
