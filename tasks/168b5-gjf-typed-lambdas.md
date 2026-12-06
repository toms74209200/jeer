# Format lambdas and method references from the typed tree

Bounded context: `gjf` (`src/gjf/`). Part of task 168b, after task 167r exposes the parser's expression types.

GJF's JavaInputAstVisitor over the new parser's types, as tasks 168a1 to 168a4 did for declarations and statements: each visit takes the construct's type, hands what it does not visit yet to the `Node` visitor by its token span, and runs on every fixture and the dev corpus from its first commit.

Lambdas with their parameters and bodies, and method references (visitLambdaExpression, visitMemberReference).

The cases the first parser's visitor tasks held, oracle against it:
- an annotated method reference qualifier: visitAnnotatedType's expression arm joins `@A "s"::length` and the rest (157g; the annotated-*-method-reference-after-newline fixtures), and its member select and array type arms fail GJF's token check with `did not generate token "@"` on `@A int[]::new`, `@A a.b::m`, `@A B<C>.D::m`, `@A B<C>[]::new`, `@A B.this::m` and `@A B.super::m` (157f, no fixture yet)
- a lambda's annotated varargs parameter: `(String @A` then `... xs) -> {}` joins as a method's does (157ca; lambda-annotated-varargs-parameter-*), moved here from task 168a3a as a lambda is an expression

## Done when
- Oracle fixtures for the cases above with no fixture yet are added in a fixtures task first, and the fixtures above pass with their skip markers deleted, each rejected one with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every lambda and method reference the typed visitor reaches from its parent's type is visited from its own type, with no deferral: from the typed statements and declarations, and from the constructs the other tasks of 168b port; one inside a construct still handed to the `Node` visitor is reached when the task that ports that construct is done
- Every fixture and the dev corpus pass
