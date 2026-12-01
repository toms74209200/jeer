# Read literals, this and super with the typed combinators

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

The heads javac's term3 reads with no ambiguity point of docs/design.md §8.2 besides a name (task 163a): literals, `this` with its arguments (javac's THIS arm with argumentsOpt: `this`, `this()`), `super` with javac's superSuffix, read by the superSuffix task 163a ports (`super()`, `super.f`, `super.<T>f()`, `super::f`), and an explicit constructor invocation with its type arguments (`<T>this()`, `<T>super()`), read in EXPR mode by parseType, which takes no wildcard (the fixture reject-wildcard-type-argument-constructor-invocation). The heads with an ambiguity point (a parenthesized expression, a cast and a lambda after `(`, `void.class`, a primitive's class literal, an annotated head) stay first-parser procedures reached through the bridge until task 164; a switch expression's block stays the first parser's until task 165, and `new` its `creator` until task 163b.

## Done when
- `parse` reads these heads through the combinators into types of their own, projected into the current tree, with small tests per head, and `primary`'s arms for them are gone
- The fixture above passes with javac's message and line, its skip marker deleted, with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- The fixtures reject-generic-this-select-after-newline and reject-generic-super-select-after-comment (task 155k's case, which jeer already passes) each have a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Every fixture and the dev corpus pass
