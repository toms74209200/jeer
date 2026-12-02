# Read case labels and patterns

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

A switch's case labels and the patterns they and `instanceof` hold: javac's parseCaseLabel with optFinal and analyzePattern (a pattern, a record pattern, or a constant read with term(EXPR | NOLAMBDA)), `case null, default` and DefaultLabelNotAllowed, and parsePattern with its components and the annotated-type scan over a record pattern's types. Cut from task 165c, whose switch blocks (`src/parser/switch.rs`) read the labels through the first parser's `case_labels` (`SwitchLabel`'s Bridge) and its guard by parseGuard; `instanceof` reads a record pattern's components through the first parser's `pattern` (`src/parser/instanceof.rs`'s `PATTERN`). The first parser's `case_labels`, `case_element`, `analyze_pattern`, `pattern` and `case_constant` go.

The cases the first parser's tasks named, with their fixtures:
- the case-label forms of task 155h's fixtures (#265), which the first parser matches since #266; parseCaseLabel's analyzePattern decides them (task 164's answer, docs/design.md §8.6)
- a nested record pattern's annotated type (task 164cb's review, checked on the oracle): parsePattern's TreeScanner over a component's type reports `annotations not allowed on record patterns` at the outermost annotated type, where jeer, reading components through the first parser's `pattern`, accepts it; reject-{instanceof,case}-nested-record-annotated-type-after-{newline,comment}

## Done when
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree as task 161 does, with small tests per construct, and the first parser's procedures named above are gone
- The fixtures above pass with javac's message and line, their skip markers deleted, each rejected one, the already-passing ones included, with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Every fixture and the dev corpus pass
