# Read a type test's type in TYPE mode

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's instanceof (term2Rest) reads optFinal, then the type with unannotatedType, term3 in TYPE mode with term3Rest's TYPE-mode selectors after brackets, and decides a pattern or a type only after it (an IDENTIFIER, `(` or `_` gives a pattern with the type read; otherwise checkNoMods, then the type); docs/design.md §8.2's type-or-expression point, a cover read before the decision (task 164's answer, §8.6). TARGET's lookahead for a pattern, SELECTED and BRACKETED (task 163c) give way to this reading. Split from task 164c.

The cases the first parser's tasks named, with their fixtures:
- a select after a type test's dimensions (task 163c's review, checked on the oracle): javac reads `a instanceof B[].x;` and `B[].x y` with term3Rest's TYPE-mode select after brackets, where jeer's type grammar stops at the `]` and reports `';' expected`, and `a instanceof final B[].x[ b;`, where javac reads the select and then bracketsOpt (`']' expected`) before checkNoMods and jeer reports `modifier final not allowed here`; oracle fixtures first

## Done when
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree as task 161 does, with small tests per construct, and TARGET's pattern lookahead, SELECTED and BRACKETED are gone
- The fixtures above pass with javac's message and line, their skip markers deleted, each rejected one, the already-passing ones included, with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Every fixture and the dev corpus pass
