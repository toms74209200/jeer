# Defer no gjf fixture input for a construct

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`). After tasks 168c4a to 168c4d.

After tasks 168c4a to 168c4d, the annotated leader (`src/gjf/visitor/selectors.rs`) still binds `Printing`'s `TryFrom` and defers on its error, which no annotation can give any more. On master today no gjf fixture input and no dev corpus file is deferred.

Deferrals of StringWrapper's first pass and of markdown javadoc stay outside this re-architecture, as do the annotated operand fallbacks of the deferred task 168b4g3. Two unreachable deferrals stay too, as removing them needs a field type that both the parser and gjf read, which the one-context rule and the decision on #442 rule out: `package`'s keyword modifier (`Package.modifiers` is read by the parser's projection and by gjf's walk and visitor) and `token`'s trivia and `Eof` arm (`Token.kind` is the lexer's kind, read across every context).

## Done when
- The annotated leader prints its annotations through `Printing`'s `Display` and returns no `Unformatted::Deferred`
- A small test runs `format` on every gjf fixture input and finds none deferred
- Every gjf and gjf-reflow fixture and the dev corpus pass
