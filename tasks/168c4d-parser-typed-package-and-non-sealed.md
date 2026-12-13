# Type a package's annotations and the non-sealed modifier

Bounded context: `parser` (`src/parser/`).

`Package` holds `Modifiers`, though the parser rejects every keyword modifier before `package`, and `non-sealed` is three `Modifier::Keyword` tokens in a row. gjf returns `Unformatted::Deferred` in `package` (`src/gjf/visitor/declarations.rs`) for a keyword modifier, and in its modifier visit for a `non` keyword not followed by two more keyword tokens; no parsed input reaches either.

## Done when
- The parser gives a package's annotations as annotations, and `non-sealed` as one modifier holding its three tokens, beside the old forms, which gjf still reads until task 168c4f; the parser's own projection keeps reading the old forms, so neither is dead code
- Every fixture and the dev corpus pass
