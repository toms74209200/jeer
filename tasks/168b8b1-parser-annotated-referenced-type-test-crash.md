# Report javac's crash on annotated type tests ending in a method reference

Bounded context: `parser` (`src/parser/`). Split from task 168b8b, whose acceptance of annotated argued array type tests did not need it.

javac's term2Rest (JavacParser 1252-1266) calls insertAnnotationsToMostInner on a type test without a pattern whose leading annotations are present, and its loops (JavacParser 5356, 5370-5379) call TreeInfo.typeIn on the type, which throws an AssertionError on a type that ends in a method reference. GJF reports it without a line, with the tree printed by javac's Pretty: `x instanceof @B B<T>[]::m` gives `LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: B<T>[]::m (...)` (fixture reject-instanceof-annotation-generic-array-method-reference). jeer's parser refuses it at the `@` with `illegal start of expression` (the `PatternModifiers::Annotated` arm with `referenced: Some(_)` of `TypeTestTarget` in `src/parser/instanceof.rs`).

The message needs Pretty's text of the whole tree, which the parser does not print yet: Pretty spaces type arguments and operators (`@A B<T,U>[]::<V>m` gives `B<T, U>[]::<V>m`, `@A B<T>[]::m.n(a+b)[0]` gives `B<T>[]::m.n(a + b)[0]`, `@A B<T>[]::m++` gives `B<T>[]::m++`, `@A B<T>[] @C []::m` gives `B<T>[] @C []::m`, `@A B<T>.@C D[]::m` gives `B<T>.@C D[]::m`, `@A B[]<T>[]::m` gives `B[]<T>[]::m`, all checked on the oracle), and the selectors after the reference hold any expression. gjf prints these trees for its own AssertionError messages (`src/gjf/visitor/pretty.rs`); the parser needs a printer of its own, or the printer moved into the parser in staged tasks (docs/development.md §8.7), cut before this one is taken if it does not fit one PR.

## Done when
- The parser reports javac's crash for `x instanceof @B B<T>[]::m` with the oracle's message (`Unexpected type tree: B<T>[]::m (...)`) at the token after the type, where javac's parser stands when it throws, with a small test in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`
- Every fixture and the dev corpus pass
