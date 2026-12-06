# Format primaries from the typed tree

Bounded context: `gjf` (`src/gjf/`). Part of task 168b, after task 167r exposes the parser's expression types.

GJF's JavaInputAstVisitor over the new parser's types, as tasks 168a1 to 168a4 did for declarations and statements: each visit takes the construct's type, hands what it does not visit yet to the `Node` visitor by its token span, and runs on every fixture and the dev corpus from its first commit.

Literals, names, parenthesized expressions, `this` and `super` (visitLiteral, visitIdentifier, visitParenthesized); class literals and array access are selectors, task 168b4's.

The cases the first parser's visitor tasks held, oracle against it:
- GJF's token check on a negative literal with a comment after its `-` (task 167a, checked on the oracle): javac's term3 reads `-` and a decimal integer literal as one negative literal, which the parser reads as javac does since task 167a, and GJF's visitLiteral strips the `-` from the literal's source and emits the rest as one token, so `long x = - /*c*/ 3;` fails its token check (`expected token: '3'; generated /*c*/ 3 instead`), where jeer formats it; reject-negative-literal-after-comment

## Done when
- Oracle fixtures for the cases above with no fixture yet are added in a fixtures task first, and the fixtures above pass with their skip markers deleted, each rejected one with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every literal, name, parenthesized expression, `this` and `super` the typed visitor reaches from its parent's type is visited from its own type, with no deferral: from the typed statements and declarations, and from the constructs the other tasks of 168b port; one inside a construct still handed to the `Node` visitor is reached when the task that ports that construct is done
- Every fixture and the dev corpus pass
