# Format modifier annotations from the typed tree

Bounded context: `gjf` (`src/gjf/`). Part of task 168b, split from task 168b13.

Task 168b13 ported GJF's visitAnnotation, visitSingleMemberAnnotation and visitAnnotationArgument over the parser's `Annotation` as `typed_annotation` (src/gjf/visitor/annotations.rs), with each element value through the typed expression visit, and calls it where the typed visitor holds the annotation's type: type annotations, dimension and varargs annotations, type test annotations, annotated selects, package annotations, enum constant annotations and type parameter annotations. Left are the annotations among a declaration's modifiers: `modifiers`, `inline_annotations` and `vertical_annotations` take the `Modifiers` node and visit each annotation through the `Node` visitor's `annotation`, also when their caller is a typed visit that holds the declaration's `Modifiers` (`typed_declared`, `typed_parameter`, `typed_field`, `typed_catch`, `typed_variables`, `typed_declare_one`, `typed_compact`, `typed_method`, and `type_declaration` and `typed_enum` through `modifier_annotations`). Those calls should take the typed `Modifiers` beside the node and visit each annotation with `typed_annotation`, while the `Node` callers keep `annotation` until task 168b deletes it.

The `Node` visitor's `annotation` opens a value at zero, with no break before it, only for an element value array, where GJF does so for any NEW_ARRAY, an array creation such as `new int[] {1}` included, so `@Values(new int[] {...})` and `@Values(value = new int[] {...})` on a method break where the oracle does not (fixture decl-annotation-array-creation-values, skipped).

## Done when
- Every annotation among the modifiers of a declaration the typed visitor reaches from its parent's type is visited with `typed_annotation`, from its own type, with no deferral
- decl-annotation-array-creation-values passes with its skip marker deleted
- Every fixture and the dev corpus pass
