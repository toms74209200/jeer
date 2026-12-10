# Check annotated argued array type tests in segment call annotation values

Bounded context: `gjf` (`src/gjf/`). Found by task 168b4e3e, after task 168b8b, whose parser accepts these type tests, task 168b8b1, whose parser reports javac's crash, and task 168b8b3, whose parser's printer, which gjf reads since task 168b8b0b, prints these type tests' leading annotations.

Task 168b4e3e prints a type test's leading annotations inside its type as javac's insertAnnotationsToMostInner does when selects follow the type (`a.@A(x instanceof @B B[].x) b();` fails with `a.@A(x instanceof B @B [].x) b (...)`). With type arguments after the brackets the annotations go onto the type under them too, so `a.@A(x instanceof @B B[]<T>) b();` and `a.@A(x instanceof @B B[]<T>.x) b();` fail with `a.@A(x instanceof B @B []<T>) b (...)` and `a.@A(x instanceof B @B []<T>.x) b (...)` (checked on the oracle), while `a.@A(x instanceof @B B<T>[]::m) b();` fails in javac's parser (task 168b8b1). The printing is the parser's (task 168b8b3); this task pins gjf's messages with the oracle's fixtures.

## Done when
- Oracle fixtures of `x instanceof @B B[]<T>`, `x instanceof @B B[]<T>.x` and `x instanceof @B B<T>[]::m` in a segment call annotation value are added in a fixtures commit first, and pass, each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every fixture and the dev corpus pass
