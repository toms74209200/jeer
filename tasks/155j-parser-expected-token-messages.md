# Spell an expected token as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac reports a missing token as `'<token>' expected`, with the token as javac's Tokens.TokenKind names it, and Spotless prints that message. jeer's `Parser::expect` (`src/parser.rs`) formats it as `{kind:?} expected`, the Debug name of jeer's TokenKind, at every one of its call sites in `src/parser.rs` and `src/parser/`. Found in task 155b's review, oracle against jeer:
- `int x = 1` then `}` in a method: `L3 ... ';' expected` against `3:14: Punct(Semicolon) expected`
- `<T> this` then `.x();` in a constructor: `L4 ... '(' expected` against `3:13: Punct(LParen) expected` (its line is task 155k)
- `tests/fixtures/gjf/reject-missing-paren` (`if (x {`): `L3 ... ')' expected` against `3:10: Punct(RParen) expected`
- `tests/fixtures/gjf/reject-local-synchronized-after-newline` and `-after-comment` (`synchronized R` then `;` in a method body, JavacParser.blockStatement case SYNCHRONIZED, accept(LPAREN)): `L3 ... '(' expected` against `3:17: Punct(LParen) expected`. The line already matches, so the spelling is all that is left. Task 155ca handed these over
- `tests/fixtures/gjf/reject-generic-statement-chained-after-newline` and `-after-comment` (`a < b >`, `c`, `> d;` in a method body, a local variable whose declarators end without `;`): `L4 ... ';' expected` against `4:6: Punct(Semicolon) expected`. The line already matches. Task 155cf handed these over
- `tests/fixtures/gjf/reject-qualified-type-statement-name-then-greater-after-newline` and `-after-comment` (`a.b c`, then `> d;` in a method body, a local variable `a.b c` whose declarator ends without `;`): `L3 ... ';' expected` against `3:10: Punct(Semicolon) expected`. The line already matches. Task 155cl handed these over
- `tests/fixtures/gjf/reject-void-instanceof-array-after-newline` and `-after-comment` (`b = x instanceof void` then `[];`) and `reject-void-cast-array-after-{newline,comment}` (`x = (void` then `[]) y;`): javac reads `void` with no dimensions, so the `[` fails, `';' expected` and `')' expected`, at the end of the `void` (accept reports after the previous token), against `Punct(Semicolon) expected` and `Punct(RParen) expected` there. The line already matches. Task 155cneb handed these over
- `tests/fixtures/gjf/reject-void-cast-intersection-array-after-newline` and `-after-comment` (`x = (A & void` then `[]) y;`): `L3 ... ')' expected` at the end of the `void`; jeer reports `illegal start of type` there until task 155cnec reads `void` as an intersection bound, and then only the spelling is left. Task 155cnec handed these over
- `tests/fixtures/gjf/reject-record-member-without-header-after-newline` and `-after-comment` (`record` then `x;` in a class body, a record whose header is missing, accept(LPAREN)): `L3 ... '(' expected` against `Punct(LParen) expected` at the end of `x`, once task 155cnia reads it as a record. Task 155cnia handed these over
- `class B<T extends void[]> {}`: javac reads `void` with no dimensions and spells the missing `>` as `> expected`, found in task 155cnec's review
- `class A<T {` (typeParametersOpt, accept(GT)): `L1 ... > expected` against `1:11: '>' expected`, from `Parser::close_angle`'s caller in `type_parameters`: javac spells `>` without quotes. Found in task 155cf

`scripts/test-fixtures.sh` checks only that the input is rejected, so these fixtures pass it today (task 155p makes it judge the message).

## Done when
- jeer rejects `reject-missing-semicolon`, `reject-missing-paren`, the two `reject-local-synchronized` and the two `reject-generic-statement-chained` and the two `reject-qualified-type-statement-name-then-greater`, the two `reject-void-instanceof-array`, the two `reject-void-cast-array` and, once task 155cnia reads `record x` as a record and task 155cnec reads `void` there, the two `reject-record-member-without-header` and the two `reject-void-cast-intersection-array` fixtures with their `expected.error` message at their line
- `Parser::expect` reports javac's spelling for every TokenKind it is called with, and every site that reports two expected tokens reports javac's spelling of the pair
