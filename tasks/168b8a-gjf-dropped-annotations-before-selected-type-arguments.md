# Report the token check on annotations dropped before a selected type argument

Bounded context: `gjf` (`src/gjf/`). Found by task 168b4e3d1.

javac's term3Rest drops the annotations before the `.` of a type selected after an array type in a type argument, whatever their arguments, so GJF's token check fails with `expected token: '@'; generated . instead` on `v = (List<int[].x @B() .y>) x;`, `v = (List<int[].x @B(1) .y>) x;` and `List<int[].x @B() .y> v;` (checked on the oracle). jeer's parser reads them as javac does (the rows of `<int[].x @A() .y>` and `<int[].x @A .y>` in `when_take_if_with_type_arguments_then_returns_them_none_or_javac_s_error`), but the gjf step formats `@B(1) .y` unchanged and rejects `@B() .y` with `illegal start of type`, after its cleanups turn `@B()` into `@B` and the reparse reads `@B.y`: GJF's cleanups walk javac's tree, which no longer holds the dropped annotation. Task 168b8 holds the same check for type tests (`a instanceof B[].x @A() .y`); this task sorts after it, as its typed cast visit is where the type argument is reached

## Done when
- The fixture `reject-cast-selected-type-argument-empty-annotation-arguments` (added by task 168b4e3d1; it passes `scripts/test-fixtures.sh`, which only judges the rejection) has a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- An oracle fixture of the same shape with annotation arguments (`v = (List<int[].x @B(1) .y>) x;`) is added in a fixtures commit first, skipped, and passes with the same rows
- Oracle fixtures of the local variable declaration form (`List<int[].x @B() .y> v;` and `List<int[].x @B(1) .y> v;`, which jeer rejects with the wrong message and formats unchanged) are added in a fixtures commit first, and pass with the same rows
- Every fixture and the dev corpus pass
