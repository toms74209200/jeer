# Read modifiers and doc comments from the typed tree

Bounded context: `gjf` (`src/gjf/visitor/declarations.rs`, `declared.rs`, `lambdas.rs`).

`split_modifiers` splits a modifier node's elements at the trailing type annotations, `field_annotation_direction` reads whether a modifier node holds an annotation with arguments, `ModifierItem::Annotation` pairs an annotation with its node, and `markdown_javadoc` finds a declaration's doc comment before the first token of its node.

## Done when
- `split_modifiers` and `field_annotation_direction` read the typed modifiers and annotations, and `ModifierItem` carries no `Node`
- `markdown_javadoc` takes the declaration's first token, read from its type
- Every fixture and the dev corpus pass
