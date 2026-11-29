# Report modifiers and annotations on patterns outside a top-level case label as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac reads the modifiers of every pattern through optFinal, which reports a modifier other than `final` as `modifier <name> not allowed here` at the token after the modifiers. parsePattern then reports `final` on a record pattern at the pattern's start, and an annotation on a record pattern as `annotations not allowed on record patterns`. Task 155ck ports optFinal and the record pattern's `final` check into jeer's pattern, which every pattern site reads, so the two `instanceof` cases, the nested `final` and `public` now give javac's message at javac's line, untested by a fixture. Found in task 155ck's review, oracle against jeer, each in a method body:
- `if (o instanceof static String s) {}`: `L3 ... modifier static not allowed here` against jeer formatting it
- `if (o instanceof final R(int x)) {}`: `L3 ... modifier final not allowed here` against `3:28: expected token: 'final'; generated R instead`
- `case R(final Q(int y)) -> {}`: `L4 ... modifier final not allowed here` against `4:20: expected token: 'final'; generated Q instead`
- `case R(static int x) -> {}`: `L4 ... illegal start of expression` against `modifier static not allowed here`
- `case @A R(int x) -> {}`: `L4 ... annotations not allowed on record patterns` against `4:15: expected token: '@'; generated R instead`
- after `instanceof` too, found in task 155cneb's review: `b = o instanceof @A void(int x);` and `@A R(int x)`: `annotations not allowed on record patterns` (parsePattern 1011) against `expected token: '@'; generated void instead` and `... generated R instead`
- `case public String s -> {}`: `L4 ... modifier public not allowed here` against jeer formatting it

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
