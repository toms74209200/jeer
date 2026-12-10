# Visit the type tests and patterns the parser accepts after task 168b8

Bounded context: `gjf` (`src/gjf/`). Split from task 168b8, after the parser tasks 168b8b, 168b8d, 168b8e and 168b8f4 (staged by 168b8f1-168b8f3), which accept the cases below.

Task 168b8 visits every type test the parser accepts from its type. These cases pass javac's parser, and GJF formats them or fails its token check, but jeer's parser refuses them until the tasks above (each case was checked on the oracle):
- annotations javac's term3Rest drops before the brackets that `::` follows (task 168b8d): `x = a instanceof B<T> @A []::m;` and `x = a instanceof B<T>.C @A []::m;` fail with `L3 google-java-format(google-java-format) error: expected token: '@'; generated : instead` (reject-instanceof-generic-annotated-array-method-reference, reject-instanceof-member-annotated-array-method-reference)
- an annotated type test with type arguments after its brackets (task 168b8b): `x = a instanceof @A B[]<T>;` and `x = a instanceof @A B[]<T>.x;` fail with `L3 google-java-format(google-java-format) error: did not generate token "@"` (reject-instanceof-annotation-array-type-arguments, reject-instanceof-annotation-array-type-arguments-select): javac's insertAnnotationsToMostInner annotates the array type under the type arguments, whose start (TreeInfo.getStartPos) is the array's, past the `@`
- modifiers parsePattern drops before an underscore pattern (task 168b8e): `case R(final _) -> {}` fails with `L4 google-java-format(google-java-format) error: expected token: 'final'; generated _ instead` (reject-case-final-underscore-component); since task 168b8e jeer already reports this message (`4:12: expected token: 'final'; generated _ instead`), so only its test rows are left
- a primitive type with selects in a cast or a case label (task 168b8f4): GJF formats `v = (int.x) a;`, `v = (int.x[]) a;`, `v = (A & int.x) a;`, `case int.x y -> {}`, `case int.x(var y) -> {}` and `case R(int.x y) -> {}` unchanged

## Done when
- The rejected fixtures above pass with GJF's message, each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- An oracle fixture of the casts and the case label above is added in a fixtures commit first, skipped, and passes, visited from their types with no deferral
- Every fixture and the dev corpus pass
