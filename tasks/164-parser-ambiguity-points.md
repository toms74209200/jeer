# Settle the ambiguity points' questions on the oracle

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

docs/design.md §8.2's points are each read as a cover of what the alternatives share, refined to one alternative once the context decides (§8.5); tasks 164a to 164d read them. Before that code, the §8.6 questions are settled on the oracle's rejected fixtures: whether a refined cover reports javac's position and first error where javac rejects in the middle of a term, and how a lookahead decision that changes the diagnostic (`(` and case labels) is a proof rather than a bare decision.

## Done when
- The §8.6 questions above are answered in docs/design.md §8.6 with the fixtures that settle them, among the fixtures that exist when this task starts (those of task 164-fixtures and the lambda, parenthesized and case-label fixtures tasks 164a, 164b and 165 name)
