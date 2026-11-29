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

javac reads a module name and the names of every module directive and import through qualident() too, so ident() also reports `_` there, and reports a name after a `.` that is missing or a keyword as `<identifier> expected` at the end of the `.`. Found in the reviews of task 155cg and of these fixtures, oracle against jeer:
- `module a.` / `_ {}`: L2 against `1:9: Punct(LBrace) expected`
- `requires a.` / `_;`: L3 against `2:13: Punct(Semicolon) expected`
- `exports a.` / `_;` and `exports a to b.` / `_;`: L3 against `2:12` and `2:17: Punct(Semicolon) expected`
- `opens a.` / `_;` and `opens a to b.` / `_;`: L3 against `2:10` and `2:15: Punct(Semicolon) expected`
- `uses a.` / `_;`: L3 against `2:9: Punct(Semicolon) expected`
- `provides a.` / `_ with b.C;` and `provides a.B with c.` / `_;`: L3 against `2:13: 'with' expected` and `2:22: Punct(Semicolon) expected`
- `import module a.` / `_;`: L2 against `1:16: Punct(Semicolon) expected`
- `package a` / `.` / `;` and `/ class;`: `L2 ... <identifier> expected` against `1:10: Punct(Semicolon) expected`
- `import a` / `.` / `;` and `/ class;`, `import static a` / `.` / `class;`, `import module a` / `.` / `;`: L2 against `1:9`, `1:16` and `1:16: Punct(Semicolon) expected`
- `module a` / `.` / `{}`: L2 against `1:9: Punct(LBrace) expected`
- `requires a` / `.` / `;`, `exports a` / `.` / `;`, `uses a` / `.` / `;`: L3 against `2:13`, `2:12` and `2:9: Punct(Semicolon) expected`
- a member `@a` / `.` / `int x;` and `/ class int x;`, a parameter `@a` / `.` / `int x`: L3 against `3:5: illegal start of type`
- a local `@a` / `.` / `int x;`: L4 against `4:5: illegal start of type`
- a type annotation `@a` / `.` / `class A {}`: L2 against `2:5: illegal start of type`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
