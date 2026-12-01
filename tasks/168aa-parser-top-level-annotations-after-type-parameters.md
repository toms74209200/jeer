# Read annotations after a top-level method's type parameters

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's topLevelMethodOrFieldDeclaration, like a member's, adds annotations after the type parameters to the method's modifiers (annosAfterParams), so it accepts `<T> @A void f() {}` and `<T> @A int f() {}` at top level, where google-java-format then rejects them with its token check (`expected token: '<type>'; generated @ instead`). Task 166 keeps rejecting the form, as the first parser did, because its fixtures pass on that rejection until gjf's token check for it exists; task 168a ports that check. (From task 157ja.)

## Done when
- `parse` reads both at top level with the annotations among the method's modifiers, as in a class body, with a small test of each tree
- reject-top-level-method-type-parameters-then-annotation-after-{newline,comment} keep passing at every commit, now through google-java-format's token check, never re-skipped (§8.4)
