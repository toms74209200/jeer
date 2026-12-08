# Read literal heads through patterns that survive a wrapped lexeme

Bounded context: `gjf` (`src/gjf/`). Needed by tasks 168b4e2a and 168b4e5.

Tasks 168b4e2a and 168b4e5 carry a literal's value in `Head::Literal` and `Head::Negative` (`src/parser/selectors.rs`) beside its `Lexeme`, in a type that derefs to `Lexeme`, so that the parser's change compiles without an edit to gjf (docs/development.md §8.7). gjf reads most of those payloads through field access and argument coercion, which keep compiling, but two or-patterns in `src/gjf/visitor/expressions.rs` bind a literal's payload together with a plain `Lexeme` of another variant: `operand_start` (`Started::Literal(first) | Started::Negative(first, _) | ...`) and `head_kind` (`Started::Literal(value) | Started::Negative(_, value)`). Their bindings must share one type, so the wrapper breaks them.

## Done when
- gjf reads the payloads of `Head::Literal` and `Head::Negative` only through patterns and uses that keep compiling when the parser wraps either literal's `Lexeme` in a type that derefs to `Lexeme`, with no change of behaviour
- Every fixture and the dev corpus pass
