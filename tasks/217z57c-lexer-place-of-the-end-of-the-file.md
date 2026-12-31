# Store the place of the end of the file that the lexer returns

Bounded context: `parser`. Prerequisite: none.

`lexer::End::Source` holds the place of the end of the file in the source: the U+001A that ends the source, else the length of the source. `Scanned::new` in `src/parser.rs` does not read it yet and finds the place again: it goes through the trailing trivia, looks for U+001A or a backslash and decodes each candidate.

`Scanned::new` stores the place of `End::Source`, its match names both variants of `End`, and its search in the trivia goes away. In front of a bad token it stores the offset of that token, which no error shows, because `Scan::reading` gives way to the bad token as soon as the grammar asks for a token behind the last one.

## Done when
- `src/parser.rs` holds no search for the end character
- The small tests and the fixtures of errors at the end character pass unchanged
- The dev corpus still matches every file, and every fixture passes
