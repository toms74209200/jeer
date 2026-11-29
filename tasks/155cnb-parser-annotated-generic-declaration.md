# Report annotations after a generic declaration type as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac reads type annotations after a type and, unless a `[` follows them, reports `illegal start of type` at the first one (term3's `illegal(annos.head.pos)`). Task 155cna reports this for a generic type that starts a statement or a resource; when modifiers or annotations come first, jeer reads a local variable declaration and reports `<identifier> expected` after the annotations. Found in task 155cna's review, oracle against jeer, each in a method body:
- `final a<b> @A x;`: `L3 ... illegal start of type` against `3:15: <identifier> expected`
- `@A a<b> @B x;`: `L3 ... illegal start of type` against `3:12: <identifier> expected`
- `try (final a<b> @A x = null) {}`: `L3 ... illegal start of type` against `3:20: <identifier> expected`
- found in its fixtures task, each `L4 ... illegal start of type` with the annotation on the next line against `<identifier> expected` on the first: `final a<b>[]` then `@A` then `x;`, `final a` then `@A` then `x;`, `final int` then `@A` then `x;` (bracketsOpt's `illegal(nextLevelAnnotations.head.pos)`), and `for (final a<b>` then `@A` then `x : y) {}`
- found in the review of its fixtures task, each `L4 ... illegal start of type` against `<identifier> expected` on line 3: `@A a<b>[]`, `@A a` and `@A int` then `@B` then `x;`; `try (@A a<b>` then `@B` then `x = null) {}` and `for (@A a<b>` then `@B` then `x : y) {}`; `for (final a` and `for (final int` then `@A` then `x : y) {}`; `try (final a` then `@A` then `x = null) {}`; `final a<b>.c` and `final a<b>[][]` then `@A` then `x;`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
