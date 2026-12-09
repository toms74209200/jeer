# Read `<T> @A( int f() {}` at the top level as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`). After task 168aa3b, whose recovery of an annotation value's expression makes `speculated` take this form as a member. Found by task 168aa3.

At the top level, javac's speculative parse of `<T> @A( int f() {}` reads `int` as the annotation's value, where bracketsSuffix finds no `.class` and leaves `f`, `accept(RPAREN)` leaves `f` too, and `f(` is then a method without a return type: topLevelMethodOrFieldDeclaration logs InvalidMethDeclRetTypeReq at `f` with `log.error` (JavacParser.java 4932-4938), which VirtualParser does not override, so it reaches the real log. The real parse's `'.class' expected` and `')' expected` at the same position are then dropped by Log's one-error-per-position rule, so javac's only error is InvalidMethDeclRetTypeReq, which GJF's Formatter.errorDiagnostic ignores, and GJF formats the tree. In a class body the speculative parse does not run, so javac reports `'.class' expected` at the `f` (jeer matches it).

The oracle (`scripts/oracle.sh gjf`) on JDK 25 rejects `<T> @A( int f() {}` with L1 `expected token: 'A'; generated ( instead`, GJF's token check over the tree javac gives; javac (`-XDrawDiagnostics`) reports only 1:13 `invalid method declaration; return type required`. jeer reports 1:1 `class, interface, annotation type, enum, record, method or field expected` today, and `'.class' expected` at 12 once task 168aa3b takes the form as a member.

The parser's part is to give the tree javac gives, with no reported error; GJF's token check message over it is task 168aa3d (`gjf`).

## Done when
- `parse` reads `<T> @A( int f() {}` at the top level into a tree with the annotation's value as javac reads it, reporting no error, with a small test of the tree
- `class C { <T> @A( int f() {} }` keeps `'.class' expected` at 22
- Every fixture and the dev corpus pass
