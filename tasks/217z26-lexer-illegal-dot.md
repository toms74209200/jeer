# Report two dots in a row as javac's tokenizer does

Bounded context: `lexer`. Prerequisite: 217z25b, which orders the errors of the lexer behind the earlier ones of the parser. Without it the fourth row, which agrees today, would get worse.

`JavaTokenizer.readToken` (JDK 25) refuses a dot with another one right behind it, unless there are three, with "illegal '.'" at the second one. jeer reads two tokens, and the parser refuses the second.

Measured at master 9264ea57f with the profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { Object x = a..b; }` | 1:24 illegal '.' | 1:24 <identifier> expected |
| `import a..b;` | 1:10 illegal '.' | 1:10 <identifier> expected |
| `class A { int x = ..; }` | 1:20 illegal '.' | 1:19 illegal start of expression |
| `class A { int 1; Object x = a..b; }` | 1:14 <identifier> expected | the same |
| `class A { Object x = a. .b; }` | 1:24 <identifier> expected | the same |
| `class A { Object x = a....b; }` | 1:23 ';' expected | the same |

It was the oracle's answer for 12 of 30,000 generated sources with literals.

The tokenizer reads behind the first dot to see the second, so with a malformed unicode escape right behind two dots, as in `a ..\u12`, the first dot is not read whole either. `lexer::read` drops only the last token in front of such an escape and still returns that dot.

## Done when
- Every row is reported as the oracle does, pinned by small tests
- `lexer::read` returns no dot for two dots in front of a malformed unicode escape
- The dev corpus still matches every file, and every fixture passes
