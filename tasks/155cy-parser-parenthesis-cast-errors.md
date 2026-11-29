# Report a parenthesis's cast or expression errors as javac does

Bounded context: `parser` (`src/parser/expressions.rs`, `src/parser/types.rs`).

javac's term3 reads a parenthesis that analyzeParens finds a CAST with parseType, and anything else with term3's PARENS path. Task 155cl ports the decision; what each path then reports still differs from javac. Found in task 155cl's review, oracle against jeer, each `x = ...;` in a method body:
- `(void) y`: the oracle formats it (term3 in TYPE mode reads `void` as a cast type), against `3:10: illegal start of type` (master gave `3:15: ';' expected`); task 155cnea makes jeer read `void` as a cast type and format it, so its fixtures here guard that
- `(a) assert` and `(a) enum`: `L3 ... as of release 1.4, 'assert' is a keyword, and may not be used as an identifier` (`5, 'enum'` for the second), against `3:13: illegal start of expression`
- `(@A B) - y` and `(@A.B C) + 1`: `L3 ... illegal start of expression`, against jeer formatting them, as its primary reads `@` as the start of a type
- `(f(@A)) - 1`: `L3 ... illegal start of expression` against `3:14: illegal start of type`
- `(a<b>.c) - 1`: `L3 ... illegal start of type` against `3:14: illegal start of expression`
- `(f(a,)) - 1`: `L3 ... illegal start of expression` against `3:12: expected token: ','; generated ) instead`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line, and formats `(void) y` as the oracle does
