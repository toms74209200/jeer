# Print expression values of annotations in the AssertionError of a segment call

Bounded context: `gjf` (`src/gjf/`). Split from task 168b4e.

Task 168b4e prints an annotation's arguments in GJF's AssertionError of a call on an annotated segment (`a.@A(x) b();` fails GJF with `java.lang.AssertionError: a.@A(x) b (...)`) for names, `name = value` pairs, arrays and nested annotations, and defers any other expression value. javac's Pretty prints such a value with its expression printer: a literal from its value, not its text (`@A(0x10)` prints `16`), a call, an operation with Pretty's parentheses. jeer defers `a.@A(1) b();` and `a.@A(x()) b();` (`when_format_with_constructs_of_later_tasks_then_returns_deferred`) where GJF rejects them; oracle fixtures first

## Done when
- Oracle fixtures of calls on segments whose annotation values are literals and other expressions are added in a fixtures commit first, and pass, each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- `a.@A(1) b();` and `a.@A(x()) b();` are no longer cases of `when_format_with_constructs_of_later_tasks_then_returns_deferred`
- Every fixture and the dev corpus pass
