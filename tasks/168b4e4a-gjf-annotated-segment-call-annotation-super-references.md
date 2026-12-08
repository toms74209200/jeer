# Print super method references in segment call annotation values

Bounded context: `gjf` (`src/gjf/`). Found by the review of task 168b4e3c.

Task 168b4e3c prints method references among an annotation's values in GJF's AssertionError of a call on an annotated segment, on names, array, primitive and generic types. javac's Pretty prints a reference on `super` (`super::m`) and on a qualified `super` (`x.super::m`) with its expression printer too, but jeer defers `a.@A(super::m) b();` and `a.@A(x.super::m) b();` where GJF rejects each with an AssertionError; oracle fixtures first

## Done when
- Oracle fixtures of calls on segments whose annotation values are a reference on `super` and on a qualified `super` are added in a fixtures commit first, and pass, each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- `a.@A(super::m) b();` and `a.@A(x.super::m) b();` are not deferred
- Every fixture and the dev corpus pass
