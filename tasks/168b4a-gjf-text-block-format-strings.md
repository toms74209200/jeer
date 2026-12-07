# Read a text block as a format string

Bounded context: `gjf` (`src/gjf/`). Depends on task 168b4-lexer-text-block-value.

GJF's isFormatMethod takes a call whose first argument is a string concatenation with a format specifier, and javac's STRING_LITERAL is a text block too, so `String.format("""` then `%d aaa""", a, b, c);` with arguments too long for one line puts the arguments after the text block in one filled group, where jeer reads only a string literal's value and writes them one per line (checked on the oracle, found by task 168b4-gjf-typed-dot-chains). The format string analysis (`concatenation` in `src/gjf/visitor/expressions.rs`) reads a text block's value through the lexer's (task 168b4-lexer-text-block-value).

## Done when
- An oracle fixture of a text block format string, alone and in a `+` concatenation, with a specifier written as an escape (`\45d`), is added in a fixtures commit first, and passes with its skip marker deleted
- Every fixture and the dev corpus pass
