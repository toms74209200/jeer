# Reach the typed type visit from every type position

Bounded context: `gjf` (`src/gjf/`). Part of task 168b, after task 167r exposes the parser's expression types.

GJF's JavaInputAstVisitor over the new parser's types, as tasks 168a1 to 168a4 did for declarations and statements: each visit takes the construct's type, hands what it does not visit yet to the `Node` visitor by its token span, and runs on every fixture and the dev corpus from its first commit.

Task 168b1 visits a primitive or class type, its type arguments and wildcards, and its dimensions from the parser's `Type`, reached from a field's, a local's, a parameter's and a lambda parameter's type. The other type positions still hand their type to the `Node` visitor: a method's return type, a type parameter's bounds, a class's extends, implements and permits clauses, a method's throws clause, a catch parameter's union type and a cast's or a type test's type (casts and type tests with task 168b8). This task reaches the typed type visit from each. Since this task's first part, a class's extends and implements clauses, an interface's extends clause, an enum's implements clause, a type parameter's bounds and a method's throws clause reach it; a permits clause names classes, which go to the `Node` visitor as names. Left: a method's return type, whose visit already splits off the annotations GJF moves to the modifiers, and a catch parameter's union type, whose alternatives the parser holds as `Unrestricted`, a type whose field is private to the parser and so needs a parser task to expose it first.

## Done when
- Every type in those positions the typed visitor reaches from its parent's type is visited from its own type, with no deferral: from the typed statements and declarations, and from the constructs the other tasks of 168b port; one inside a construct still handed to the `Node` visitor is reached when the task that ports that construct is done
- Every fixture and the dev corpus pass
