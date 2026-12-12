# Defer no gjf fixture input for a construct

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`). After tasks 168c1 to 168c3b.

`format` returns `Unformatted::Deferred`, which `step` turns into the unchanged input, from the visitor's token checks, from missing commas or items in argument, initializer and declaration lists, and from shapes the typed visits do not handle yet (`when_format_with_constructs_of_later_tasks_then_returns_deferred` in `src/gjf.rs` lists inputs that still reach it). Deferrals of StringWrapper's first pass and of markdown javadoc stay outside this re-architecture, as do the annotated operand fallbacks of the deferred task 168b4g3, which no parsed input reaches.

## Done when
- A small test runs `format` on every gjf fixture input and finds none deferred for a construct
- Every input that test or the dev corpus finds deferred is formatted as GJF does, pinned by an oracle fixture, and a deferral no input reaches is removed
- Every gjf and gjf-reflow fixture and the dev corpus pass
