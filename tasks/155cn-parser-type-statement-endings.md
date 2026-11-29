# Report the other TYPE-mode statement endings as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's term3Rest reads type annotations before a `[` in TYPE mode, and a try resource that is an array type reaches resource()'s check. Task 155cf reports the endings of a statement that starts with type arguments, but not these. The embedded `if (x) a<b> c;` is task 155ch's. Found in task 155cf's review, oracle against jeer, each in a method body:
- `a<b>`, `@A`, `[0];` on three lines (an annotation before `[`): `L5 ... ']' expected` against `3:5: not a statement`
- `try (a<b>` then `[]) {}`: `L4 ... the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable` against `4:5: illegal start of expression`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
