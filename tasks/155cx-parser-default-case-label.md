# Report a default case label as javac does

Bounded context: `parser` (`src/parser/statements.rs`).

javac's parseCaseLabel reads `default` after `case` as a DefaultCaseLabel, and reports it as `default label not allowed here` where the label is not allowed, before reading what follows. jeer reads `default` after `case` as a modifier or a label of its own. Found in task 155ck's review, oracle against jeer, each in a method body:
- `switch (o) { case default -> {} }`: `L3 ... default label not allowed here` against jeer formatting it
- `switch (o) { case default native String s -> {} }`: `L3 ... default label not allowed here` against `3:30: : or -> expected`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
