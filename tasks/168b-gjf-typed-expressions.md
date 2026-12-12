# Format expressions and types from the typed tree

Bounded context: `gjf` (`src/gjf/`).

GJF's JavaInputAstVisitor for expressions and types over the new parser's types, with no deferral. Tasks 167r and 168b1 to 168b12 ported each construct, and no typed parent hands a construct to the `Node` visitor any more: its `scan` and its procedures for statements, declarations, expressions and types are removed. What is left is the visitor's reading of the projection beside the typed tree: each typed visit still takes the construct's `Node` and walks its children in step with the type, for `sync` and `span` (comment and token checks, `actual_size`), for the nodes of its children, for the layout of array initializers (`node_cell`, `node_length`, `expression_kind`), for module directives and their names (`directive`, `qualified_name`), and `format_cleaned` builds the token input from `Node::from(unit)`.

## Done when
- Every typed visit takes only its construct's type: sync points, spans and sizes come from the construct's own tokens, and no visit receives or walks a `Node`
- The visitor calls the projection no more (cleanups and reflow do until task 168c)
- Every fixture and the dev corpus pass
