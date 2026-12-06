# Format expressions and types from the typed tree

Bounded context: `gjf` (`src/gjf/`).

GJF's JavaInputAstVisitor for expressions and types over the new parser's types, replacing the visitor's procedures for these constructs, with no deferral. Cut into task 167r (the parser exposes its expression types) and tasks 168b1 to 168b12 (types, primaries, operators, dot chains, calls and method references, lambdas, class instance creations, switch expressions, casts with type tests and patterns, type arguments before a switch expression, array creations, type positions, annotated types), which hold the cases the first parser's visitor tasks held. This task closes it once they are done: the `Node` visitor's procedures for expressions and types go, and the visitor reads the projection no more.

## Done when
- Tasks 167r and 168b1 to 168b12 are done
- Every expression and type is reached from its parent's type, so none is handed to the `Node` visitor
- The visitor calls the projection no more (cleanups and reflow do until task 168c), and the `Node` visitor's expression and type procedures are deleted
- Every fixture and the dev corpus pass
