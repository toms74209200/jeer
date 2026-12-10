# Reject a pattern type that starts with `var` and has selects, as GJF does

Bounded context: `gjf` (`src/gjf/`). Found in the review of task 168b8f4, which reads a pattern's type with selects; sorted after task 168b8f5e3, the last of the staged tasks that replaced task 168b8f5. Task 168b8f7 (parser) is staged after this one.

javac's parsePattern (JavacParser 976-) sets the pattern's type to null whenever its first token is the identifier `var` (`boolean var = token.kind == IDENTIFIER && token.name() == names.var; ... if (var) e = null;`), whatever selects or brackets follow it. GJF then prints `var` for the dropped type and fails its token check on the next token. jeer's gjf visitor prints the whole type instead, so it formats these cases where the oracle refuses them (each wrapped in `class C { void m() { switch (o) { ... } } }`, checked with `scripts/oracle.sh gjf`, JDK 25, and `jeer --stdin --profile gjf`):
- `case var.x y -> {}`: oracle `L1 google-java-format(google-java-format) error: expected token: '.'; generated y instead`; jeer formats it as `case var.x y -> {}`
- `case R(var.x y) -> {}`: oracle `expected token: '.'; generated y instead` (L1); jeer formats it unchanged
- `case R(var[].x y) -> {}`: oracle `expected token: '['; generated y instead` (L1); jeer formats it unchanged
- `case var.x(int y) -> {}`: oracle `expected token: 'var'; generated ( instead` (L1), a record pattern with no deconstructor type; jeer formats it unchanged

The casts with the same types are not patterns and pass javac's parseType unchanged: `v = (var[].x) a;`, `v = (A & var[].x) a;` and `v = (var.x) a;` are formatted unchanged by both the oracle and jeer, so they need no change.

## Done when
- jeer refuses each case above with the oracle's message, each in a rejected fixture added in a fixtures commit first, skipped, with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- The casts above still format unchanged
- Every fixture and the dev corpus pass
