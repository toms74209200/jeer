# Read instance and array creation with the typed combinators

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's creator: `new` with its explicit type arguments (EXPR mode, by parseType: the fixture reject-wildcard-type-argument-creator), a created class type (the diamond only here, task 162b's CREATED_TYPE), its arguments and an anonymous class body (read by the first parser's class body through the bridge until task 166), and array creation with sized dimensions, empty dimensions and an array initializer; array initializers elsewhere (a field's or a variable's initializer, an annotation's element value).

## Done when
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree, with small tests per construct, and the first parser's `creator` and `array_initializer` are gone
- The fixture reject-wildcard-type-argument-creator passes with javac's message and line, its skip marker deleted, with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Every fixture and the dev corpus pass
