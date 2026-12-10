# Add fixtures of generic var-led lambda parameter types

Bounded context: `gjf` (`src/gjf/`). Found in the review of task 168b8f5e3, which ports GJF's declareOne `isVar` check into `typed_declared` for explicit lambda parameters; sorted right after it. Its `DeclaredHead::Type` var arm now takes a base `var` with type arguments, members or dimensions too, but its fixtures cover only `var.x` and `var[].x`.

GJF's declareOne prints only `var` when the first token of the type is `var` (and the name is not `var`), so its token check fails on the name against the type's next token; for a name `var`, `named_var` sends the type to the full-type path. Each case wrapped in `class A {\n  void m() {\n    ...\n  }\n}\n`, checked with `scripts/oracle.sh gjf`, JDK 25, and `jeer --stdin --profile gjf`:
- `F f = (var<T> a) -> {};`: oracle `L3 google-java-format(google-java-format) error: expected token: '<'; generated a instead`; jeer `3:11: expected token: '<'; generated a instead`
- `F f = (var<T> var) -> {};`, `F f = (var<T>[] var) -> {};`, `F f = (var<T>.x var) -> {};` and `F f = (var.x[] var) -> {};`: the oracle and jeer both format them unchanged

`F f = (var[] var) -> {};` does not reach `named_var`: the oracle and jeer both refuse it with `'var' is not allowed as an element type of an array` (L1 on one line), already guarded by the reject-lambda-var-array-parameter fixtures.

## Done when
- A fixtures commit first adds a rejected fixture for `(var<T> a)` and one formatted fixture holding the four lambdas named `var` above
- The rejected fixture has rows in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`, and the formatted fixture a row in `when_format_with_oracle_fixtures_then_returns_what_google_java_format_returns`
- Every fixture and the dev corpus pass
