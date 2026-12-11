# Read an annotation's arguments through one sum type

Bounded context: `parser` (`src/parser.rs`, `src/parser/`). After task 168aa3c, which adds `Annotation::unclosed`.

`Annotation` (`src/parser/modifiers.rs`) holds `arguments: Option<Arguments>` beside `unclosed: Option<UnclosedArguments>`, so an annotation with both is representable though the parser never builds one (the sum-types finding on task 168aa3c). The target is one field, `arguments: AnnotationArguments` with `enum AnnotationArguments { Bare, Closed(Arguments), Unclosed(UnclosedArguments) }`. gjf reads `annotation.arguments` (src/gjf/visitor/annotations.rs:52, `typed_annotation`, whose `None` and three `Some(Arguments { .. })` arms the type change breaks), so the change is staged (the one-context rule, scripts/check-one-context.sh), each stage in one context: this task adds a sum view beside the old fields, task 168aa3c2 moves gjf to it, and task 168aa3c3 replaces the fields.

This task adds a borrowed view in `src/parser/modifiers.rs`, `enum Argued<'a> { Bare, Closed(&'a Arguments), Unclosed(&'a UnclosedArguments) }` with `impl<'a> From<&'a Annotation> for Argued<'a>` (a trait impl, as `sg/rules/functions.yml` refuses an inherent one-expression function), matching `(&arguments, &unclosed)` as `(Some(closed), _)`, `(None, Some(unclosed))` and `(None, None)`, so that no arm is unreachable. The parser's readers move to it:
- `From<Annotation> for Tree` (src/parser/modifiers.rs), which projects `arguments` and `unclosed` today
- `annotation` in src/parser/pretty.rs (line 207), which reads only `arguments`, so it prints an unclosed annotation as `@A` where javac's Pretty prints `@A(int)`. Nothing reaches it with an unclosed annotation today; this task keeps the output as it is, matching `Argued::Unclosed(_)` with `Argued::Bare`, and adds no untested branch. Printing `@A(int)` is for a task that has a path reaching it

The old fields stay, so no gjf site breaks.

## Done when
- `Argued` and `From<&Annotation> for Argued` are added, and the parser reads an annotation's arguments only through them, with no behavior change
- `when_parse_with_a_top_level_then_returns_its_tree_or_javac_s_error` keeps its `<T> @A( int f() {}` rows passing
- Every fixture and the dev corpus pass
