# Report void in an expression as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's term3 reads `void` in EXPR mode only as the start of `void.class`: unless a `.` follows it, it reports `illegal start of expression` at the `void` (`illegal(pos)`). jeer reads `void` as a primary and formats the expression, or reports another error further on. Found in task 155cnc and its fixtures task, oracle against jeer, each in a method body:
- `x =` then `void` then `;`, `g(` then `void` then `);` and `x =` then `void` then `+ 1;`: `L4 ... illegal start of expression` against jeer formatting them
- `x =` then `void` then `[].class;`: `L4` against `illegal start of expression` a line later
- `x = void` then `@A` then `.class;`: `L3 ... illegal start of expression` against `Punct(Semicolon) expected`

Task 155cnc already reports `x = int` then `@A` then `.class;` as the oracle does (`L5 ... <identifier> expected`: the annotation's name reads `A.class` and fails at `class`, as javac's qualident does); its fixtures here guard that, as the `void` then `.class` fixtures guard the one form javac accepts, which jeer formats as the oracle does.

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
