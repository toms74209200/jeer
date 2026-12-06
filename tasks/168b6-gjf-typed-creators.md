# Format creators from the typed tree

Bounded context: `gjf` (`src/gjf/`). Part of task 168b, after task 167r exposes the parser's expression types.

GJF's JavaInputAstVisitor over the new parser's types, as tasks 168a1 to 168a4 did for declarations and statements: each visit takes the construct's type, hands what it does not visit yet to the `Node` visitor by its token span, and runs on every fixture and the dev corpus from its first commit.

Class instance creations with their anonymous class bodies, array creations and array initializers (visitNewClass, visitNewArray, visitArrayInitializer); an anonymous class body's members go through the typed member visits of task 168a3.

The cases the first parser's visitor tasks held, oracle against it:
- an anonymous class body's fields go through the typed field visit once this visitor reaches the anonymous class: `new Object() { int @B [] x; }` still defers on the annotated dimension until then (found in the review of task 168a3b)
- an anonymous class body's methods go through the typed method visit once this visitor reaches the anonymous class: `new Object() { <T> @Q void m() {} }` still defers on the annotations after its type parameters until then (found in the review of task 168a3)

## Done when
- Oracle fixtures for the cases above with no fixture yet are added in a fixtures task first, and the fixtures above pass with their skip markers deleted, each rejected one with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every class instance creation, anonymous class body, array creation and array initializer the typed visitor reaches from its parent's type is visited from its own type, with no deferral: from the typed statements and declarations, and from the constructs the other tasks of 168b port; one inside a construct still handed to the `Node` visitor is reached when the task that ports that construct is done
- Every fixture and the dev corpus pass
