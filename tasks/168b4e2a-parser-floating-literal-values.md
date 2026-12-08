# Carry a floating literal's value in its type

Bounded context: `parser` (`src/parser/`). Split from task 168b4e2.

GJF's AssertionError of a call on an annotated segment prints a floating literal from its value (javac's Pretty: `Float.toString` and `F` for a float, `Double.toString` for a double), so `0x1.8p1` prints `3.0` and `1e-323` prints `9.9E-324` (fixtures `reject-annotated-segment-call-annotation-doubles`, `-floats` and `-hexadecimal-floats`). `Literal` (`src/parser/literals.rs`) already reads a floating literal's spelling at the boundary: `numeral` drops `_`, splits the `f`/`d` suffix into a `Precision` and reads a hexadecimal mantissa and exponent, and `fit` range-checks the value. It hands on only the `Lexeme`, so gjf would have to read the spelling again, hexadecimal floats included, with a fallback for what the parser already rejected. Carry the value the parser checked, rounded to its precision (an `f32` for a float, an `f64` for a double, as javac's `Float.valueOf` and `Double.valueOf` round it), in a floating case that `Head::Literal` (`src/parser/selectors.rs`, now `Head::Literal(Lexeme)`) gains, exposed `pub(crate)` with its fields and listed in docs/design.md §7.1, beside the `Lexeme` so the CST projection is unchanged. The `Lexeme` and the value go in a type that derefs to `Lexeme`, so gjf's reads of `Head::Literal` keep compiling without an edit (task 168b4e1z readied them, docs/development.md §8.7).

## Done when
- `Head::Literal` of a floating literal carries its value and precision, with a small test of a decimal, an exponent, a `f`/`F` and `d`/`D` suffix, a hexadecimal spelling with a binary exponent, a float that rounds (`16777217f` is `16777216`), the smallest subnormal float and double, and zero
- The types are `pub(crate)` with their fields and listed in docs/design.md §7.1
- Every fixture and the dev corpus pass
