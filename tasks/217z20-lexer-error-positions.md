# Report a bad character of a literal at that character

Bounded context: `lexer`.

jeer reports every bad literal at its first character. javac's `JavaTokenizer` (JDK 25) gives three errors the position of the character it stands on:

- "illegal underscore": `scanDigits` keeps `leadingUnderscorePos` and `trailingUnderscorePos`, the last underscore of a run, and reports the leading one first. `skipIllegalUnderscores` reports the first underscore after `0x`, `0b`, `.`, the exponent letter and its sign. After a leading `0` it is the first underscore
- "illegal text block open delimiter sequence, missing line terminator": the first character after the `"""` and the white space behind it
- "illegal escape character": the character after the backslash

Typing `1_000` passes `1_`, and typing a text block passes `"""` in front of the rest of the line, so a file under edit meets them.

Measured at master 9dca40503 with the profile gjf, each as the only member of `class A { ... }`. The messages agree, only the column differs:

| member | oracle | jeer |
| --- | --- | --- |
| `int x = 1_;` | 1:20 | 1:19 |
| `int x = 1_000_;` | 1:24 | 1:19 |
| `int x = 1__0_;` | 1:23 | 1:19 |
| `int x = 0x_1;` | 1:21 | 1:19 |
| `int x = 0b_1;` | 1:21 | 1:19 |
| `int x = 0b1_;` | 1:22 | 1:19 |
| `int x = 0_;` | 1:20 | 1:19 |
| `double x = 1_.0;` | 1:23 | 1:22 |
| `double x = 1._0;` | 1:24 | 1:22 |
| `double x = 1.0_f;` | 1:25 | 1:22 |
| `double x = 1e_5;` | 1:24 | 1:22 |
| `double x = 0x_1p1;` | 1:24 | 1:22 |
| `double x = 0x1p_1;` | 1:26 | 1:22 |
| `void f() { f(""" }` | 1:28 | 1:24 |
| `void f() { f("""a"""); }` | 1:27 | 1:24 |
| `String s = """;` | 1:25 | 1:22 |
| `String s = "a\q";` | 1:25 | 1:22 |
| `char c = '\q';` | 1:22 | 1:20 |

An empty or unclosed character literal, an unclosed string and an illegal character are reported at the oracle's column today.

## Done when
- Every row is reported at the oracle's column, pinned by a small test
- The dev corpus still matches every file, and every fixture passes
