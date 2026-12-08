# Reject annotated argued and referenced array type tests in segment call annotation values

Bounded context: `gjf` (`src/gjf/`). Found by task 168b4e3e.

Task 168b4e3e prints a type test's leading annotations inside its type as javac's insertAnnotationsToMostInner does, so `a.@A(x instanceof @B B[].x) b();` fails with GJF's AssertionError `a.@A(x instanceof B @B [].x) b (...)`. Two shapes of that type test still stop at jeer's parser, which refuses them at the `@` (`illegal start of expression`) until task 168b8 reproduces GJF's failures on them in a statement:
- type arguments after the brackets: `a.@A(x instanceof @B B[]<T>) b();` and `a.@A(x instanceof @B B[]<T>.x) b();`, where the oracle reports the AssertionError at L3 (`a.@A(x instanceof B @B []<T>) b (...)`, checked on the oracle), which the typed annotation value printer already prints once the parser accepts them (the `arguments` arm of its guard)
- a method reference: `a.@A(x instanceof @B B<T>[]::m) b();`, where javac's TreeInfo.typeIn throws (`LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: B<T>[]::m (...)`, checked on the oracle) before GJF runs

## Done when
- Oracle fixtures of both shapes in a segment call annotation value are added in a fixtures commit first, and pass, each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every fixture and the dev corpus pass
