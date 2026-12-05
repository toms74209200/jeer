# Name the illegal character as javac does

Bounded context: `lexer` (`src/lexer.rs`, `src/lexer/`).

javac reports a character that starts no token as `illegal character: '<c>'` (compiler.err.illegal.char), and Spotless prints that message. jeer's lexer reports only `illegal character` (`LexErrorKind::IllegalCharacter`, `src/lexer/token.rs`). The oracle spells the character three ways:
- printable ASCII as itself: `#` gives `illegal character: '#'`
- any other character of the Basic Multilingual Plane as a `\uXXXX` escape: `→` gives `'→'`, `•` gives `'•'`, U+3000 gives `'　'`
- a supplementary character as the escapes of its two UTF-16 surrogates: `😀` gives `'😀'`

Cut from task 167c, as a message javac's tokenizer gives is the lexer's (docs/development.md §8).

Fixtures: reject-illegal-character-ascii, reject-illegal-character-supplementary, ident-illegal-arrow, ident-illegal-bullet and ident-illegal-ideographic-space.

## Done when
- The fixtures above get their `expected.error` message at its line from `parse`, with a row each in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_line_and_message`, and small tests in the lexer for each spelling
- Every fixture and the dev corpus pass
