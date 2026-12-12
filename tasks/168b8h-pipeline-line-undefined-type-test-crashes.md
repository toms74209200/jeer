# Report javac's crash on annotated referenced type tests at LINE_UNDEFINED

Bounded context: `pipeline` (`src/pipeline.rs`). Split from task 168b8, after the parser task 168b8b1, which reports javac's crash.

javac's insertAnnotationsToMostInner (JavacParser 5350-5357) calls TreeInfo.typeIn on an annotated type test whose type ends in a method reference, which throws an AssertionError, and GJF reports it without a line: `a instanceof @A B<T>[]::m` gives `LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: B<T>[]::m (...)` and `a instanceof @A B[].x[]::m` gives `LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: B[].x[]::m (...)` (checked on the oracle; fixtures reject-instanceof-annotation-generic-array-method-reference and reject-instanceof-annotation-array-select-array-method-reference), as do `a instanceof @A final B<T>[]::m` (fixture reject-instanceof-annotation-final-generic-array-method-reference) and `a instanceof @A final B<T>[]::m.x + c`, whose message is `Unexpected type tree: B<T>[]::m.x + c (...)` (fixture reject-instanceof-annotation-final-method-reference-operators), and `a.@A(x instanceof @B B<T>[]::m) b();` (fixture reject-annotated-segment-call-annotation-annotated-generic-array-method-references, from task 168b8c; gjf's message table cannot hold it, as the parser rejects it before gjf). jeer has no rejection without a line yet: `Located` (`src/pipeline.rs`) always places an offset or a line and column.

## Done when
- The pipeline reports a rejection without a line as `LINE_UNDEFINED`, and the five fixtures above pass with the oracle's message, each with a row in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every fixture and the dev corpus pass
