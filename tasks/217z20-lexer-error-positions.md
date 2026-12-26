# Report every error of a literal as javac's tokenizer does

Bounded context: `lexer`.

jeer reports a bad literal at its first character, with one message for every malformed number. javac's `JavaTokenizer` with `UnicodeReader` (JDK 25) gives each error its own message and one of two positions, the literal's or that of the character the reader stands on. Only the first error counts: a later one of the same literal is not shown.

- `skipIllegalUnderscores` reports the first underscore after `0x`, `0b`, `.`, the exponent letter and its sign; `scanDigits` the last underscore of a run that ends in one; after a leading `0` without a digit behind the underscores it is the first one
- `scanNumber` takes every decimal digit into a binary number. It reports a binary or hexadecimal number without digits and a malformed floating-point literal at the literal
- `scanString` reports the first character after `"""` and the white space behind it; `scanLitChar` the character after the backslash
- a character literal with a line end or a surrogate pair has a message of its own
- `unicodeEscape` reports the first character that is not a hexadecimal digit. The reader logs it when it comes to the escape, so an error found before that comes first, and one found with the escape already read comes second

Typing `1_000` passes `1_`, and typing a text block passes `"""` in front of the rest of the line, so a file under edit meets them.

Measured at master 9264ea57f with the profile gjf, each as the initializer `class A { Object x = ...; }`, which puts it at 1:22:

| literal | oracle | jeer |
| --- | --- | --- |
| `1_` | 1:23 illegal underscore | 1:22 |
| `1_000_` | 1:27 illegal underscore | 1:22 |
| `1__0_` | 1:26 illegal underscore | 1:22 |
| `0__` | 1:23 illegal underscore | 1:22 |
| `0x_1`, `0b_1` | 1:24 illegal underscore | 1:22 |
| `0b1_` | 1:25 illegal underscore | 1:22 |
| `1_.0` | 1:23 illegal underscore | 1:22 |
| `1._0` | 1:24 illegal underscore | 1:22 |
| `1.0_f` | 1:25 illegal underscore | 1:22 |
| `1e_5` | 1:24 illegal underscore | 1:22 |
| `0x1p_1` | 1:26 illegal underscore | 1:22 |
| `1e`, `1e+`, `1.e`, `.5e` | 1:22 malformed floating-point literal | malformed number |
| `0x1.0`, `0x1p`, `0x.8` | 1:22 malformed floating-point literal | malformed number |
| `0x`, `0xL`, `0x.p1` | 1:22 hexadecimal numbers must contain at least one hexadecimal digit | malformed number |
| `0b`, `0bL` | 1:22 binary numbers must contain at least one binary digit | malformed number |
| `0b12` | 1:23 illegal digit in a binary literal | 1:25 ';' expected |
| `0b2` | 1:22 illegal digit in a binary literal | malformed number |
| `08`, `09`, `0_8` | 1:23 illegal digit in an octal literal | 1:22 integer number too large |
| `"\q"`, `'\q'` | 1:24 illegal escape character | 1:22 |
| `"""a"""` | 1:25 illegal text block open delimiter sequence, missing line terminator | 1:22 |
| `"""  a"""` | 1:27 the same | 1:22 |
| `'` before a line end | 1:22 illegal line end in character literal | unclosed character literal |
| a character literal of an emoji | 1:22 character literal contains more than one UTF-16 code unit | unclosed character literal |
| `"a\u12"` | 1:28 illegal unicode escape | 1:24 |
| `1_ + "\u12"` | 1:23 illegal underscore | 1:28 illegal unicode escape |
| `a..b` | 1:24 illegal '.' | 1:24 <identifier> expected |
| `1` with the Arabic digit one | 1:23 illegal non-ASCII digit | 1:23 illegal character |

`''`, `'ab'`, `'a`, an unclosed string, an unclosed text block, `1f_` and an illegal character agree today.

## Done when
- The errors of the tokenizer for a literal agree with the oracle in message and position, pinned by small tests, and what another bounded context or a table of its own has to settle is in a task file
- No generated source with literals differs from the oracle that agrees today
- The dev corpus still matches every file, and every fixture passes
