# Read the terms of an expression with the typed combinators

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

The terms of javac's term3 with no ambiguity point of docs/design.md §8.2: literals, names and selectors (`a.b`, `a[i]`, `a.class`, `a.this`), calls with their arguments and explicit type arguments (`a.<T>f()`), a member reference after a name or a term with its explicit type arguments (`A::<T>f`, `a.b::c`, `this::f`, `super::f`), and `this` and `super` with their suffixes and an explicit constructor invocation (`<T>this()`). An expression's type arguments are read as javac reads them in EXPR mode, by parseType, which takes no wildcard (the fixtures reject-wildcard-type-argument-{call,method-reference,constructor-invocation}). Operators, creators, lambdas, casts and member references whose qualifier is a type with an ambiguity point (`List<String>::new`) stay first-parser procedures reached through the bridge until tasks 163b, 163c and 164.

## Done when
- `parse` reads these terms through the combinators into types of their own, projected into the current tree, with small tests per construct, and the first parser's procedures for them are gone
- The three fixtures above pass with javac's message and line, their skip markers deleted, each with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- The fixtures reject-generic-this-select-after-newline and reject-generic-super-select-after-comment (task 155k's case, which jeer already passes) each have a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Every fixture and the dev corpus pass
