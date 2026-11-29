# Reject annotations before a generic array method reference as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

In an expression, javac reads a generic type's dimensions in term3Rest and, after a `[` `]` followed by `::`, goes back to EXPR mode before it reports the annotations it read (`illegal()` there is `illegal start of expression`). jeer reads `a<b> @A []` as an annotated array type and formats the method reference. Found in task 155cnc's review, oracle against jeer:
- `g(a<b> @A []::new);` in a method body: `L1 ... illegal start of expression` against jeer formatting it

## Done when
- Oracle fixtures, added in a fixtures task first, cover the case across a newline and a comment, and pass
- The parser reports it with javac's message at javac's line
