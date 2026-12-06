# Expose the parser's expression types to gjf

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

Task 167k exposed the declaration and statement types to the gjf visitor over the typed tree (docs/design.md §7.1); the fields of `Assigned` and `Conditioned`, and `Operation`, `Operand`, `Branches` and the types under them (selectors, lambdas, creators, literals, names, annotated names) with their fields, are still `pub(super)`, so tasks 168b1 to 168b7 cannot read them. This task makes them `pub(crate)`, as task 167k did, changing no grammar.

## Done when
- The expression types and their fields the gjf visitor reads are `pub(crate)`, with no change to the parser's grammar or trees
- Every fixture and the dev corpus pass
