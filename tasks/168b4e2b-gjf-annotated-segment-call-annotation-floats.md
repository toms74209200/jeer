# Print floating literals in the AssertionError of a segment call

Bounded context: `gjf` (`src/gjf/`). Split from task 168b4e1; needs task 168b4e2a.

Task 168b4e1 prints the integral, boolean, null, character and string literals and the calls of an annotation's values in GJF's AssertionError of a call on an annotated segment (`a.@A(1.0) b();` fails GJF with `java.lang.AssertionError: a.@A(1.0) b (...)`), and defers a floating literal. javac's Pretty prints a float literal as `Float.toString` of its value followed by `F`, and a double as `Double.toString`: the shortest decimal that rounds to the value, or the closest two-digit one when one digit would do (`1e-323` prints `9.9E-324`, `1e-45f` prints `1.4E-45F`), plain between 10^-3 and 10^7, `d.dddE<n>` outside, with at least one digit after the point. Task 168b4e2 added the oracle fixtures `reject-annotated-segment-call-annotation-doubles`, `-floats` and `-hexadecimal-floats`, skipped; task 168b4e2a carries the value in `Head::Literal`, and this task prints it from there. jeer defers `a.@A(1.0) b();` (`when_format_with_constructs_of_later_tasks_then_returns_deferred`) where GJF rejects it.

## Done when
- The fixtures `reject-annotated-segment-call-annotation-doubles`, `reject-annotated-segment-call-annotation-floats` and `reject-annotated-segment-call-annotation-hexadecimal-floats` pass, without their skip markers, each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Floating literals print from the value task 168b4e2a carries, not from their spelling
- `a.@A(1.0) b();` is no longer a case of `when_format_with_constructs_of_later_tasks_then_returns_deferred`
- Every fixture and the dev corpus pass
