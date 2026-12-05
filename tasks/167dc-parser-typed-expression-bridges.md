# Read the bridged expressions into typed nodes

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

The expression grammars still call the first parser in five places. Cut from task 167d.
- A creator's dimension and array initializer element: `EXPRESSION`, `Legacy(|parser| parser.expression())` in `src/parser/creators.rs`.
- A call's arguments: `CALL`, `Legacy(|parser| parser.arguments())` in `src/parser/selectors.rs`. `Parser::arguments` is an imperative loop over `expect` and `bump`.
- A lambda's block body: `Legacy(|parser| parser.block())` in `src/parser/lambdas.rs`.
- Term3's last alternative: `Bridge(|parser| parser.primary())` in `src/parser/operators.rs`. It reads a switch expression and reports the leftover errors (`illegal start of expression`, `underscore not allowed here`, the `assert` and `enum` keyword messages), and its result is an `Operand::Leaf` that `Parser::term` threads by hand.
- A for-each or resource name read through `bridged(..., |parser| parser.expect_identifier(...))` in `src/parser/control.rs`.

This task reads them through the typed grammars: `Expression`, a typed argument list projected to `Arguments`, `BlockGrammar`, `SwitchGrammar` with `Fail` for the errors, and `Name`. `Parser::expression`, `block`, `arguments`, `primary`, `select` and `term` go, with `Operand::Leaf` and `Term::Leaf`.

The small tests that call these procedures run the grammars through `Parser::read` and project the result instead, with the same expectations.

## Done when
- None of the five reads goes through the first parser, and the procedures named above are gone
- Every fixture and the dev corpus pass, as before
