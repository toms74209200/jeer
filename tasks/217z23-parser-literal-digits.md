# Report the wrong digit of a binary or octal literal

Bounded context: `parser`.

javac's tokenizer takes every decimal digit into a binary or an octal number, and `JavacParser.literal` (JDK 25) refuses the literal. `reportIntegralLiteralError` looks for the first digit outside the radix in `strval(prefix)` and reports "illegal digit in a binary literal" or "illegal digit in an octal literal" at the literal's position plus that digit's index. The text has neither the prefix `0b` nor underscores, but it has the leading `0` of an octal number, so the column of a binary literal is two too small and underscores in front of the digit are not counted. Only without such a digit is the literal "integer number too large". `strval(prefix)` has the `-` of a negated literal in front.

`src/parser/literals.rs` says "integer number too large" at the literal for all of them.

Measured at master 9264ea57f with the lexer of 217z20 and the profile gjf, each as `class A { int x = ...; }`, which puts it at 1:19:

| literal | oracle | jeer |
| --- | --- | --- |
| `08` | 1:20 illegal digit in an octal literal | 1:19 integer number too large |
| `09L` | 1:20 illegal digit in an octal literal | 1:19 integer number too large |
| `0_8` | 1:20 illegal digit in an octal literal | 1:19 integer number too large |
| `0__18` | 1:21 illegal digit in an octal literal | 1:19 integer number too large |
| `-08` | 1:21 illegal digit in an octal literal | 1:20 integer number too large |
| `077777777777778` | 1:33 illegal digit in an octal literal | 1:19 integer number too large |
| `0b2` | 1:19 illegal digit in a binary literal | 1:19 integer number too large |
| `0b12` | 1:20 illegal digit in a binary literal | 1:19 integer number too large |
| `0b1_2` | 1:20 illegal digit in a binary literal | 1:19 integer number too large |
| `-0b12` | 1:21 illegal digit in a binary literal | 1:20 integer number too large |
| `0400000000000` | 1:19 integer number too large | the same |

It was the oracle's answer for 381 of 30,000 generated sources with literals.

## Done when
- Every row is reported as the oracle does, pinned by small tests
- The dev corpus still matches every file, and every fixture passes
