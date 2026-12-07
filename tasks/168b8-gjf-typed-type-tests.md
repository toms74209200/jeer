# Format casts, type tests and patterns from the typed tree

Bounded context: `gjf` (`src/gjf/`). Part of task 168b, after task 167r exposes the parser's expression types.

GJF's JavaInputAstVisitor over the new parser's types, as tasks 168a1 to 168a4 did for declarations and statements: each visit takes the construct's type, hands what it does not visit yet to the `Node` visitor by its token span, and runs on every fixture and the dev corpus from its first commit.

Casts and type tests with their patterns (visitTypeCast, visitInstanceOf, the patterns of visitCase's labels). Since this task's first part, a cast and a type test against a plain type reach the typed type visit; left are a type test with modifiers or with the forms TestedType keeps for a selected or referenced type, its patterns (a binding, a record pattern, `_`), and the cases below. Split from task 168b3, which ported unary, binary, conditional and assignment expressions: the typed operator visit hands a cast and a type test to the `Node` visitor until this task.

The cases the first parser's visitor tasks held, oracle against it:
- GJF's token check on a type test's dropped annotations (task 164cb's review, checked on the oracle): javac drops the modifiers' annotations of `a instanceof @A B[].x` and the annotations before term3Rest's `.` in `a instanceof B[].x @A() .y` and `@A(1) .y`, so GJF fails with `did not generate token "@"` and `expected token: '@'; generated . instead`, where jeer formats them or reports `illegal start of type` after its cleanups turn `@A()` into `@A`; oracle fixtures first
- GJF's failures on a type test's type that term3Rest turns into a method reference, or that takes type arguments after its brackets (task 167b, checked on the oracle). These pass javac's parser, and jeer's parser refuses them at the `@` (`illegal start of expression`, the oracle's line) until this visitor reproduces GJF's failure:
  - javac drops the annotations before the brackets that `::` follows: `a instanceof B<T> @A []::m` and `a instanceof B<T>.C @A []::m` (`expected token: '@'; generated : instead`)
  - an annotated type test whose type ends in a method reference: `a instanceof @A B<T>[]::m` and `a instanceof @A B[].x[]::m` (`java.lang.AssertionError: Unexpected type tree: ...`, LINE_UNDEFINED)
  - an annotated type test with type arguments after its brackets: `a instanceof @A B[]<T>` and `a instanceof @A B[]<T>.x` (`did not generate token "@"`)
  - fixtures: reject-instanceof-generic-annotated-array-method-reference, reject-instanceof-member-annotated-array-method-reference, reject-instanceof-annotation-generic-array-method-reference, reject-instanceof-annotation-array-select-array-method-reference, reject-instanceof-annotation-array-type-arguments and reject-instanceof-annotation-array-type-arguments-select
- a type test against an annotated `void` (task 168b12, which visits annotated types from the typed type visit): the typed operator visit still scans `TestedType::Void`, so `instanceof` then `@A void` is deferred (void-instanceof-annotated-after-newline); it passes once the type test's `void` reaches the typed type visit
- GJF's token check on modifiers javac drops before an underscore pattern (task 165ca): `case R(final _)` passes javac's parser (parsePattern's AnyPattern drops optFinal's modifiers) and GJF reports `expected token: 'final'; generated _ instead`; the parser rejects them at the underscore, the oracle's line, until this task: then it drops them as javac does, the visitor reports the check, and reject-case-final-underscore-component passes with GJF's message and line

## Done when
- Oracle fixtures for the cases above with no fixture yet are added in a fixtures task first, and the fixtures above pass with their skip markers deleted, each rejected one with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every cast, type test and pattern the typed visitor reaches from its parent's type is visited from its own type, with no deferral: from the typed statements and declarations, and from the constructs the other tasks of 168b port; one inside a construct still handed to the `Node` visitor is reached when the task that ports that construct is done
- Every fixture and the dev corpus pass
