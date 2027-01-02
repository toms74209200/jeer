# Write a switch expression that stands where a type stands

Bounded context: `gjf`. Prerequisite: 217z3b (the tree holds such a type; the parser still refuses it). 217z3d follows.

The oracle formats a switch expression where javac reads a type (`JavaInputAstVisitor` scans the type of a variable, a type argument and a bound as any other tree, so `visitSwitchExpression` writes it), and `RemoveUnusedImports` counts the names inside it as used. `src/gjf` reads a `TypeOrVoid` in `walk.rs` (the walk of `unused-imports` and of the cleanups), in `visitor/declared.rs` (`DeclaredType`) and nowhere else: every declared type is read as a `DeclaredType`, and `typed_element` in `visitor/types.rs` writes it without its annotations and dimensions.

Measured at 202b03ff0 with the profile gjf; the oracle formats every source and jeer refuses it with "illegal start of type". The closing brace of the block keeps the indentation of the tokens behind the type:

| source | what the oracle writes |
| --- | --- |
| `class A { void f() { final switch (a) { case 1 -> 2; default -> 3; } x = 1, y; } }` | `final switch (a) {`, the cases at +6, `}` at +4, then `x = 1,` and `y;` at +4 |
| `class A { void f() { x = a instanceof switch (a) { case 1 -> 2; }; } }` | `a`, `instanceof` and the switch on lines of their own, `};` under `switch` |
| `class A { void f() { x = a instanceof switch (a) { }(B c); } }` | `switch (a) {` and `}(B c);` under it |
| `class A { void f() { x = a instanceof R(switch (a) { } b, C d); } }` | `R(`, `switch (a) {`, `}` at +4, `b,` at +4, `C d);` |
| `class A { void f() { x = (B[] & switch (a) { }) b; } }` | `(B[] & switch (a) {`, `})` at +8, `b;` at +4 |
| `class A { void f(final switch (a) { } x, B y) { } }` | one parameter a line, `}` and `x,` at +4 |
| `class A { <T> switch (a) { } f() { } }` | `<T>`, `switch (a) {` at +4, `}` and `f() {}` at +8 |
| `class A { B<C, switch (a) { }> x; }` | `B<`, `C,` and `switch (a) {` at +8, `}>` at +8, `x;` at +4 |
| `class A { B<? extends switch (a) { }> x; }` | `? extends` at +8, the switch at +12 |
| `class A { void f() { a.<switch (a) { }>f(); } }` | `a`, `.<switch (a) {`, `}>` at +4, `f();` at +4 |
| `class A { void f() { new B<switch (a) { }>(); } }` | `new B<`, `switch (a) {` at +4, `}>();` |
| `class A<T extends B & switch (a) { }> { }` | `T extends`, `B & switch (a) {`, `}> {}` at +4 |
| `class A extends switch (a) { } implements switch (b) { }, C { }` | `}` at +4, `implements switch (b) {` at +4, `},` and `C {}` at +8 |
| `class A { void f() { try { } catch (B \| switch (a) { } x) { } } }` | `} catch (B`, `\| switch (a) {` at +4, `}` and `x) {` at +8 |
| `class A { void f() { x = (final switch (a) { } y) -> 1; } }` | `(final switch (a) {`, `}` and `y) -> 1;` at +8 |
| `class A { void f() { for (switch (a) { } x : b) { } } }` | `for (switch (a) {`, `}` and `x : b) {}` at +4 (the parser side is 217z78) |
| `switch (a) { } x;` | `switch (a) {`, `}` and `x;` at +4 |

`unused-imports` keeps `import a.B;` and removes `import a.C;` in each of:

| source |
| --- |
| `import a.B;\nimport a.C;\nclass A { void f() { final switch (B) { } x; } }` |
| `import a.B;\nimport a.C;\nclass A { void f(switch (a) { case 1 -> B.c; } x) { } }` |
| `import a.B;\nimport a.C;\nclass A { D<switch (a) { case B b -> 1; }> x; }` |
| `import a.B;\nimport a.C;\nclass A { void f() { x = a instanceof switch (B) { } c; } }` |
| `import a.B;\nimport a.C;\nclass A extends switch (B) { } { }` |

## Done when
- A small test pins for each reader of a `TypeOrVoid` what it writes and which names it walks for a tree with a switch expression, built from the trees of two parses as 217z65d did, and each expectation is the oracle's
- The parser still accepts no such type, so no answer changes; the fixtures of the tables come with 217z3d
- The dev corpus still matches every file, and every fixture passes
