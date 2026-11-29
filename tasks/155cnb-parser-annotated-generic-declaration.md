# Report annotations after a generic declaration type as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac reads type annotations after a type and, unless a `[` follows them, reports `illegal start of type` at the first one (term3's `illegal(annos.head.pos)`). Task 155cna reports this for a generic type that starts a statement or a resource; when modifiers or annotations come first, jeer reads a local variable declaration and reports `<identifier> expected` after the annotations. Found in task 155cna's review, oracle against jeer, each in a method body:
- `final a<b> @A x;`: `L3 ... illegal start of type` against `3:15: <identifier> expected`
- `@A a<b> @B x;`: `L3 ... illegal start of type` against `3:12: <identifier> expected`
- `try (final a<b> @A x = null) {}`: `L3 ... illegal start of type` against `3:20: <identifier> expected`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
