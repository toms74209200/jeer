# Read an annotation's arguments through the parser's sum view

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`). After task 168aa3c1, which adds `Argued` and `From<&Annotation> for Argued`.

gjf reads the old form at one site, which task 168aa3c3's type change breaks: src/gjf/visitor/annotations.rs:52, `typed_annotation`, `match &annotation.arguments` with a `None` arm and three `Some(Arguments { .. })` arms. gjf never reads `Annotation::unclosed`, so today an unclosed annotation (`<T> @A( int f() {}`) takes the `None` arm.

This task matches `Argued::from(annotation)` there instead, with no behavior change: `Argued::Bare | Argued::Unclosed(_)` takes what the `None` arm does now, and the three `Some(Arguments { .. })` arms become `Argued::Closed(Arguments { .. })`. Visiting the unclosed arguments as GJF does is task 168aa3d, which comes after this task and extends this `Unclosed` arm.

## Done when
- src/gjf/visitor/annotations.rs reads an annotation's arguments only through `Argued`, and gjf names neither `Annotation::arguments` nor `Annotation::unclosed`
- Every fixture and the dev corpus pass
