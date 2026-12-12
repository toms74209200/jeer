# Find the annotation and lambda cleanups from the typed tree

Bounded context: `gjf` (`src/gjf/cleanups.rs`). After task 168c1.

After task 168c1 `requests` still walks `Node` for an annotation's empty argument parentheses (kept when a comment sits between the name and the closing parenthesis), for the annotations javac drops between a class type's first name and its next dot (`std::ptr::eq` against the node's children), and for the parentheses around a lambda's single implicit parameter. On the typed tree each is read from its construct: `Annotation` and its `AnnotationArguments`, `ClassType`'s annotated segments, `Lambda`'s `Parameters`.

## Done when
- `ast_cleanups` reads only the typed tree and the unit's tokens: it calls `Node::from` nowhere, and `cleanups.rs` imports nothing from `parser::syntax`
- Each request's shapes (arguments empty or not, commented or not, a dropped annotation or not, one parenthesized implicit parameter or another parameter list) are pinned by white-box tests
- Every gjf fixture and the dev corpus pass
