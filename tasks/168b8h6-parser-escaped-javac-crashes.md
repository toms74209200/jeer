# Report javac's crash on annotated referenced type tests at LINE_UNDEFINED

Bounded context: `parser` (`src/parser.rs`, `src/parser/`). After task 168b8h5, which locates a rejection without a line.

javac's insertAnnotationsToMostInner (JavacParser 5350-5357) calls TreeInfo.typeIn on an annotated type test whose type ends in a method reference, which throws an AssertionError that escapes GJF without a diagnostic, so it is reported without a line: `a instanceof @A B<T>[]::m` gives `LINE_UNDEFINED google-java-format(java.lang.AssertionError) Unexpected type tree: B<T>[]::m (...)`. No context outside the parser reads `ParseError`'s fields any more (`steps::unused_imports` converts it with `Rejection::from`), so the sum type is possible in the parser alone. `ParseError` becomes a sum type separating a located diagnostic from an escaped javac crash, which carries no offset, the type-test crash in `src/parser/instanceof.rs` builds the latter, and `From<ParseError> for Rejection` gives it the line-less position.

## Done when
- `ParseError` is a sum type, such as `enum ParseError { Diagnostic { offset, message }, Crash { message } }`: a crash holds no offset, and no flag beside shared fields tells the two apart
- Only the type-test crash is an escaped one
- These five fixtures pass with the oracle's message, each with a row in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line` (`src/gjf.rs`), whose rows compare an optional line, none for `LINE_UNDEFINED`:
  - reject-instanceof-annotation-generic-array-method-reference
  - reject-instanceof-annotation-array-select-array-method-reference
  - reject-instanceof-annotation-final-generic-array-method-reference
  - reject-instanceof-annotation-final-method-reference-operators
  - reject-annotated-segment-call-annotation-annotated-generic-array-method-references
- Every fixture and the dev corpus pass
