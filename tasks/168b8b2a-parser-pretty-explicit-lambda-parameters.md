# Print explicit lambda parameters in javac's crash message

Bounded context: `parser` (`src/parser/`). Found by task 168b8b2, after it.

Task 168b8b2 prints lambdas with implicit parameters in the parser's printer (`src/parser/pretty.rs`), but leaves `Unprinted` a lambda whose parameters are explicit (`Parameters::Explicit` with parameters listed), so the crash of an annotated type test ending in a method reference keeps its refusal at the `@` for it. javac's Pretty.visitLambda prints explicit parameters with visitVarDef (modifiers, the type, varargs as `T... y`) and, when every parameter is declared `var`, as implicit names. The oracle gives `x = a instanceof @A B<T>[]::m.n((int x) -> x);` `Unexpected type tree: B<T>[]::m.n((int x)->x) (...)`, `...m.n((var x) -> x)` `Unexpected type tree: B<T>[]::m.n((x)->x) (...)` and `...m.n((final int x, String... y) -> x)` `Unexpected type tree: B<T>[]::m.n((final int x, String... y)->x) (...)` (each `LINE_UNDEFINED google-java-format(java.lang.AssertionError)`, checked on the oracle).

gjf reads the same printer through `Printing`: `a.@A((int x) -> x) b();` is rejected by the oracle with `java.lang.AssertionError: a.@A((int x)->x) b (...)`, so gjf's `when_format_with_constructs_of_later_tasks_then_returns_deferred` needs another construct the printer leaves `Unprinted`.

## Done when
- The parser reports javac's crash for each case above with the oracle's message, each with a row in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`
- Every fixture and the dev corpus pass
