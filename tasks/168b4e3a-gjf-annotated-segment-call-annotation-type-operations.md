# Print casts to any type in segment call annotation values

Bounded context: `gjf` (`src/gjf/`). Split from task 168b4e3.

Task 168b4e3 prints operations, casts to primitive and qualified class types, class literals and selectors among an annotation's values in GJF's AssertionError of a call on an annotated segment, and defers the rest. javac's Pretty prints a cast to an intersection (`(A & B)x`), annotated (`(@B A)x`, `(x.@B Y)x`, `(int @B [])x`), parameterized (`(List<T>)x`) or `void` type with its expression printer. jeer defers each of them (`when_format_with_constructs_of_later_tasks_then_returns_deferred`) where GJF rejects each with an AssertionError; oracle fixtures first. Type tests and method references, cut from this task to keep its PR small, are tasks 168b4e3b and 168b4e3c

## Done when
- Oracle fixtures of calls on segments whose annotation values are casts to intersection, annotated, parameterized and `void` types are added in a fixtures commit first, and pass, each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- `a.@A((A & B) x) b();`, `a.@A((@B A) x) b();`, `a.@A((List<T>) x) b();`, `a.@A((x.@B Y) x) b();` and `a.@A((int @B []) x) b();` are no longer cases of `when_format_with_constructs_of_later_tasks_then_returns_deferred`
- Every fixture and the dev corpus pass
