# Reject field, local and enhanced-for variable types that start with `var` and have selects, as GJF does

Bounded context: `gjf` (`src/gjf/`). Found in the review of task 168b8f5d, which ports GJF's `isVar` check (JavaInputAstVisitor 3819-3831) to formal parameters and record components in `typed_parameter`. Fields, local variables and enhanced-for variables reach GJF's declareOne too, but jeer prints them through other paths than the catch parameter of task 168b8f6a (`typed_declared`): `variables`, `typed_declare_one` with `local_type` (whose `var` arm takes only the lone type `var`), and `declare_one` for the enhanced-for variable. Sorted after task 168b8f6a, which adds fixtures of the same check on the catch parameter, ported to `typed_declared` by task 168b8f5e3.

GJF's declareOne prints only `var` when the first token of the type is `var` (and the name is not `var`), so its token check fails on the name against the type's next token. Checked with `scripts/oracle.sh gjf`, JDK 25, and `jeer --stdin --profile gjf`:
- `class A {\n  var.x a;\n}\n`: oracle `L1 google-java-format(google-java-format) error: expected token: '.'; generated a instead`; jeer formats it unchanged
- `class A {\n  void m() {\n    var.x a;\n  }\n}\n`: oracle `L2 google-java-format(google-java-format) error: expected token: '.'; generated a instead`; jeer formats it unchanged
- `class A {\n  void m() {\n    for (var.x a : b) {}\n  }\n}\n`: oracle `L3 google-java-format(google-java-format) error: expected token: '.'; generated a instead`; jeer formats it unchanged

## Done when
- jeer refuses each case above with the oracle's message, in rejected fixtures added in a fixtures commit first, skipped, with rows in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- A variable of type `var.x` named `var` keeps formatting as it does now, as GJF's `isVar` does not hold for it
- Every fixture and the dev corpus pass
