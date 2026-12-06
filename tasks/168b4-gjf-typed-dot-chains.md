# Format dot chains and calls from the typed tree

Bounded context: `gjf` (`src/gjf/`). Part of task 168b, after task 167r exposes the parser's expression types.

GJF's JavaInputAstVisitor over the new parser's types, as tasks 168a1 to 168a4 did for declarations and statements: each visit takes the construct's type, hands what it does not visit yet to the `Node` visitor by its token span, and runs on every fixture and the dev corpus from its first commit.

Field accesses, method calls and their arguments (visitMemberSelect, visitMethodInvocation, visitDotWithPrefix and the dot chain rules, argument hugging, tabular arguments, format strings), and term3Rest's selectors after a primary, among them class literals, array access (visitArrayAccess) and method references (visitMemberReference, moved here from task 168b5, as a method reference is a selector after its qualifier).

The cases the first parser's visitor tasks held, oracle against it:
- an annotated method reference qualifier: visitAnnotatedType's expression arm joins `@A "s"::length` and the rest (157g; the annotated-*-method-reference-after-newline fixtures), and its member select and array type arms fail GJF's token check with `did not generate token "@"` on `@A int[]::new`, `@A a.b::m`, `@A B<C>.D::m`, `@A B<C>[]::new`, `@A B.this::m` and `@A B.super::m` (157f, no fixture yet)
- an annotated select in an expression, `a.` then `@A` then `B.c();` (157h; annotated-qualified-statement-*)
- GJF's token check on term3Rest's dropped annotations (task 164d and its review, checked on the oracle): javac's term3Rest reads annotations before `[`, `.` and `::` and drops them, so these pass javac and fail GJF's token check (`expected token: '@'; generated [ instead`, `... generated : instead`) at the unconsumed `@`: `x = f() @A [0];`, `x = f() @A ::g;`, `x = a[0] @A [1];`, `x = a.b[0] @A [1];`, `x = f()[0] @A [1];`, `x = this @A [0];`, `x = new A() @A [0];`, `x = int.class @A [0];`, `x = a.b() @A [0];`, `x = "s" @A ::length;`, `x = (a) @A ::m;`, `a.@A b[0] @B [1] = 1;`, and `x = f() @A` with `[0];` on the next line. jeer's parser rejects term3Rest's annotations at the `@` (`illegal start of expression`, the oracle's line) until the visitor reproduces the check: then the parser drops them as javac does, the visitor reports GJF's message at the unconsumed `@`, and reject-annotation-before-{index,method-reference} report GJF's message
- GJF's AssertionError on a call made on an annotated segment (task 164d's review, checked on the oracle): `a.@A b();`, `a.@A b().c();` and `a.@A b.c.@D e();` fail GJF with `java.lang.AssertionError: a.@A b (...)` (the segments up to the call), where jeer formats them; oracle fixtures first

## Done when
- Oracle fixtures for the cases above with no fixture yet are added in a fixtures task first, and the fixtures above pass with their skip markers deleted, each rejected one with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every select, call, argument list and method reference the typed visitor reaches from its parent's type is visited from its own type, with no deferral: from the typed statements and declarations, and from the constructs the other tasks of 168b port; one inside a construct still handed to the `Node` visitor is reached when the task that ports that construct is done
- Every fixture and the dev corpus pass
