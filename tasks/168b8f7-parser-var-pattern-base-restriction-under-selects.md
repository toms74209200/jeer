# Restriction of a restricted base under selects differs between casts and patterns

Bounded context: `parser` (`src/parser/`). Found in the review of task 168b8f4; staged after task 168b8f6 (gjf), which gives these cases the oracle's message once the parser accepts them.

Since task 168b8f4 a cast and a pattern read their type with `Selects` (src/parser/types.rs). The cast checks the restricted names only of a type with no selects (`UNRESTRICTED_SELECTED_TYPE_OR_VOID`'s `Selection::Plain` arm), as javac's restrictedTypeName looks only at an IDENT or a TYPEARRAY of one, never through a select. The pattern (`patterned`, src/parser/patterns.rs) runs `ty.restriction()` on the base before the selects, so a top-level pattern whose base is `var[]` is refused in the parser, although javac's parsePattern accepts it (it drops the type, see task 168b8f6) and only GJF's token check refuses it. Each case wrapped in `class C { void m() { switch (o) { ... } } }`, checked with `scripts/oracle.sh gjf`, JDK 25, and `jeer --stdin --profile gjf`:
- `case var[].x y -> {}`: oracle `L1 google-java-format(google-java-format) error: expected token: '['; generated y instead`; jeer `1:43: 'var' is not allowed here`
- `case var[].x(int y) -> {}`: oracle `L1 google-java-format(google-java-format) error: expected token: 'var'; generated ( instead`; jeer `1:43: 'var' is not allowed here`

A type test's type is read the same way, and javac's instanceof reads it with unannotatedType(false) (JavacParser 1245), whose restrictedTypeName does not look through a select either, so the oracle keeps the type and formats these, wrapped in `class C {\n  void m() {\n    ...\n  }\n}\n` (found in task 168b8f6):
- `b = o instanceof var[].x var;` and `b = o instanceof var[].x(int y);`: oracle formats each unchanged; jeer `3:25: 'var' is not allowed here`

A component pattern skips the `var` restriction, so `case R(var[].x y) -> {}` already reaches the gjf visitor (task 168b8f6). The casts `v = (var[].x) a;` and `v = (A & var[].x) a;` are accepted by both the oracle and jeer, unchanged.

## Done when
- The pattern checks the restricted names only of a type with no selects, as the cast does, with a small test of each case above
- `jeer --stdin --profile gjf` refuses each `case` above with the oracle's message, each in a rejected fixture added in a fixtures commit first, skipped, with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- `jeer --stdin --profile gjf` formats the two type tests above unchanged, in a formatted fixture added in the fixtures commit, skipped, with a row in `when_format_with_oracle_fixtures_then_returns_what_google_java_format_returns`
- `case var y -> {}` and `case var[] y -> {}` are still refused as before
- Every fixture and the dev corpus pass
