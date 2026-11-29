# Report annotations after a generic statement type as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's term3 reads type annotations after a type and, unless a `[` or `...` follows them, reports `illegal start of type` at the first annotation (`illegal(annos.head.pos)`). Task 155cn reports the annotations before a `[`; jeer still reads the rest as a bare type and reports `not a statement` at the statement's start. Found in task 155cn and its review, oracle against jeer, each in a method body:
- `a<b> @A x;`: `L3 ... illegal start of type` against `3:5: not a statement`
- `a<b>`, `@A`, `.c;` on three lines: `L4 ... illegal start of type` against `3:1: not a statement`
- after the dimensions (bracketsOpt's `illegal(nextLevelAnnotations.head.pos)`): `a<b>[]`, `@A`, `x;` and `a<b>[]`, `@A`, `.c;`: `L4 ... illegal start of type` against `3:1: not a statement`; `try (a<b>[]` then `@A` then `) {}`: `L4 ... illegal start of type` against `3:7:` the try-with-resources message
- found in the fixtures review, each `L4 ... illegal start of type`: `try (a<b>` then `@A` then `) {}`, `try (a<b>` then `@A` then `x = null) {}` and `try (a<b>[]` then `@A` then `x = null) {}` against `3:11:` the try-with-resources message; `a<b>.c<d>` then `@A` then `x;` and `a<b>[][]` then `@A` then `x;` against `3:5: not a statement`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
