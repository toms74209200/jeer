# Reject the remaining pattern types that start with `var` and have selects, as GJF does

Bounded context: `gjf` (`src/gjf/`). Found in the review of task 168b8f4, which reads a pattern's type with selects; sorted after task 168b8f5e4, the fixtures follow-up of task 168b8f5e3. Task 168b8f6a (the catch parameter fixtures) and task 168b8f7 (parser) are staged after this one.

javac's parsePattern (JavacParser 976-) sets the pattern's type to null whenever its first token is the identifier `var` (`boolean var = token.kind == IDENTIFIER && token.name() == names.var; ... if (var) e = null;`), whatever selects or brackets follow it and whatever the binding is named. GJF then prints `var` for the dropped type and fails its token check on the next token. Task 168b8f5e3 ported GJF's declareOne `isVar` check into `typed_declared`, which `typed_binding` uses, so jeer now refuses the binding patterns whose name is not `var`. It still differs where javac's rule and `isVar` part: a binding named `var` (`named_var` keeps the check off) and a record pattern, whose type does not go through `typed_declared`.

Each case wrapped in `class C {\n  void m() {\n    switch (o) {\n      ...\n    }\n  }\n}\n`, checked with `scripts/oracle.sh gjf`, JDK 25, and `jeer --stdin --profile gjf`.

Already matching (jeer refuses with the oracle's message):
- `case var.x y -> {}`: oracle `L4 google-java-format(google-java-format) error: expected token: '.'; generated y instead`; jeer `4:12: expected token: '.'; generated y instead`
- `case R(var.x y) -> {}`: oracle `L4 ... expected token: '.'; generated y instead`; jeer `4:14: expected token: '.'; generated y instead`
- `case R(var[].x y) -> {}`: oracle `L4 ... expected token: '['; generated y instead`; jeer `4:14: expected token: '['; generated y instead`

Still differing (jeer formats each unchanged):
- `case var.x(int y) -> {}`: oracle `L4 google-java-format(google-java-format) error: expected token: 'var'; generated ( instead`, a record pattern with no deconstructor type
- `case var.x var -> {}`: oracle `L4 google-java-format(google-java-format) error: expected token: '.'; generated - instead`
- `case R(var.x var) -> {}`: oracle `L4 google-java-format(google-java-format) error: expected token: '.'; generated ) instead`
- `case R(var[].x var) -> {}`: oracle `L4 google-java-format(google-java-format) error: expected token: '.'; generated ) instead`

The casts with the same types are not patterns and pass javac's parseType unchanged: `v = (var[].x) a;`, `v = (A & var[].x) a;` and `v = (var.x) a;` are formatted unchanged by both the oracle and jeer, so they need no change.

## Done when
- The three matching cases each have a rejected fixture, added in a fixtures commit first, with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- jeer refuses each still-differing case with the oracle's message, each in a rejected fixture added in a fixtures commit first, skipped, with the same rows
- A lambda, catch or other parameter named `var` keeps formatting as it does now, as only patterns drop a `var`-led type
- The casts above still format unchanged
- Every fixture and the dev corpus pass
