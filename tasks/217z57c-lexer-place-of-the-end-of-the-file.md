# Return the place of the end of the file from the lexer

Bounded context: `lexer`, then `parser`, each in a branch of its own. Prerequisite: none.

`lexer::tokens` knows where the U+001A that ends the source lies, but `lexer::read` drops the place. `Scanned::new` in `src/parser.rs` finds it again: it goes through the trailing trivia, looks for U+001A or a backslash and decodes each candidate.

The place belongs to `lexer::End::Source`, not to a field beside it: a source that ends at a bad token has no end of the file that the lexer came to, and `End::BadToken` holds its own offset.

1. `lexer`: `End::Source` holds the place of the end of the file in the source, not in the translated text: the U+001A that ends the source, else the length of the source. `Tokens::ToEndCharacter` carries it out of `lexer::tokens`. The match in `Scanned::new` names `End::BadToken` alone, so it compiles unchanged. Small tests of `lexer::read` pin the place for a literal U+001A, for an escaped one, behind a token, a space, a comment and a line break, and in front of a bad escape.
2. `parser`: `Scanned::new` stores that place, its match names both variants of `End`, and its search in the trivia goes away. In front of a bad token it stores the offset of that token, which no error shows, because `Scan::reading` gives way to the bad token as soon as the grammar asks for a token behind the last one.

Each branch takes its step out of this file, and the last one deletes the file.

## Done when
- `src/parser.rs` holds no search for the end character
- The small tests and the fixtures of errors at the end character pass unchanged
- The dev corpus still matches every file, and every fixture passes
