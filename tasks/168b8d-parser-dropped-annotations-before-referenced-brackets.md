# Accept type tests that drop annotations before the brackets of a method reference

Bounded context: `parser` (`src/parser/`). Split from task 168b8, whose oracle check found these cases refused by the parser, not by GJF's visit.

javac's term3Rest (JavacParser 1809-1826) reads the annotations before a type's brackets, and when `::` follows the brackets it continues to the method reference without wrapping the type in them: the annotations are dropped. So `a instanceof B<T> @A []::m` and `a instanceof B<T>.C @A []::m` pass javac's parser, and GJF's token check fails on the dropped `@` with `L3 google-java-format(google-java-format) error: expected token: '@'; generated : instead` (checked on the oracle; fixtures reject-instanceof-generic-annotated-array-method-reference and reject-instanceof-member-annotated-array-method-reference). jeer's parser refuses both at the `@` with `illegal start of expression` (3:27 and 3:29: the `reference` closure of `TypeTestTarget` in `src/parser/instanceof.rs`, which refuses a dropped annotation before `::`).

javac's crash in TreeInfo.typeIn on an annotated type test whose type ends in a method reference after selects (`a instanceof @A B[].x[]::m`) needs the printer of task 168b8b1, which reports it.

## Done when
- The parser accepts `a instanceof B<T> @A []::m` and `a instanceof B<T>.C @A []::m` as a type test over a method reference, dropping the annotations before the brackets as term3Rest does, with a small test of each in `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error`
- Every fixture and the dev corpus pass
