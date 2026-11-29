# Spell an expected token as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac reports a missing token as `'<token>' expected`, with the token as javac's Tokens.TokenKind names it, and Spotless prints that message. jeer's `Parser::expect` (`src/parser.rs`) formats it as `{kind:?} expected`, the Debug name of jeer's TokenKind, at every one of its call sites in `src/parser.rs` and `src/parser/`. Found in task 155b's review, oracle against jeer:
- `int x = 1` then `}` in a method: `L3 ... ';' expected` against `3:14: Punct(Semicolon) expected`
- `<T> this` then `.x();` in a constructor: `L4 ... '(' expected` against `3:13: Punct(LParen) expected` (its line is task 155k)
- `tests/fixtures/gjf/reject-missing-paren` (`if (x {`): `L3 ... ')' expected` against `3:10: Punct(RParen) expected`
- `tests/fixtures/gjf/reject-local-synchronized-after-newline` and `-after-comment` (`synchronized R` then `;` in a method body, JavacParser.blockStatement case SYNCHRONIZED, accept(LPAREN)): `L3 ... '(' expected` against `3:17: Punct(LParen) expected`. The line already matches, so the spelling is all that is left. Task 155ca handed these over
- `tests/fixtures/gjf/reject-malformed-generic` (`List<String x;`): `L2 ... > or ',' expected` against `2:15: '>' expected`, from `Parser::fail` in `src/parser.rs` rather than `expect`: javac reports two expected tokens (compiler.err.expected2) without quotes around `>`, as it does for `: or -> expected` in task 155c

`scripts/test-fixtures.sh` checks only that the input is rejected, so these fixtures pass it today (task 155p makes it judge the message).

## Done when
- jeer rejects `reject-missing-semicolon`, `reject-missing-paren`, `reject-malformed-generic` and the two `reject-local-synchronized` fixtures with their `expected.error` message at their line
- `Parser::expect` reports javac's spelling for every TokenKind it is called with, and every site that reports two expected tokens reports javac's spelling of the pair
