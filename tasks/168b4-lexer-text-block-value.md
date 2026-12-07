# Expose a text block's value

Bounded context: `lexer` (`src/lexer.rs`, `src/lexer/`).

GJF's isStringConcat reads a format string from javac's STRING_LITERAL, a text block among them, and finds a format specifier (`%`, or `{` a digit `}`) in its value: javac strips the text block's incidental indentation and trailing spaces, then translates its escapes (`\<line terminator>` and `\s` among them). The lexer gives a string literal's value (`literal::string_value`) but no text block's, so gjf cannot read one (task 168b4a). Found by task 168b4-gjf-typed-dot-chains.

## Done when
- The lexer exposes a text block's value as javac computes it (String.stripIndent then translateEscapes), with a small test of each step: indentation, trailing spaces, a closing delimiter on its own line, `\<line terminator>`, `\s` and an octal escape
