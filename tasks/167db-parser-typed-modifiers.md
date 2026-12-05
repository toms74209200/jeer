# Read modifiers into typed nodes

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

Several grammars read modifiers through the first parser's procedures and hold the result woven. Cut from task 167d, after task 167da, whose typed annotations the modifiers hold.
- Local declarations read them through `Legacy(|parser| parser.modifiers_node())` (`MODIFIERS` in `src/parser/blocks.rs`).
- Lambda parameters read them through `Bridge(|parser| parser.modifiers_node())` (`src/parser/lambdas.rs`).
- Patterns read them through `parser.pattern_modifiers()`: via `Legacy` in `src/parser/control.rs`, via `Bridge` in `src/parser/instanceof.rs` and `src/parser/patterns.rs`.
- `Tested`, the lambda parameters and the patterns keep them as `Woven`.

This task reads `ModifiersGrammar` and `PatternModifiersGrammar` (task 166a) in their place and keeps their typed output. `Parser::modifiers_node` and `Parser::pattern_modifiers` go.

The small tests that call the two procedures run the two grammars instead, with the same expectations.

## Done when
- No grammar reads modifiers through `Legacy` or `Bridge`, no node holds modifiers as `Woven`, and the two procedures are gone
- Every fixture and the dev corpus pass, as before
