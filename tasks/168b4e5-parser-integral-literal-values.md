# Carry an integral literal's value in its type

Bounded context: `parser` (`src/parser/`). Found by the review of task 168b4e1.

`Literal` and `Negative` (`src/parser/literals.rs`) already read an integer literal's spelling at the boundary: `numeral` drops `_`, splits the `l` suffix into a `Width`, finds the radix, and `fit` range-checks the digits. They hand on only the `Lexeme`, so `Head::Literal` and `Head::Negative` (`src/parser/selectors.rs`) lose the value and gjf's AssertionError printer reads the spelling again with a copy of those rules and a fallback digit (task 168b4e6). Carry the parsed value with its width (`int` or `long`) in the integer arms of `Head::Literal` and `Head::Negative`, exposed `pub(crate)` with their fields and listed in docs/design.md §7.1, beside the `Lexeme` so the CST projection is unchanged. The `Lexeme` and the value go in a type that derefs to `Lexeme`, so gjf's reads of `Head::Literal` and `Head::Negative` keep compiling without an edit (task 168b4e1z readied them, docs/development.md §8.7).

## Done when
- `Head::Literal` of an integer literal and `Head::Negative` carry the value the parser checked and its width, with a small test of each radix, the `L` suffix, `Integer.MIN_VALUE` and `Long.MIN_VALUE` after a minus, and a hexadecimal value past the signed bound (`0xFFFFFFFF` is `-1`)
- The types are `pub(crate)` with their fields and listed in docs/design.md §7.1
- Every fixture and the dev corpus pass
