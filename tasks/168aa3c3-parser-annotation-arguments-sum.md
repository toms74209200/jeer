# Hold an annotation's arguments in one sum type

Bounded context: `parser` (`src/parser.rs`, `src/parser/`). After task 168aa3c2, the last gjf reader of the old fields.

Task 168aa3c1 adds the view `Argued` of an annotation's arguments, and task 168aa3c2 moves gjf to it. This task removes the old form: `Annotation` (`src/parser/modifiers.rs`) holds `arguments: AnnotationArguments` with `enum AnnotationArguments { Bare, Closed(Arguments), Unclosed(UnclosedArguments) }` and no `unclosed` field, so an annotation with both closed and unclosed arguments cannot be built. `From<&Annotation> for Argued` becomes a match on the one field and stays, read by the printer and by gjf. The parser sites the change touches: the two constructors in `AnnotationGrammar` (`arguments.map_or(AnnotationArguments::Bare, AnnotationArguments::Closed)`) and `UnclosedAnnotation`, and `From<Annotation> for Tree`.

It breaks no gjf site once task 168aa3c2 is done. `cargo check` on a scratch copy is run again before this task is taken, and any gjf site it breaks becomes a gjf task sorted before it.

## Done when
- `Annotation` holds `arguments: AnnotationArguments` and no `unclosed` field, with no behavior change
- Every fixture and the dev corpus pass
