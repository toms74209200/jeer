# Spell an expected token as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac reports a missing token as `'<token>' expected`, with the token as javac's Tokens.TokenKind names it, and Spotless prints that message. jeer's `Parser::expect` (`src/parser.rs`) formats it as `{kind:?} expected`, the Debug name of jeer's TokenKind, at every one of its call sites in `src/parser.rs` and `src/parser/`. Found in task 155b's review, oracle against jeer:
- `int x = 1` then `}` in a method: `L3 ... ';' expected` against `3:14: Punct(Semicolon) expected`
- `<T> this` then `.x();` in a constructor: `L4 ... '(' expected` against `3:13: Punct(LParen) expected` (its line is task 155k)

`scripts/test-fixtures.sh` checks only that the input is rejected, so `tests/fixtures/gjf/reject-missing-semicolon` (oracle `';' expected`) passes today.

## Done when
- Oracle-rejected fixtures, `reject-missing-semicolon` among them, are cases of gjf's `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message`, and pass
- `Parser::expect` reports javac's spelling for every TokenKind it is called with
