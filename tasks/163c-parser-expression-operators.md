# Read operators with the typed combinators

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's unary operators (prefix and postfix), binary operators by its precedence (term2Rest, including `instanceof` with a type or a pattern), the conditional and assignment. A long operator chain is read as term2Rest reads it, with its operand and operator stacks and no recursion per operator (§8.6), so the parse-scaling check holds on long chains.

## Done when
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree, with small tests per operator and per precedence level, and the first parser's procedures for them are gone
- The parse-scaling check passes on long operator chains, and docs/design.md §8.6's recursion item records how chains are read
- Every fixture and the dev corpus pass
