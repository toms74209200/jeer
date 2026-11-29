# Reject `_` in the other names javac reads through qualident()

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's ident() reports `_` where a name is required as `underscore not allowed here`, at the `_`. Task 155cg rejects it after the `.` of a member annotation name and a single-type import. javac reads the other qualified names below through qualident() and ident() as well. Found in the review of task 155cg's fixtures, oracle against jeer:
- `package a.` / `_;`: `L2 ... underscore not allowed here` against `1:10: Punct(Semicolon) expected`
- `import static a.` / `_;` and `import static a.` / `_.b;`: L2 against `1:16: Punct(Semicolon) expected`
- `import a.` / `_.*;`: L2 against `1:9: Punct(Semicolon) expected`
- `import` / `_;`: L2 against jeer formatting it (dropping the import)
- `@` / `_ int x;` as a member: L3 against jeer formatting it (`@_ int x;`)
- `@a.` / `_.b int x;` and `@a.` / `_(1) int x;` as members: L3 and L5 against `illegal start of type` at the `@`
- local `@a.` / `_ int x;` in a method body: L4 against `3:7: illegal start of type`
- parameter `void f(@a.` / `_ int x)`: L3 against `2:12: illegal start of type`
- type annotation `@a.` / `_` / `class A {}`: L2 against `1:3: illegal start of type`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
