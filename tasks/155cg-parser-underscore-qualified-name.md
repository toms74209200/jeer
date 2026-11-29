# Reject `_` in an annotation name and an import as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's ident() reports `_` where a name is required as `underscore not allowed here`, at the `_`. Task 155cd rejects it after `.` and `::` in an expression. jeer still reads `_` another way in a qualified name that javac reads through qualident(). Found in task 155cd's review, oracle against jeer:
- `@a._ int x;` as a class member (annotation name): `L2 ... underscore not allowed here` against `2:5: illegal start of type`
- `import a._;` (importDeclaration): `L1 ... underscore not allowed here` against `1:9: Punct(Semicolon) expected`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
