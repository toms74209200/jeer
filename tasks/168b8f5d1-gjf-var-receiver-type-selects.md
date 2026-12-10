# Reject a receiver parameter type that starts with `var` and has selects, as GJF does

Bounded context: `gjf` (`src/gjf/`). Found in task 168b8f5d, which ports GJF's `isVar` check (JavaInputAstVisitor 3819-3831) to formal parameters and record components but leaves receivers to the type arms of `typed_parameter`, as GJF passes a receiver through declareOne's `receiverExpression` and refuses it with another message.

javac's formalParameter keeps the type `var.x` (variableDeclaratorId, JavacParser 3895-3952, makes a ReceiverVarDef of `this`), so it reaches GJF, which prints `var` for the type and refuses the rest. Checked with `scripts/oracle.sh gjf`, JDK 25, and `jeer --stdin --profile gjf`:
- `class A { void m(var.x this) {} }`: oracle `L1 google-java-format(google-java-format) error: did not generate token "."`; jeer formats it unchanged

## Done when
- jeer refuses the case above with the oracle's message, in a rejected fixture added in a fixtures commit first, skipped, with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every fixture and the dev corpus pass
