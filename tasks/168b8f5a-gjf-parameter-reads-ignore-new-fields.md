# Destructure formal and receiver parameters past fields gjf does not read

Bounded context: `gjf` (`src/gjf/`). First of the three staged tasks 168b8f5a-168b8f5c, which make the parser accept a primitive type with selects in a record component and a formal parameter, and gjf format it (split from task 168b8f5). Each stage was cut on a scratch copy of 328238b and passed `cargo check` and `scripts/lint.sh` on its own (docs/development.md §8.7).

Task 168b8f5b adds a `rest` field to `Parameter::Formal`, `Parameter::Receiver` and `Component`. gjf names every field of the two `Parameter` variants in two patterns, which `cargo check` on the scratch copy refuses (`E0027: pattern does not mention field 'rest'`):
- src/gjf/visitor/declarations.rs:176 (`Parameter::Formal { modifiers, ty, annotations, ellipsis, name, dimensions }`)
- src/gjf/visitor/declarations.rs:194 (`Parameter::Receiver { modifiers, ty, qualifier, this }`)

Each takes `..` for the fields it does not read, with no behavior change. `From<&Component> for Formal` reads `Component` by field access and does not break. Task 168b8f5c replaces the `..` with a read of `rest`.

## Done when
- The two patterns above end with `..`, and gjf builds once 168b8f5b adds the field
- Every fixture and the dev corpus pass, unchanged
