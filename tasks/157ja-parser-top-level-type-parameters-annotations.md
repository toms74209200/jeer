# Accept annotations after a top-level method's type parameters as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's topLevelMethodOrFieldDeclaration, like a member's, adds annotations after the type parameters to the method's modifiers (annosAfterParams); google-java-format then rejects the top-level method with its own token check, which task 157j ports for annotations after type parameters. jeer's top_level_start does not read annotations there and reports `class, interface, annotation type, enum, record, method or field expected`. Moved out of task 155cv, whose review found that `expected token: 'void'; generated @ instead` is google-java-format's error, not javac's. Oracle against jeer:
- `<T> @A void f() {}` and `<T> @A int f() {}` at top level: javac accepts both, google-java-format reports `expected token: '<type>'; generated @ instead`, against jeer's `1:1: class, interface, annotation type, enum, record, method or field expected`

## Done when
- The parser reads `<T> @A void f() {}` and `<T> @A int f() {}` at top level with the annotations among the method's modifiers, as it does in a class body, and a construct row holds each tree
- The fixtures reject-top-level-method-type-parameters-then-annotation-after-{newline,comment} keep passing at every commit, never re-skipped (§8.4): they pass today on jeer's rejection, and once the parser accepts the method they pass with google-java-format's token check, which task 157j, sorted before this one, ports
