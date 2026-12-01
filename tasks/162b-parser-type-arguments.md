# Read type arguments with the typed combinators

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

After task 162a, type arguments are the part of a type the first parser still reads. This task reads them through the combinators: arguments split by `,`, wildcards (`?`, `? extends`, `? super`, javac's `>, extends, or super expected` for `? <identifier>` at the `?`, and ident()'s messages for `? _`, `? assert`, `? enum`), a closing `>>`, `>>>`, `>=`, `>>=` or `>>>=` split into one `>` and the rest, which stays the current token (§8.2, as javac's `S.split()`), javac's `> or ',' expected`, and the diamond `<>` after `new`, which only a created class type admits, by its type.

## Done when
- `parse` reads type arguments through the combinators into types of their own, projected into the current tree, with small tests per construct and per split, and the first parser's `type_arguments`, `creator_type_arguments` and the type use of `close_angle` are gone
- Every fixture and the dev corpus pass as before
