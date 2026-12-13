# Defer no gjf fixture input for a construct

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`). After tasks 168c4a to 168c4e.

After tasks 168c4a to 168c4e, the deferrals left in the visitor are `package`'s keyword modifier, the `non-sealed` run, `token`'s trivia arm and the annotated leader's unprinted annotation (`src/gjf/visitor/selectors.rs`). Deferrals of StringWrapper's first pass and of markdown javadoc stay outside this re-architecture, as do the annotated operand fallbacks of the deferred task 168b4g3, which no parsed input reaches. On master today no gjf fixture input and no dev corpus file is deferred.

## Done when
- gjf reads the typed package annotations, the `non-sealed` modifier and the narrowed token kind, and none of those visits returns `Unformatted::Deferred`; the annotated leader's deferral goes if task 168c4c made every annotation printable
- A small test runs `format` on every gjf fixture input and finds none deferred
- Every gjf and gjf-reflow fixture and the dev corpus pass
