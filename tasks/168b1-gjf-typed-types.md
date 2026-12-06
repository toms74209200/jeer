# Format types from the typed tree

Bounded context: `gjf` (`src/gjf/`). Part of task 168b, after task 167r exposes the parser's expression types.

GJF's JavaInputAstVisitor over the new parser's types, as tasks 168a1 to 168a4 did for declarations and statements: each visit takes the construct's type, hands what it does not visit yet to the `Node` visitor by its token span, and runs on every fixture and the dev corpus from its first commit.

Types wherever they stand (visitAnnotatedType's arms, visitPrimitiveType, visitArrayType, visitParameterizedType, visitWildcard, visitUnionType and visitIntersectionType): a declaration's, a parameter's, a cast's and a type test's type, type arguments and bounds.

The cases the first parser's visitor tasks held, oracle against it:
- an annotated `void` or primitive type joined as an annotated primitive (157e): the void-*-annotated-* fixtures, and with no fixture yet `<T extends` then `@A void>`, `new B<` then `@A void>()`, `instanceof` then `@A void`, `(@A void & B) y`, `(A & @B @C void) y`, `(@A` then `int) y` and `(A &` then `@B int) y`

## Done when
- Oracle fixtures for the cases above with no fixture yet are added in a fixtures task first, and the fixtures above pass with their skip markers deleted, each rejected one with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every type the typed visitor reaches from its parent's type is visited from its own type, with no deferral: from the typed statements and declarations, and from the constructs the other tasks of 168b port; one inside a construct still handed to the `Node` visitor is reached when the task that ports that construct is done
- Every fixture and the dev corpus pass
