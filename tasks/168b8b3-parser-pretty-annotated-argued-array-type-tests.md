# Print annotated argued array type tests as javac's Pretty does in the parser

Bounded context: `parser` (`src/parser/`). Split from task 168b8c (found by task 168b4e3e), after tasks 168b8b0a-168b8b0b, which move gjf's printer into the parser (`src/parser/pretty.rs`).

Task 168b4e3e printed a type test's leading annotations inside its type as javac's insertAnnotationsToMostInner does when selects follow the type (`a.@A(x instanceof @B B[].x) b();` fails with `a.@A(x instanceof B @B [].x) b (...)`); that printing is now the parser's (the `Operation::TypeTest` arm of the printer in `src/parser/pretty.rs`). It leaves its TYPEAPPLY loop: with type arguments after the brackets the annotations go onto the type under them too, so `a.@A(x instanceof @B B[]<T>) b();` and `a.@A(x instanceof @B B[]<T>.x) b();` fail with `a.@A(x instanceof B @B []<T>) b (...)` and `a.@A(x instanceof B @B []<T>.x) b (...)` (checked on the oracle). The printer prints them so; gjf's fixtures of these messages follow in task 168b8c.

## Done when
- `String::try_from(Printing(..))` prints the annotation of `a.@A(x instanceof @B B[]<T>) b();` as `@A(x instanceof B @B []<T>)` and that of `a.@A(x instanceof @B B[]<T>.x) b();` as `@A(x instanceof B @B []<T>.x)`, each with a row in the small test table of `src/parser/pretty.rs`, and every production line the task adds runs in a small test
- Every fixture and the dev corpus pass
