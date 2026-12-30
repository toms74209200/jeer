# Reflow a text block whose opening quotes hold an escape as the oracle does

Bounded context: `gjf` (`replacements` in `src/gjf/reflow.rs`). Prerequisite: none.

The string reflow of the oracle leaves a text block out by the source text at its place: `LongStringsScanner.visitLiteral` asks whether the input has three quote characters there. A text block with an escape in its opening quotes does not start so. When the line on which it ends is longer than 100 columns, the oracle takes it for a long string, cuts it at white space, and then refuses the result, which does not parse or has another tree. jeer asks for the kind that the lexer gave the token, so it accepts the source.

The writer of literals in `src/gjf/visitor.rs` reads the opening of the text already.

## Measured

With the Spotless oracle in the profile gjf-reflow, jeer at the commit that gave the writer of literals the oracle's rule. `Q` stands for the escape `\u0022` of the quote character, `N` for the escape `\u000a` of the line feed, `<newline>` for a line end, `w` for `word ` 26 times, `y` for `abcd` with the letter `y` 110 times behind it and `c` for a comment of 100 characters. Each literal is the initializer in `class A {<newline>  String s = ...;<newline>}`. The oracle's refusals are `Something has gone terribly wrong. We planned to make the below formatting change, but have aborted because it would`, followed by the text in the table. In the profiles gjf and gjf-trim both accept every row with the same output.

| literal | oracle | jeer |
| --- | --- | --- |
| `Q""<newline>  w"""` | produce code that does not parse (3:14: error: unclosed string literal) | accepted |
| the same with the closing quotes `QQQ`, or on one line, `Q""Nw"""` | as the row above | accepted |
| the first row as the first of two arguments of a call in a method | produce code that does not parse (4:16: error: unclosed string literal) | accepted |
| `"Q"<newline>  w"""` | unexpectedly change the AST | accepted |
| `Q""<newline>y"""` | produce code that does not parse (3:14: error: ';' expected) | accepted |
| `"Q"<newline>y"""` | produce code that does not parse (3:15: error: illegal text block open delimiter sequence, missing line terminator) | accepted |
| `Q""<newline>  a<newline>  """; // c` | produce code that does not parse (3:14: error: ';' expected) | accepted |
| `"Q"<newline>  a<newline>  """; // c`, also with `""Q` | produce code that does not parse (3:15: error: illegal text block open delimiter sequence, missing line terminator) | accepted |
| `Q""Na"""; // c` | produce code that does not parse (3:14: error: unclosed string literal) | accepted |
| `"Q"Na"""; // c` | accepted, the text block as it stands | the same |
| `Q""<newline>  w<newline>  """`, where the long line is not the last one | accepted, the text block as it stands | the same |
| `Q""<newline>  w""".length()` | accepted, the text block as it stands | the same |
| `"""<newline>  w"""` | accepted, indented as a text block | the same |
| `Q""<newline>  a""" + "w"` | the same refusal as jeer | the same |

A prototype that asks the input at the start of the literal instead of the kind of the token gives the oracle's answer for each row, and for 2,000 generated sources of which 21 differ today.

## Done when
- Each row gives the oracle's answer, pinned by a small test, with an oracle fixture for a refused row and for an accepted one
- The reader of long strings tells a text block by the source text, as the oracle does
- No generated source that agrees with the oracle today differs
- The dev corpus still matches every file, and every fixture passes
