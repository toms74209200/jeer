# Accept annotated type tests with type arguments after their brackets

Bounded context: `parser` (`src/parser/`). Found by task 168b4e3e. Reporting javac's crash on `x instanceof @B B<T>[]::m` needs javac's Pretty in the parser and is split into task 168b8b1.

javac's parser accepts a type test whose leading annotations come before a type with type arguments after its brackets (`x instanceof @B B[]<T>`, `x instanceof @B B[]<T>.x`), and crashes in TreeInfo.typeIn on one whose type ends in a method reference (`x instanceof @B B<T>[]::m`: `LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: B<T>[]::m (...)`, checked on the oracle). jeer's parser refuses all three at the `@` with `illegal start of expression` (`TypeTestTarget` in `src/parser/instanceof.rs`, the `PatternModifiers::Annotated` arm with `arguments: Some(_)` or `referenced: Some(_)`). In a statement GJF then fails with `did not generate token "@"` on the first two (reject-instanceof-annotation-array-type-arguments, reject-instanceof-annotation-array-type-arguments-select), which task 168b8g reproduces once this task is done; in a segment call annotation value GJF fails with its AssertionError (`a.@A(x instanceof B @B []<T>) b (...)`), task 168b8c.

## Done when
- The parser accepts `x instanceof @B B[]<T>` and `x instanceof @B B[]<T>.x` as a type test, with a small test of each in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`
- Every fixture and the dev corpus pass
