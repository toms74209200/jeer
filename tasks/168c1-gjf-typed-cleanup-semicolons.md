# Find the semicolons cleanups remove from the typed tree

Bounded context: `gjf` (`src/gjf/cleanups.rs`).

`ast_cleanups` builds `Node::from(unit)` and walks it in `requests` for the semicolons javac drops: those outside every member of the compilation unit and of a type body (a class, interface, enum, record or annotation body, an anonymous class body and an enum constant's body, keeping an enum's separator after its constants), and an empty statement in a block or switch group. Nested type bodies and blocks sit anywhere in the tree, inside members, statements, lambdas and expressions, so the typed reading reaches every one of them. The other requests (empty annotation arguments, javac's dropped class type annotations, a lambda's parenthesized parameter) stay on `Node` until task 168c2.

## Done when
- The semicolon requests are read from the typed tree (`unit.unit`) and its tokens, with no `Node`, `NodeKind` or pointer identity
- Each new function that finds a type body, block or member span is pinned by a white-box test over its shapes
- Every gjf fixture and the dev corpus pass
