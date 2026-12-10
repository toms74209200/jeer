# Destructure binding and record patterns past fields gjf does not read

Bounded context: `gjf` (`src/gjf/`). First of the four staged tasks 168b8f1-168b8f4, which make the parser accept a primitive type with selects in a cast and a case label (found by task 168b8). Each stage was cut on a scratch copy of 0807b19 and passed `cargo check` and `scripts/lint.sh` on its own (docs/development.md §8.7).

Task 168b8f2 adds a `rest: TypeRest` field to `Pattern::Binding` and `Pattern::Record`. gjf names every field of these variants in three patterns, which `cargo check` on the scratch copy refuses (`E0027: pattern does not mention field 'rest'`):
- src/gjf/visitor/patterns.rs:18 (`Pattern::Binding { modifiers, ty, name }`)
- src/gjf/visitor/pretty.rs:276 (`Pattern::Binding { modifiers, ty, name }`)
- src/gjf/visitor/pretty.rs:286 (`Pattern::Record { modifiers: _, ty, components }`)

Each takes `..` for the fields it does not read, with no behavior change. Task 168b8f3 replaces it with a read of `rest`.

## Done when
- The three patterns above end with `..` (pretty.rs:286 drops `modifiers: _`), and gjf builds once 168b8f2 adds the field
- Every fixture and the dev corpus pass, unchanged
