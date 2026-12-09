# Read annotations after a top-level method's type parameters

Bounded context: `parser` (`src/parser.rs`, `src/parser/`). After task 168a9, whose gjf reproduces google-java-format's rejection of these forms once the parser reads them.

javac's topLevelMethodOrFieldDeclaration, like a member's, adds annotations after the type parameters to the method's modifiers (annosAfterParams), so it accepts `<T> @A void f() {}` and `<T> @A int f() {}` at top level, where google-java-format then rejects them with its token check (`expected token: '<type>'; generated @ instead`, because javac appends them twice there, task 168a9). Task 166b keeps rejecting the form, as the first parser did, because its fixtures pass on that rejection until gjf's token check for it exists. (From tasks 157ja and 157j.)

The constructor-shaped forms, `<T>` then `@Q B() {}` at the top level or in a class body whose name is not `B`, moved to task 168aa2, after task 168aa1, whose gjf prints a constructor's name from the next input token as GJF does; until then they stay rejected by the parser.

A first attempt found that reading the top-level forms needs gjf first; task 168a9 was cut for that. Its hint for the method forms: in `speculated` in `src/parser/compilation_unit.rs`, skip the annotations after the type parameters with `ANNOTATIONS` instead of returning `None` on `(At, _, Typed)`.

## Done when
- `parse` reads a top-level `<T> @A void f() {}` or `<T> @A int f() {}` as an `Item::Member` shaped as in a class body today, its annotations after the type parameters on the return type (`Returns::Void`'s `annotations`, `Returns::Value`'s `base.annotations`, which gjf's `typed_method` reads there) and not among the modifiers, with a small test of each tree
- Annotations after the type parameters before a constructor-shaped name at the top level stay rejected by the parser, as today
- reject-top-level-method-type-parameters-then-annotation-after-{newline,comment} keep passing at every commit, now through google-java-format's token check, never re-skipped (§8.4), with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line` that hold the token check's message, so a parser rejection would fail them
- The top-level fixtures task 168a9 added (reject-top-level-method-type-parameters-then-annotation-{int,class-type}, reject-top-level-method-type-parameters-then-annotations and reject-top-level-method-annotation-type-parameters-then-annotation) keep passing, now through google-java-format's token check, with the same rows
- Every fixture and the dev corpus pass
