# Add fixtures of annotated dimensions before the select of a dropped `var`-led pattern type named `var`

Bounded context: `gjf` (`src/gjf/`). Found in the review of task 168b8f6, which ports javac's dropped `var`-led pattern type to `DeclaredTree` (`src/gjf/visitor/declared.rs`). Sorted after task 168b8f6b, the last follow-up of the same `isVar` check.

When the pattern is named `var`, GJF's declareOne prints no type and maybeAddDims (JavaInputAstVisitor 3919-3965) looks ahead in the input for the `[]` after the name, stopping at an `@`. `typed_declared` ports this by keeping only the dimensions before the first annotated one (`split` on `dimension.annotations`), but no fixture checks that split against the oracle; the existing `reject-component-pattern-var-array-select` has no annotation. Each case wrapped in `class C {\n  void m() {\n    switch (o) {\n      ...\n    }\n  }\n}\n`, checked with `scripts/oracle.sh gjf`, JDK 25, and `jeer --stdin --profile gjf`:
- `case R(var @A [].x var) -> {}`: oracle `L4 google-java-format(google-java-format) error: expected token: '@'; generated ) instead`; jeer `4:14: expected token: '@'; generated ) instead`
- `case R(var[] @A [].x var) -> {}`: oracle `L4 google-java-format(google-java-format) error: expected token: '@'; generated ) instead`; jeer `4:14: expected token: '@'; generated ) instead`

jeer already matches the oracle on both.

## Done when
- A fixtures commit adds a rejected fixture for each case above
- Each fixture has a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every fixture and the dev corpus pass
