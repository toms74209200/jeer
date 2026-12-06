# Format array creations and initializers from the typed tree

Bounded context: `gjf` (`src/gjf/`). Part of task 168b, after task 167r exposes the parser's expression types.

GJF's JavaInputAstVisitor over the new parser's types, as tasks 168a1 to 168a4 did for declarations and statements: each visit takes the construct's type, hands what it does not visit yet to the `Node` visitor by its token span, and runs on every fixture and the dev corpus from its first commit.

Array creations and array initializers (visitNewArray, visitArrayInitializer, with its tabular rows). Split from task 168b6, which ported class instance creations with their anonymous class bodies: the typed creator visit hands an array creation to the `Node` visitor until this task, and so do the declarations for an array initializer.

## Done when
- Every array creation and array initializer the typed visitor reaches from its parent's type is visited from its own type, with no deferral: from the typed statements and declarations, and from the constructs the other tasks of 168b port; one inside a construct still handed to the `Node` visitor is reached when the task that ports that construct is done
- Every fixture and the dev corpus pass
