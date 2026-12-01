# Read statements and blocks

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

Blocks and every statement of javac's blockStatement and parseSimpleStatement: local variables and classes, `if`, loops (a for loop's init and update as javac reads them, at a statement's start in EXPR | TYPE), `try` with resources, `switch` statements and expressions with their labels (javac's analyzePattern: patterns, record patterns, guards, `default`), `yield`, `assert`, `synchronized`, labels and expression statements (javac's checkExprStat).

The first parser's tasks recorded this case with no fixture yet, oracle against the first parser (task 155i, from task 155's review):
- `return o instanceof final String` then `;` on the next line: `L3 ... modifier final not allowed here`, which the first parser formats

## Done when
- Oracle fixtures for the case above, across a newline and a comment, are added in a fixtures task first
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree as task 161 does, with small tests per construct, and the first parser's procedures for them are gone
- The fixtures of the case above pass with javac's message and line, their skip markers deleted, each with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Every fixture and the dev corpus pass
- The parse-scaling check passes on deep nesting of these constructs, and docs/design.md §8.6's recursion item records how nesting is read
