# Give the typed tree's tokens a kind without trivia

Bounded context: `lexer` (`src/lexer/`), or `parser` if the narrowed kind can live there alone.

gjf's `token` (`src/gjf/visitor.rs`) prints a typed tree's token by its `TokenKind` and returns `Unformatted::Deferred` for whitespace, newlines, comments and `Eof`, which the typed tree never holds. A kind for the tokens the parser keeps, without those variants, lets gjf drop the arm.

## Done when
- The tokens of the typed tree can be read with a kind that has no trivia or `Eof` variant, beside the current one, which gjf still reads until task 168c4f; if this needs both the lexer and the parser, this task is sliced instead
- Every fixture and the dev corpus pass
