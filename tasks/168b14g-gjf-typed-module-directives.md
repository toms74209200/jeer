# Format a module declaration from its typed body

Bounded context: `gjf` (`src/gjf/visitor/declarations.rs`, `expressions.rs`).

`module_declaration` reads the `open` keyword, the name and the directives from the module's node, `directive` formats each directive node, and `qualified_name` formats a name node; `package` reads its annotations' nodes. The parser already gives `ModuleBody`, `Directive` and `QualifiedName` to gjf.

## Done when
- `module_declaration`, `directive` and `qualified_name` read `Module`, `Directive` and `QualifiedName`, and none of them takes a `Node`
- Every module fixture, every fixture and the dev corpus pass
