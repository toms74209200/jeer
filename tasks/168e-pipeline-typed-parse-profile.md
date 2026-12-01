# Check the dev corpus with the typed tree, and drop the projection

Bounded context: `pipeline` (`src/pipeline.rs`), with the parser's projection removed (see below).

The `cst-roundtrip` profile checks that `Node` reproduces a file byte for byte, a property of the lossless CST. On the typed tree the check is that every dev corpus file parses and that its tree's tokens, with the lexer's trivia, are the file's tokens in order. This is the last caller of `Unit::tree()`, which is dead once it moves, so this task removes the projection and `parser::syntax` with it, an exception to the one-context rule raised with `shampoo ask` as in task 168.

## Done when
- The profile reads the typed tree, scripts/check-roundtrip.sh and the parse-scaling check use it, and `Unit::tree()` and `parser::syntax` are removed
- docs/design.md §8.6's recursion item records the typed tree's cost on the parse-scaling check
- docs/design.md §7's diagram, §7.1's parser row, §8.6's open item on what the parser hands on and §10's node count name the typed tree; the roundtrip and diff-coverage rules and the structure policy (`source text → tokens → CST`) that name the lossless CST are raised with `shampoo ask`, as their wording is the owner's
