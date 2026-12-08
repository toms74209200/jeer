# Print floating literals in the AssertionError of a segment call

Bounded context: `gjf` (`src/gjf/`). Split from task 168b4e1.

Task 168b4e1 prints the integral, boolean, null, character and string literals and the calls of an annotation's values in GJF's AssertionError of a call on an annotated segment (`a.@A(1.0) b();` fails GJF with `java.lang.AssertionError: a.@A(1.0) b (...)`), and defers a floating literal. javac's Pretty prints a float literal as `Float.toString` of its value followed by `F`, and a double as `Double.toString` (the shortest digits that round to the value, plain between 10^-3 and 10^7, `d.dddE<n>` outside, with at least one digit after the point; hexadecimal literals from their value too). jeer defers `a.@A(1.0) b();` (`when_format_with_constructs_of_later_tasks_then_returns_deferred`) where GJF rejects it; oracle fixtures first

## Done when
- Oracle fixtures of calls on segments whose annotation values are float and double literals (decimal, exponent and hexadecimal spellings, values on both sides of 10^-3 and 10^7) are added in a fixtures commit first, and pass, each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- `a.@A(1.0) b();` is no longer a case of `when_format_with_constructs_of_later_tasks_then_returns_deferred`
- Every fixture and the dev corpus pass
