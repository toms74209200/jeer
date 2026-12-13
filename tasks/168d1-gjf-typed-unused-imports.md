# Remove unused imports in gjf from the typed tree

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

removeUnusedImports is google-java-format's own class (`RemoveUnusedImports`), which Spotless's step calls. jeer has it in `steps::unused_imports` (`src/steps/unused_imports.rs`), which walks `Node` for the imports, the package, the used names (the first identifier of a name, class type, qualified name or element value pair) and the doc comments of declarations, and gjf calls it from `gjf::step`. The typed tree's descent is already written once, in `gjf::walk`, and no other context may read it, so the step cannot move onto the typed tree in steps without copying that descent. This task ports the class into gjf as a reader of the walk: the walk offers the constructs it reads (the names above, and the declarations whose doc comments it reads: type declarations, enum constants, fields, methods and constructors), the imports and package are read as `CompilationUnit`'s fields, and a declaration's doc comment is read from the lexer's tokens before it.

This is the new form beside the old one: `steps::unused_imports` keeps its `Node` reading, as the pipeline's unused-imports profile still calls it, until task 168d2 makes it name gjf's.

## Done when
- gjf removes unused imports with its own reader of the walk, not `Node::from(&unit)`, and `gjf::step` no longer calls `steps::unused_imports`
- Each construct the walk adds for it is pinned by a white-box test over its shapes, and the reader by white-box tests per path, including the javadoc references
- Every gjf fixture and the dev corpus pass
