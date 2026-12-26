# Read digits outside ASCII as javac's tokenizer does

Bounded context: `lexer`.

`UnicodeReader.digit` (JDK 25) reads a character with `Character.digit` in the radix of the number. A digit outside ASCII is an error of its own, "illegal non-ASCII digit", at that digit. `unicodeEscape` takes the same digits after the `u` of a unicode escape without an error, except those outside the BMP.

`src/lexer/scan.rs` and `src/lexer/unicode_escapes.rs` know ASCII digits only. The digits need a table that a script takes from JDK 25, as `scripts/generate-identifier-table.sh` does: the decimal digits of Unicode and the fullwidth Latin letters A to F in both cases.

Measured at master 9264ea57f with the lexer of 217z20 and the profile gjf, each as `class A { int x = ...; }`, which puts it at 1:19. `١` is U+0661, `５` U+FF15, `１` U+FF11, `Ｆ` U+FF26, `𝟏` U+1D7CF:

| literal | oracle | jeer |
| --- | --- | --- |
| `١` | 1:19 illegal non-ASCII digit | 1:19 illegal character |
| `𝟏` | 1:19 illegal non-ASCII digit | 1:19 illegal character |
| `1١` | 1:20 illegal non-ASCII digit | 1:20 illegal character |
| `.５` | 1:20 illegal non-ASCII digit | 1:20 illegal character |
| `1.١` | 1:21 illegal non-ASCII digit | 1:21 illegal character |
| `1_١` | 1:21 illegal non-ASCII digit | 1:20 illegal underscore |
| `1e١` | 1:21 illegal non-ASCII digit | 1:19 malformed floating-point literal |
| `0x１`, `0xＦ` | 1:21 illegal non-ASCII digit | 1:19 hexadecimal numbers must contain at least one hexadecimal digit |
| `0b１` | 1:21 illegal non-ASCII digit | 1:19 binary numbers must contain at least one binary digit |
| a character literal of a unicode escape with the digits `００４１` | formatted | 1:23 illegal unicode escape |

It was the oracle's answer for 36 of 30,000 generated sources with literals.

## Done when
- Every row is reported or formatted as the oracle does, pinned by small tests and a fixture for the accepted one
- `scripts/benchmark.sh` shows no slower lexer
- The dev corpus still matches every file, and every fixture passes
