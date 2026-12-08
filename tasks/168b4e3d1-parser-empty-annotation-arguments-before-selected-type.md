# Accept empty annotation arguments before the dot of a selected type argument

Bounded context: `parser` (`src/parser/`). Found by task 168b4e3d.

javac's term3Rest reads type annotations before a `.` of a type selected after an array type in a type argument and drops them, whatever their arguments. jeer accepts `v = (List<int[].x @B(1) .y>) x;` but rejects `v = (List<int[].x @B() .y>) x;` at the `@` with `illegal start of type` (also `List<int[].x @B() .y> v;`), where the oracle accepts both and GJF rejects the second with `expected token: '@'; generated . instead`; `@B() []` in the same place is accepted. An annotation with empty parentheses before a selecting dot therefore takes another path than one with arguments

## Done when
- An oracle fixture of an annotation with empty arguments before the dot of a type argument selected after an array type (`v = (List<int[].x @B() .y>) x;` or what the oracle accepts of that shape) is added in a fixtures commit first, skipped, and passes
- Every fixture and the dev corpus pass
