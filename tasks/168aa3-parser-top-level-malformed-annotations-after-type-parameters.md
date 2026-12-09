# Report a malformed annotation after a top-level method's type parameters

Bounded context: `parser` (`src/parser.rs`, `src/parser/`). After task 168aa, which reads the well-formed annotations there, and tasks 168aa1 and 168aa2, which settle the constructor-shaped forms that `speculated` also decides. Found by task 168aa's review.

javac decides a top-level member by a speculative parse, a VirtualParser running topLevelMethodOrFieldDeclaration (JavacParser.java, parseCompilationUnit), whose result counts as a method when it is a METHODDEF, errors or not. Its annotationsOpt after the type parameters recovers from a malformed annotation (`ident()` reports `<identifier> expected` without consuming the token, an annotation argument's bad expression is an Erroneous tree, `accept(RPAREN)` takes the `)`), so a method after the bad annotation is still a METHODDEF, and the real parse reports the annotation's own error. jeer's `speculated` in `src/parser/compilation_unit.rs` returns `None` as soon as `ANNOTATIONS` fails (`ANNOTATIONS.run(after).ok()?`), so jeer reports `class, interface, annotation type, enum, record, method or field expected` at 0 instead.

The oracle (`scripts/oracle.sh gjf`, line L1) and `javac -XDrawDiagnostics` (column) on JDK 25, with jeer's message today:

| source | javac's first error | oracle | jeer today |
| --- | --- | --- | --- |
| `<T> @ int f() {}` | 1:6 `<identifier> expected` | L1 `<identifier> expected` | 1:1 generic |
| `<T> @ void f() {}` | 1:6 `<identifier> expected` | L1 `<identifier> expected` | 1:1 generic |
| `<T> @A. int f() {}` | 1:8 `<identifier> expected` | L1 `<identifier> expected` | 1:1 generic |
| `<T> @A(x=) int f() {}` | 1:10 `illegal start of expression` | L1 `illegal start of expression` | 1:1 generic |
| `<T> @1 int f() {}` | 1:1 generic (then 1:6 `<identifier> expected`) | L1 generic | 1:1 generic, right |
| `<T> @A( int f() {}` | 1:13 `invalid method declaration; return type required` | L1 `expected token: 'A'; generated ( instead` | 1:1 generic |

In a class body, `class C { <T> ... }`, jeer's MemberGrammar already gives javac's message and position for each of these forms, so once `speculated` takes them as members the member's own error is reported. `<T> @1 int f() {}` stays generic: javac's recovery leaves `1` as the next token, where no type starts, so the speculative result is no METHODDEF (its case is in `when_parse_with_a_top_level_then_returns_its_tree_or_javac_s_error`).

`<T> @A( int f() {}` is not this task's: javac's only error there is InvalidMethDeclRetTypeReq, which GJF's Formatter.errorDiagnostic ignores, so the oracle's message is GJF's token check, a `gjf` message (in a class body javac gives `'.class' expected` at the `f`, which jeer matches). Whoever takes this task checks how javac reads that form and cuts it into a task file per context the oracle's message needs.

## Done when
- `speculated` ports the speculative parse's recovery for the annotations after the type parameters: a malformed annotation after which javac's recovery still finds a method makes the member start, and `parse` reports the annotation's own error at javac's position for the first four rows of the table, with a case each in `when_parse_with_a_top_level_then_returns_its_tree_or_javac_s_error` (offsets 5, 5, 7 and 9)
- `<T> @1 int f() {}` keeps its generic rejection at 0
- Every fixture and the dev corpus pass
