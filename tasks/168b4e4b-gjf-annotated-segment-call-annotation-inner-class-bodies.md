# Print inner class creations with a body in segment call annotation values

Bounded context: `gjf` (`src/gjf/`). Found by task 168b4e4.

Task 168b4e4 prints an inner class creation after an expression among an annotation's values in GJF's AssertionError of a call on an annotated segment (`x().new Y()`), as javac's Pretty visitNewClass does, but defers one with a class body. Pretty prints the body after the arguments (visitNewClass's `tree.def != null` branch, through printBlock of the class's members), and the oracle cuts the message inside it: `a.@A(x().new Y() {}) b();` fails with `a.@A(x().new Y(){ (...)` (checked on the oracle). jeer defers it (`when_format_with_constructs_of_later_tasks_then_returns_deferred`); oracle fixtures first

## Done when
- Oracle fixtures of calls on segments whose annotation values are inner class creations with an empty body and with members are added in a fixtures commit first, and pass, each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- `a.@A(x().new Y() {}) b();` is no longer a case of `when_format_with_constructs_of_later_tasks_then_returns_deferred`
- Every fixture and the dev corpus pass
