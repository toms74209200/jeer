# Read annotations after a method's type parameters before a constructor-shaped name

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's topLevelMethodOrFieldDeclaration, like a member's, adds annotations after the type parameters to the method's modifiers (annosAfterParams), so it accepts `<T> @A void f() {}` and `<T> @A int f() {}` at top level, where google-java-format then rejects them with its token check (`expected token: '<type>'; generated @ instead`), and `<T>` then `@Q B() {}` at the top level of an implicit class, a constructor-shaped member whose name is not the class's (`expected token: 'Q'; generated ( instead`, from task 157j). Task 166b keeps rejecting the form, as the first parser did, because its fixtures pass on that rejection until gjf's token check for it exists; task 168a3's typed method visit writes what GJF's check needs. (From tasks 157ja and 157j.)

The same form in a class body, `<T>` then `@Q B() {}` in `class Ma` (`expected token: 'Q'; generated ( instead`, from task 157j), which the parser also rejects with `illegal start of type`, is this task's too: gjf's typed method visit (task 168a3) writes the annotations after the type parameters, so GJF's token check reports it once the parser reads it.

## Done when
- `parse` reads the three forms at top level with the annotations among the member's modifiers, as in a class body, with a small test of each tree
- Oracle fixtures for the implicit-class constructor, across a newline and a comment, are added in a fixtures task first, and pass with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line` holding `expected token: 'Q'; generated ( instead`
- reject-top-level-method-type-parameters-then-annotation-after-{newline,comment} keep passing at every commit, now through google-java-format's token check, never re-skipped (§8.4), with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line` that hold the token check's message, so a parser rejection would fail them
