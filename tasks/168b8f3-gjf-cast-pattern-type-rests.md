# Visit the type rests of casts and patterns

Bounded context: `gjf` (`src/gjf/`). Third of the staged tasks 168b8f1-168b8f4, after task 168b8f2, whose rests are still empty, so nothing formats differently.

gjf moves each read of a cast's or a pattern's type to the form task 168b8f2 adds, as it reads a type argument:
- src/gjf/visitor/primaries.rs:424 and :430: the cast's type and bounds through `typed_argument_type`
- src/gjf/visitor/pretty.rs:314: the cast's types through `argument_type`
- src/gjf/visitor/patterns.rs:18 and :23: the binding and record pattern's type with its `rest` (a `DeclaredHead` over the type and rest, as `typed_argument_type` builds one)
- src/gjf/visitor/pretty.rs:276 and :286: the pattern's printed type through `type_rest`

After it no code reads `AsRef<TypeOrVoid> for Unrestricted<ArgumentType>`; task 168b8f4 removes it.

## Done when
- The sites above read the new form, and the `..` task 168b8f1 added to the patterns is gone where they read `rest`
- Every fixture and the dev corpus pass, unchanged
