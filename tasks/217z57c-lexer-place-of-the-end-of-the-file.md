# Return the place of the end of the file from the lexer

Bounded context: `lexer`, then `parser`, each in a branch of its own. Prerequisite: none.

`lexer::tokens` knows where the U+001A that ends the source lies, but `lexer::read` drops the place. `Scanned::new` in `src/parser.rs` finds it again: it goes through the trailing trivia, looks for U+001A or a backslash and decodes each candidate.

1. `lexer`: `lexer::read` returns the place of the end of the file: the U+001A that ends the source, else the length of the source. Small tests of `lexer::read` pin it for a literal U+001A, for an escaped one, behind a token, a space, a comment and a line break, and in front of a bad escape. When this branch is done, step 1 leaves this file and step 2 stays.
2. `parser`: `Scanned::new` stores that place, and its search in the trivia goes away.

## Done when
- `src/parser.rs` holds no search for the end character
- The small tests and the fixtures of errors at the end character pass unchanged
- The dev corpus still matches every file, and every fixture passes
