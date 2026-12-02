# Read control statements

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's parseSimpleStatement and parseStatementAsBlock: `if` and `else`, `while`, `do`, `for` and enhanced `for` (their init, update and variables read through task 165aa), `try` with catches and `finally` (its resources read through task 165aa), `return`, `throw`, `break`, `continue`, `assert`, `synchronized`, the empty statement, and parseSimpleStatement's errors: an orphaned `case` or `default`, and `'else' without 'if'`; parseStatementAsBlock, with its error on a declaration as an embedded statement, is task 165a's `Embedded`, which these statements read their bodies through. Cut from task 165; after tasks 165a and 165aa, through whose blocks, statements, for-init and resources it reads. Task 165a's block statements read these statements through the first parser's `statement` (`src/parser/blocks.rs`'s `SIMPLE`); the first parser's `statement` (its dispatch and its arms for these statements; its switch and `yield` arms are task 165c's), `parenthesized`, `for_statement` and `try_statement` go, and `SIMPLE` reads them through the combinators.

The cases the first parser's tasks named, with their fixtures:
- `return o instanceof final String` then `;` on the next line (task 155i): `modifier final not allowed here` on line 3; reject-return-instanceof-final-after-{newline,comment}, which jeer matches since task 164cb

## Done when
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree as task 161 does, with small tests per construct, and the first parser's procedures named above are gone
- The fixtures above pass with javac's message and line, their skip markers deleted, each rejected one, the already-passing ones included, with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Every fixture and the dev corpus pass
- The parse-scaling check passes on deep nesting of control statements (if-else chains, loops, try)
