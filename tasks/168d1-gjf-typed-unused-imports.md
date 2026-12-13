# Remove unused imports in gjf from the typed tree

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

removeUnusedImports is google-java-format's own class (`RemoveUnusedImports`), which Spotless's step calls. jeer has it in `steps::unused_imports` (`src/steps/unused_imports.rs`), which walks `Node` for the imports, the package, the used names (the first identifier of a name, class type, qualified name or element value pair) and the doc comments of declarations, and gjf calls it from `gjf::step`. The typed tree's descent is already written once, in `gjf::walk`, and no other context may read it, so the step cannot move onto the typed tree in steps without copying that descent. This task ports the class into gjf as a reader of the walk: the walk offers the constructs it reads (the names above, and the constructs whose doc comments it reads: the compilation unit, the package declaration, the module declaration, type declarations, enum constants, fields, methods and constructors), the imports and package are read as `CompilationUnit`'s fields, and each one's doc comment is read from the lexer's tokens before it.

This is the new form beside the old one: `steps::unused_imports` keeps its `Node` reading, as the pipeline's unused-imports profile still calls it, until task 168d2 makes it name gjf's.

## Done when
- gjf removes unused imports with its own reader of the walk, not `Node::from(&unit)`, and `gjf::step` no longer calls `steps::unused_imports`
- An import referenced only from the javadoc of the compilation unit (a doc comment before the imports, with no package), of the package declaration (`package-info.java`) or of the module declaration is kept, as google-java-format keeps it in both the gjf and unused-imports profiles; each of the three is pinned by an oracle fixture in the gjf profile
- Each construct the walk adds for it is pinned by a white-box test over its shapes, and the reader by white-box tests per path, including the javadoc references
- Every gjf fixture and the dev corpus pass
