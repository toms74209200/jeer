# Read `(` as a parenthesized expression, a cast or lambda parameters

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's analyzeParens decides `(` as a parenthesized expression, a cast (with its intersection types) or explicit or implicit lambda parameters, with its NOLAMBDA condition (JavacParser.java 2036, an implicit lambda read as parentheses); docs/design.md §8.2's point, read through a classifier, javac's analyzeParens, whose variants guard the readers (task 164's answer, §8.6), dispatching a lambda to task 164a's grammar. The first parser's `analyze_parens`, `lambda_start`'s `(` arm, `cast`, `cast_or_primary` and the parenthesized arm of `primary` go.

The cases the first parser's tasks named, with their fixtures:
- the 155h parenthesized fixtures (reject-parenthesized-*)
- NOLAMBDA at analyzeParens (task 164's review, checked on the oracle), with a fixture from task 164-fixtures: javac accepts `case String s when (b) -> 1;`, which jeer rejects (`: or -> expected`)

## Done when
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree as task 161 does, with small tests per construct, and the first parser's procedures named above are gone
- The fixtures above pass with javac's message and line, their skip markers deleted, each rejected one, the already-passing ones included, with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Every fixture and the dev corpus pass
