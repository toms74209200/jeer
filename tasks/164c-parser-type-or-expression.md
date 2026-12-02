# Read a name that starts a type or an expression

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

A type or an expression (docs/design.md §8.2): a name that starts a type in an expression (`List<String>::new`, `a.b[]::new`, `A[].class`, `int[].class`, `void.class`), `<` after a name as less-than or type arguments (javac's isUnboundMemberRef), and the TYPE-mode reading after a type test's type; read with task 164's answers. The first parser's `primary` name arm's probes (`name_end`, `member_ref`, `member_ref_close`, `annotation_values_end`, `member_ref_type`, `expression_type`) and its `void` and primitive arms go, and TARGET's SELECTED and BRACKETED (task 163c) give way to the TYPE-mode reading.

The cases the first parser's tasks named, with their fixtures (those without one yet from task 164-fixtures):
- a plain name before `.class` or `::` (`a.class`, `a.b::c`, `A::<T>f`, `a::new`), which javac reads from an Ident through the qualident loop's CLASS case and term3Rest's COLCOL; the first parser's name arm reads it with its type probe into a ClassType, which task 163a keeps bridged, so the cover decides it with the other names that start a type
- a select after a type test's dimensions (task 163c's review, checked on the oracle): javac reads `a instanceof B[].x;` and `B[].x y` with term3Rest's TYPE-mode select after brackets, where jeer's type grammar stops at the `]` and reports `';' expected`, and `a instanceof final B[].x[ b;`, where javac reads the select and then bracketsOpt (`']' expected`) before checkNoMods and jeer reports `modifier final not allowed here`; oracle fixtures first
- NOLAMBDA through the index after a name (task 164b's review, checked on the oracle): javac reads the first index after a name in term3's IDENTIFIER arm (the ident loop's LBRACKET case, `term()`, JavacParser.java about 1580) and later ones in term3Rest, both keeping NOLAMBDA, so it reads the index of `case String s when a[(b) -> c] -> {}` with term(), which keeps NOLAMBDA, and reports `']' expected` on line 4, where the first parser's primary reads it in lambda mode through `select(base, REST)` and accepts it; task 164b's RestSelector takes the mode, so the name arm passes its own; an oracle fixture, across a newline and a comment, first

## Done when
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree as task 161 does, with small tests per construct, and the first parser's procedures named above are gone
- The fixtures above pass with javac's message and line, their skip markers deleted, each rejected one, the already-passing ones included, with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Oracle fixtures for the index case above are added in a fixtures commit first, and pass with javac's message and line, each with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Every fixture and the dev corpus pass
