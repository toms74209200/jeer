# Read annotations after a constructor-shaped member's type parameters

Bounded context: `parser` (`src/parser.rs`, `src/parser/`). After task 168aa, which reads the method forms, and task 168aa1, whose gjf prints a constructor's name from the next input token, as GJF does, so that GJF's token check rejects these forms once the parser reads them.

javac reads `<T>` then `@Q B() {}`, a constructor-shaped member whose name is not the class's, both at the top level of an implicit class and in a class body such as `class Ma`: the annotations after the type parameters are appended to the modifiers (JavacParser.java 4783-4788 in a class body, 4893-4898 at the top level, twice there, task 168a9), and the member is read as a constructor with InvalidMethDeclRetTypeReq (4805-4811 in a class body, 4932-4938 at the top level), a diagnostic GJF ignores. google-java-format then rejects it with its token check, `expected token: 'Q'; generated ( instead`. Only a name equal to the class's, with annotations after the type parameters, gives `illegal start of type` at the first of them (4809-4810). jeer rejects these forms in the parser today: `illegal start of type` in a class body, and `class, interface, annotation type, enum, record, method or field expected` at the top level, where `speculated` in `src/parser/compilation_unit.rs` returns `None` for annotations after type parameters before `Ident (` (task 168aa keeps that).

The fixtures and their oracle messages, added in commit 0c8fe1c, passing unskipped on the parser's rejection until this task:
- reject-top-level-constructor-type-parameters-then-annotation-after-newline: `L1 google-java-format(google-java-format) error: expected token: 'Q'; generated ( instead`
- reject-top-level-constructor-type-parameters-then-annotation-after-comment: `L1 google-java-format(google-java-format) error: expected token: 'Q'; generated ( instead`
- reject-member-constructor-type-parameters-then-annotation-after-newline: `L2 google-java-format(google-java-format) error: expected token: 'Q'; generated ( instead`
- reject-member-constructor-type-parameters-then-annotation-after-comment: `L2 google-java-format(google-java-format) error: expected token: 'Q'; generated ( instead`

Hints from task 168aa's first attempt:
- `TypeContext::Other` becomes `TypeContext::Class(Option<Lexeme>)`, holding the class's or enum's name, and `None` for anonymous class bodies, enum constant bodies and the top level, javac's `names.empty`
- Port javac's constructor check (JavacParser.java 4805-4811) in `declared` in `src/parser/declarations.rs`: annotations after the type parameters before a name equal to the class's give `illegal start of type` at the first of them; otherwise the member is read as `Head::Constructor`, with the annotations appended to `Method.modifiers` after the leading ones
- In `speculated`, read annotations after type parameters before `Ident (` as a member too
- Putting the appended annotations in the projection's `Modifiers` node panics in `weave` (`slice index starts at 15 but ends at 7`), as weave and thread in `src/parser.rs` order lexemes by source; the node that holds them goes after the `TypeParameters` node, outside the `Modifiers` node, so gjf's `typed_method` does not print them
- With task 168aa1 not done, jeer's gjf rejected them with `expected token: '@'; generated B instead`

To check on the oracle first: in a record, javac sets COMPACT_RECORD_CONSTRUCTOR for `Ident {` whose name is not the record's too (4813-4815), so `record R() { <T> @Q B {} }` would be a compact constructor. The first attempt read it as `Head::Compact` and formatted it with exit 0, and `Member::Compact` has no type parameters, so `<T>` and the annotations drop from the tree. jeer rejects `record R() { <T> R {} }` and `record R() { <T> B {} }` today with gjf's token check (`expected token: '<'; generated R instead`) and `record R() { <T> @Q B {} }` with `illegal start of type`. Run the oracle on these before reading the record form; a mismatch in what gjf prints is a gjf task.

## Done when
- `parse` reads a constructor-shaped member whose name is not the class's, with annotations after its type parameters, at the top level or in a class body, as `Returns::Constructor` with the annotations after the type parameters appended to `Method.modifiers` after the leading ones, projected in a node after the `TypeParameters` node and outside the `Modifiers` node, with a small test of each tree; a name equal to the class's keeps `illegal start of type`
- The four fixtures above keep passing at every commit, now through google-java-format's token check, with a row each in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line` holding their message
- The record forms above match the oracle, or are recorded in a task file of the context that differs
- Every fixture and the dev corpus pass
