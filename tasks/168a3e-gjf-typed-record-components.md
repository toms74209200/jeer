# Format record components from the typed tree

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

A record header's components are formal parameters as GJF's visitRecordDeclaration writes them (declareOne for each component), but they still go through the `Node` visitor's `formals`. The parser's `Component` holds its type as a projected `Piece`, not a typed `Type`, so its typed visit needs the parser to keep the component's type typed first; after that it is the formal parameter visit of task 168a3a over `RecordHeader`'s components, with no deferral. Found in the review of task 168a3a.

## Done when
- The parser's `Component` holds a typed type, in a parser task first
- Every record component is visited from the typed tree, with no deferral, and annotated dimensions and varargs on a component format as GJF's declareOne does, with oracle fixtures added in a fixtures task first
- Every fixture and the dev corpus pass
