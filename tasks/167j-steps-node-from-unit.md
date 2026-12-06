# Read the parse's Node through From<&Unit>

Bounded context: `steps` (`src/steps/`).

Task 168 makes `Unit` hold the typed tree, so its `tree` field goes away and `Node::from(&unit)` projects it. Each context moves off the field first, in its own task, so that task 168 changes only the parser: steps/unused_imports.rs reads `Node::from(&unit)` in place of `unit.tree`.

## Done when
- steps/unused_imports.rs reads no `unit.tree` field, only `Node::from(&unit)`; every fixture passes as before
