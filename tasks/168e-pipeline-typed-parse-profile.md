# Check the dev corpus with the typed tree

Bounded context: `pipeline` (`src/pipeline.rs`).

The `cst-roundtrip` profile checks that `Node` reproduces a file byte for byte, a property of the lossless CST. On the typed tree the check is that every dev corpus file parses and that its tree's tokens, with the lexer's trivia, are the file's tokens in order. This is the last caller of `Node::from(&unit)`; the `From<&Unit> for Node` impl itself is not flagged as dead code, but the helpers it calls are, so the projection cannot outlive this caller (see below).

## Done when
- The profile reads the typed tree, scripts/check-roundtrip.sh and the parse-scaling check use it, and no context outside the parser reads `Node`
- docs/design.md §8.6's recursion item records the typed tree's cost on the parse-scaling check
- docs/design.md §7's diagram, §7.1's parser row, §8.6's open item on what the parser hands on and §10's node count name the typed tree; the roundtrip and diff-coverage rules and the structure policy (`source text → tokens → CST`) that name the lossless CST are raised with `shampoo ask`, as their wording is the owner's

## Cannot pass on its own
Same shape as issue #442, which the owner settled by deferring both tasks rather than adopting a one-context exception or a transitional dead-code rule. Once the profile reads `Unit::tokens()` instead of `Node::from(&unit)`, clippy `-D warnings` fails with `dead_code` in the parser: the `From<&Unit> for Node` impl does not keep its helpers alive, as `Node` is constructed nowhere else, so `Parser::weave`, `woven`, `thread`, the field `Parser::raw`, `syntax::Element`, `syntax::Node` and `Node::tokens` are all reported. Removing them is task 168f, in the parser. This task and task 168f cannot pass separately; this pair stays held under the ruling of #442, which rejected both a one-context exception and a transitional `dead_code` rule. Revisit when a single-context change removes the dependency. The pipeline change itself is one expression in `Profile::CstRoundtrip`'s step: `unit.tokens()` in place of `parser::syntax::Node::from(&unit).tokens()`.
