# Find unused imports from the typed tree

Bounded context: `steps` (`src/steps/`).

removeUnusedImports walks `Node` for imports, the package, used names and javadoc references, and finds a declaration's doc comment in its leading trivia. On the typed tree it reads the imports and names as fields, and the doc comments from the lexer's tokens before each declaration.

## Done when
- unused_imports reads the typed tree, not `Node::from(&unit)`, and every unused-imports fixture passes
