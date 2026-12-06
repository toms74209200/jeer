# Report GJF's token check on type arguments before a switch expression

Bounded context: `gjf` (`src/gjf/`), with the parser reading the form first in a parser task.

Split from task 168b7, which visits switch expressions from the typed tree: this case needs two things that task did not have, the parser dropping the type arguments as javac does, and GJF's sync check (OpsBuilder.sync's `did not generate token "..."` when the input position passes a token never written), which jeer's builder reports since this task's first part. The parser reads `<T>switch` as javac does since this task's second part, a parser change of its own, as a task changes one context: jeer then reports the dropped `<` with the token check's `expected token: '<'; generated switch instead` at line 3, where GJF reports line 4, until the visitor syncs a switch expression at its keyword, the start of javac's node.

The case, oracle against the first parser's visitor:
- GJF's token check on type arguments javac drops before a switch expression (task 165c): `return <T>switch (x) { default -> 1; };` passes javac's parser and GJF reports `did not generate token "<"`; the parser rejects them with `illegal start of expression` at `switch`, the oracle's line, until this task: then it drops them as javac does, the visitor reports the check, and reject-type-arguments-switch-expression-after-newline passes with GJF's message and line

## Done when
- The parser reads `<T>switch` as javac does, dropping the type arguments, in a parser task first, with a small test of its tree
- The builder reports GJF's sync check, and reject-type-arguments-switch-expression-after-newline passes with GJF's message and line, with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every fixture and the dev corpus pass
