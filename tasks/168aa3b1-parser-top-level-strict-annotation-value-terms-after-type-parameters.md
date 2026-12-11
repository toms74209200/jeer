# Recover the strictly read terms of an annotation value after a top-level method's type parameters

Bounded context: `parser` (`src/parser.rs`, `src/parser/`). After task 168aa3b, which ports term1, term2 and term1Rest under VirtualParser for an annotation value after a top-level method's type parameters, with term3's prefix operator, primitive type and default arms. Found by the review of task 168aa3b.

`RecoveredTerm3` in `src/parser/modifiers.rs` reads every other token that starts a term3 case (a name, `this`, a literal, `super`, `new`, `void`, `switch`, `(`) with the strict `UNARY` under Cut, and `RecoveredTerm2` reads the target after `instanceof` with the strict `TypeTestTarget` under Cut. javac's term3 under VirtualParser goes on past an error in those arms too (VirtualParser's syntaxError returns an Erroneous tree without consuming the token), so its speculative parse still takes the method as a member, where the strict failure makes `speculated` return `None` and jeer reports `class, interface, annotation type, enum, record, method or field expected` at 0. term3's MONKEYS_AT arm, which reads type annotations before an expression, is not ported either: `@` there consumes nothing in jeer, and the outer `RecoveredAnnotations` then reads it as another annotation.

The oracle (`scripts/oracle.sh gjf`, line L1) and `javac -XDrawDiagnostics` (column) on JDK 25, with jeer's result today:

| source | javac's first error | oracle | jeer today |
| --- | --- | --- | --- |
| `<T> @A((-)) int f() {}` | 1:10 `illegal start of expression` | L1 `illegal start of expression` | 1:1 generic |
| `<T> @A(f(-)) int f() {}` | 1:11 `illegal start of expression` | L1 `illegal start of expression` | 1:1 generic |
| `<T> @A(a.) int f() {}` | 1:10 `<identifier> expected` | L1 `<identifier> expected` | 1:1 generic |
| `<T> @A(new) int f() {}` | 1:11 `<identifier> expected` | L1 `<identifier> expected` | 1:1 generic |
| `<T> @A(a instanceof ) int f() {}` | 1:21 `illegal start of type` | L1 `illegal start of type` | 1:1 generic |
| `<T> @A(-@B) int f() {}` | 1:11 `illegal start of expression` | L1 `illegal start of expression` | 1:1 generic |
| `<T> @A(1 + @B x) int f() {}` | 1:12 `illegal start of expression` | L1 `illegal start of expression` | 1:1 generic |

`<T> @A(<T>f()) int f() {}` also differs: javac reports only 1:11 `invalid method declaration; return type required` and the oracle L1 `'{' or ';' expected`, where jeer reports 1:11 `illegal start of expression`, as term3's typeArgumentsOpt(EXPR) at `<` is not ported (term2Rest reads `<` as an infix operator).

## Done when
- `speculated` reads these terms of an annotation value after a top-level method's type parameters with term3's recovery under VirtualParser (the parenthesized, name, `new` and MONKEYS_AT arms, and the type after `instanceof`), and `parse` reports javac's error at javac's position for each source in the table, with a case each in `when_parse_with_a_top_level_then_returns_its_tree_or_javac_s_error` (offsets 9, 10, 9, 10, 20, 10 and 11)
- `<T> @A(1 + ]) int f() {}` keeps its generic rejection at 0
- Every fixture and the dev corpus pass
