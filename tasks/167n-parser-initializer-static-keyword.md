# Type an initializer's modifiers as its static keyword

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

`Member::Initializer` holds its modifiers as `Modifiers`, which admits annotations and any keyword, though javac's classOrInterfaceBodyDeclaration reads an initializer only as `{` or `static {` (the parser already rejects `@A static {}` and `final {}`). A visit of an initializer (task 168a3c) would hold an arm for annotations no input reaches. This task types the initializer as an optional `static` keyword and its block, as parse, don't validate asks.

## Done when
- `Member::Initializer` holds `Option<Lexeme>` for `static` and its block, and the parser's small tests read the same trees
- Every fixture and the dev corpus pass
