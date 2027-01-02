# Accept what stands behind brackets or an annotated name of a lambda at a start

Bounded context: `parser`, then `gjf` in a task of its own: slice this one when it is taken. Prerequisite: none; 217z78 (a variable whose type is a lambda) needs the same forms in the tree.

javac (`JavacParser` of JDK 25) reads the start of a statement, the first part of a `for` and a resource with `term(EXPR | TYPE)`, and the case of a lambda in `term3` selects no mode. So `term3Rest` takes `[]` behind it for an array type, and goes on with a method reference when `::` follows; annotations behind a dot belong to the name, and the mode stays open. Such a term can end as an expression that is a statement, and the oracle accepts it.

`StartSelectors` in `src/parser/selectors.rs` reads these forms for their errors and refuses them, because `Rest` has no variant for dimensions or for an annotated name, and `src/gjf` matches `Rest` in full. It does not read the operators behind them either, so an error or a place further on is lost. Measured at master 92b6a1022 with the fix of the refused forms, profile gjf; the oracle leaves each accepted source as it is but for its line breaks:

| statement in `class A { void f() { ... } }` | oracle | jeer |
| --- | --- | --- |
| `b -> { }[]::g++;` | accepted | 1:22 not a statement |
| `b -> { }[]::g = a;` | accepted | 1:22 not a statement |
| `b -> { }[]::g.h();` | accepted | 1:22 not a statement |
| `b -> { }[]::g.new C();` | accepted | 1:22 not a statement |
| `b -> { }[]::g.super();` | accepted | 1:22 not a statement |
| `b -> { }.@A g++;` | accepted | 1:31 not a statement |
| `b -> { }.@A g[0] = a;` | accepted | 1:35 not a statement |
| `b -> { }.@A g.h();` | accepted | 1:22 not a statement |
| `b -> { }.@A g.<D>h();` | accepted | 1:22 not a statement |
| `b -> { }.@A g.new C();` | accepted | 1:22 not a statement |
| `b -> { }.@A g.super();` | accepted | 1:22 not a statement |
| `b -> { }.@A g();` | java.lang.AssertionError: (b)->{ (...) | 1:31 not a statement |
| `for (b -> { }[]::g++; ; ) { }` | accepted | 1:27 not a statement |
| `try (b -> { }[]::g.h) { }` | accepted | 1:40 the message of a resource that is no variable |
| `try (b -> { }.@A g.h) { }` | accepted | 1:40 the message of a resource that is no variable |
| `b -> { }[]::g + 1;` | 1:36 not a statement | 1:22 not a statement |
| `b -> { }[]::g ? a : c;` | 1:36 not a statement | 1:22 not a statement |
| `b -> { }.@A g instanceof D;` | 1:36 not a statement | 1:31 not a statement |
| `b -> { }[]::g = ;` | 1:38 illegal start of expression | 1:22 not a statement |
| `b -> { }[]::g++ }` | 1:37 ';' expected | 1:22 not a statement |
| `for (b -> { }.@A g.h() : c) { }` | 1:44 ';' expected | 1:27 not a statement |
| `for (b -> { }.@A g::h++ : c) { }` | 1:45 ';' expected | 1:27 not a statement |

Very rare: no corpus file has one.

## Done when
- Every accepted source of the table has an oracle fixture, and every rejection its message, line and column in a small test
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
