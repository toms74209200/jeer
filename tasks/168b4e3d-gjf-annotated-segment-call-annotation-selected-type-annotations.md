# Check annotations before the dot of a selected type argument in a segment call cast

Bounded context: `gjf` (`src/gjf/`). Split from task 168b4e3a.

Task 168b4e3a prints casts to any type in GJF's AssertionError of a call on an annotated segment, and `argument_type` (`src/gjf/visitor/pretty.rs`) does not print `Selected::annotations`, the annotations javac's term3Rest drops before a `.` of a selected type argument. Only that reading of javac backs it: the fixture `reject-annotated-segment-call-annotation-selected-type-argument-casts` covers annotations after the dot (`A[].@B x`), not before it (`a.@A((List<int[] @B .x>) x) b();`), so no oracle output checks it; oracle fixtures first

## Done when
- An oracle fixture of a cast to a type argument selected after annotations before its dot (`a.@A((List<int[] @B .x>) x) b();` or what the oracle accepts of that shape) is added in a fixtures commit first, and passes, with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every fixture and the dev corpus pass
