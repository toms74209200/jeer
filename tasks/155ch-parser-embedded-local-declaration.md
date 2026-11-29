# Read an embedded statement that starts with a type as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac reads the body of an `if`, a loop, a label and a statement switch's rule through parseStatementAsBlock, which goes through blockStatement and term(EXPR | TYPE). A declaration there is reported as `variable declaration not allowed here`, and an error inside a type is reported where the type reads it. jeer's statement() goes straight to the expression. Found in task 155cd's review, oracle against jeer, each in a method body:
- `if (x) a<? extends _> y;`: `L3 ... underscore not allowed here` against `3:14: illegal start of expression`
- `switch (x) { case 1 -> a<? extends _> y; }`: `L3 ... underscore not allowed here` against `3:30: illegal start of expression`
- `if (x) a < 1;`: `L3 ... illegal start of type` against `3:12: not a statement`
- `switch (x) { case 1 -> a < 1; }`: `L3 ... illegal start of type` against `3:28: not a statement`
- `if (x) a<b> y;`: `L3 ... variable declaration not allowed here` against `3:12: not a statement`
- `x: a<b> y;`: `L3 ... variable declaration not allowed here` against `3:8: not a statement`
- `while (x) a < b > c;`: `L3 ... variable declaration not allowed here` against `3:15: not a statement`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
