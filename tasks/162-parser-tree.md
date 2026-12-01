# Project constructs as a tree of pieces woven with their trivia

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

Task 161 projects a construct into `Element`s and `Parser::weave` finds each token's trivia by walking them with a significant position. The bridge into the first parser (task 162-parser-woven) needs pieces that are not tokens at a position: an element a first-parser procedure built with its trivia inside, and an element the first parser wove before the construct started (a package's or a module's modifiers). Make the projection build a `Tree` of `Piece`s (a token with its position, a nested tree, an already woven element) and `weave` thread the trivia through them, with the package, import and module projections and their modifiers inside the tree.

## Done when
- `project` returns a `Tree` of `Piece`s, `weave` turns a `Tree` into the node, and `compilation_unit` and `module` push the woven node, with a small test per piece
- Every fixture and the dev corpus pass as before
