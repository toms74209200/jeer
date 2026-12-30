# Write a text block whose opening quotes hold an escape as the oracle does

Bounded context: `gjf` (`src/gjf/visitor.rs`, the literal's writer in `src/gjf/visitor/primaries.rs`). Prerequisite: none.

The oracle's `visitLiteral` tells a text block by the source text of the literal: it starts with three quote characters. A text block whose opening quotes are written with a unicode escape does not start so, and the oracle writes its lines as they stand. jeer tells the text block by the kind the lexer gave the token, and indents its lines again.

## Measured

With the Spotless oracle at 8dd2de6eb, in the profile gjf. Each source is accepted by both. `Q` stands for the escape `\u0022` of the quote character.

| source | oracle | jeer |
| --- | --- | --- |
| `class A {`, `  String s = Q""`, `      a`, `        b""";`, `}` | breaks behind `=`, then the three lines as they stand, the last `        b""";` | `        b` gets a backslash at its end and `      """;` a line of its own |
| the same with `"Q"`, `""Q` or `\u0022` as the opening quotes | as the row above | as the row above |
| `    g(Q""`, `  a`, `   b`, `  """, 1);` in a method | `        Q""`, then `  a`, `   b`, `  """,` as they stand | `        a`, `         b`, `        """,` |
| the first row with ` // c` behind the semicolon | the lines as they stand, the comment behind them | as the first row |
| the first row with `.length()` behind the text block | the lines as they stand, `          .length();` on the next line | as the first row, then `          .length();` |
| `class A {`, `  String s = """`, `      a`, `        b""";`, `}` | as jeer | the same |

## Done when
- Each row gives the oracle's output, pinned by a small test and by oracle fixtures
- The literal's writer reads the opening of the text as the oracle does; the answer for an escape in the closing quotes (refused by both today) does not change
- No generated source that agrees with the oracle today differs
- The dev corpus still matches every file, and every fixture passes
