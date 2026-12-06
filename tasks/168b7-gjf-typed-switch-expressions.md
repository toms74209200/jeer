# Format switch expressions from the typed tree

Bounded context: `gjf` (`src/gjf/`). Part of task 168b, after task 167r exposes the parser's expression types.

GJF's JavaInputAstVisitor over the new parser's types, as tasks 168a1 to 168a4 did for declarations and statements: each visit takes the construct's type, hands what it does not visit yet to the `Node` visitor by its token span, and runs on every fixture and the dev corpus from its first commit.

Switch expressions with their entries and yield statements (visitSwitchExpression), through the typed switch visit of task 168a4d.

The cases the first parser's visitor tasks held, oracle against it:
- GJF's token check on type arguments javac drops before a switch expression (task 165c): `return <T>switch (x) { default -> 1; };` passes javac's parser and GJF reports `did not generate token "<"`; the parser rejects them with `illegal start of expression` at `switch`, the oracle's line, until this task: then it drops them as javac does, the visitor reports the check, and reject-type-arguments-switch-expression-after-newline passes with GJF's message and line

## Done when
- Oracle fixtures for the cases above with no fixture yet are added in a fixtures task first, and the fixtures above pass with their skip markers deleted, each rejected one with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every switch expression the typed visitor reaches from its parent's type is visited from its own type, with no deferral: from the typed statements and declarations, and from the constructs the other tasks of 168b port; one inside a construct still handed to the `Node` visitor is reached when the task that ports that construct is done
- Every fixture and the dev corpus pass
