# Report an error of the parser that comes before a bad token

Bounded contexts: `lexer` first, then `parser`. Slice the task before the first change.

javac's parser (JDK 25) reads tokens as it goes, one ahead only where it peeks, so an error it finds before it comes to a bad token is the first one. `Scanned::new` in `src/parser.rs` scans the whole source first and gives the first error of `lexer::scan`, whatever stands in front of it.

Measured at master 9264ea57f with the lexer of 217z20 and the profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { int 1; int x = 1_; }` | 1:14 <identifier> expected | 1:27 illegal underscore |
| `class A { int 1; int x = "a; }` | 1:14 <identifier> expected | 1:26 unclosed string literal |
| `class A { int 1; # }` | 1:14 <identifier> expected | 1:18 illegal character: '#' |
| `class A { int 1; /* open` | 1:14 <identifier> expected | 1:18 unclosed comment |
| `class A { a b c; char d = ''; }` | 1:14 ';' expected | 1:27 empty character literal |

A bad token that the parser comes to first is reported as today, such as the literal of `class A { int x = 1_ }`.

It was the oracle's order for 401 of 30,000 generated sources with literals.

## Done when
- Every row is reported as the oracle does, pinned by small tests
- A source whose bad token the parser comes to first is still reported at that token, also where the parser peeks at it
- The dev corpus still matches every file, and every fixture passes
