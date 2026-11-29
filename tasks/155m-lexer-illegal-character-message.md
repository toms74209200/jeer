# Name the illegal character as javac does

Bounded context: `lexer` (`src/lexer.rs`, `src/lexer/`).

javac reports a character that starts no token as `illegal character: '<c>'` (compiler.err.illegal.char), and Spotless prints that message. The oracle spells a printable ASCII character as itself, any other character of the Basic Multilingual Plane as a `\uXXXX` escape, and a supplementary character as the escapes of its two UTF-16 surrogates. jeer's lexer reports `illegal character` alone (`LexErrorKind::IllegalCharacter`, `src/lexer/token.rs`). Found in the review of shampoo's review-workflow, oracle against jeer:
- `tests/fixtures/gjf/ident-illegal-arrow` (`a → b`): `L2 ... illegal character: '\u2192'` against `2:13: illegal character`
- `tests/fixtures/gjf/ident-illegal-bullet` (`a•b`): `L2 ... illegal character: '\u2022'` against `2:8: illegal character`
- `tests/fixtures/gjf/ident-illegal-ideographic-space` (U+3000 after `{`): `L1 ... illegal character: '\u3000'` against `1:10: illegal character`
- `int x = a # b;` in a class: `L2 ... illegal character: '#'` against `2:13: illegal character`
- `int x = a 😀 b;` in a class: `L2 ... illegal character: '\ud83d\ude00'` against `2:13: illegal character`

## Done when
- jeer rejects each of the three fixtures above with its `expected.error` message at its line
- Oracle fixtures, added in a fixtures task first, cover a printable ASCII character and a supplementary character, and pass with javac's message and line
