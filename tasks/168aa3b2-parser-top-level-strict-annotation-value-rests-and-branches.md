# Recover the remaining strict terms of an annotation value after a top-level method's type parameters

Bounded context: `parser` (`src/parser.rs`, `src/parser/`). After task 168aa3b1, which recovers term3's parenthesized, name, `new` and MONKEYS_AT arms and the type after `instanceof` under VirtualParser. Found by the review of task 168aa3b1.

In `src/parser/modifiers.rs` some parts of an annotation value after a top-level method's type parameters are still read strictly:
- term3Rest after an index, a call or a creator is the strict `REST`, and `RecoveredCreator` does not port arrayCreatorRest, so `new` with `[` is not recovered
- term3's `this`, `super` and literal arms, and the cast that `Grouping` declines, are read with the strict `UNARY` under Cut

javac's term3 and term3Rest under VirtualParser go on past an error in those places too (VirtualParser's syntaxError returns an Erroneous tree without consuming the token), so its speculative parse still takes the method as a member. In jeer the strict failure makes `speculated` return `None`, and jeer reports `class, interface, annotation type, enum, record, method or field expected` at 0.

`javac -XDrawDiagnostics` on JDK 25 (first error, column), with jeer's result today:

| source | javac's first error | jeer today |
| --- | --- | --- |
| `<T> @A(f().) int f() {}` | 1:12 `<identifier> expected` | 1:1 generic |
| `<T> @A(a[1].) int f() {}` | 1:13 `<identifier> expected` | 1:1 generic |
| `<T> @A(new a[1].) int f() {}` | 1:17 `<identifier> expected` | 1:1 generic |
| `<T> @A(new a()[) int f() {}` | 1:16 `illegal start of expression` | 1:1 generic |
| `<T> @A(new int[]) int f() {}` | 1:17 `array dimension missing` | 1:1 generic |
| `<T> @A(this.) int f() {}` | 1:13 `<identifier> expected` | 1:1 generic |
| `<T> @A(super.) int f() {}` | 1:14 `<identifier> expected` | 1:1 generic |
| `<T> @A("s".) int f() {}` | 1:12 `<identifier> expected` | 1:1 generic |
| `<T> @A((int) -) int f() {}` | 1:15 `illegal start of expression` | 1:1 generic |

## Done when
- `speculated` reads term3Rest, arrayCreatorRest and term3's `this`, `super`, literal and cast arms of an annotation value after a top-level method's type parameters with their recovery under VirtualParser, and `parse` reports javac's error at javac's position for each source in the table, with a case each in `when_parse_with_a_top_level_then_returns_its_tree_or_javac_s_error` (offsets 11, 12, 16, 15, 16, 12, 13, 11 and 14)
- `<T> @A(1 + ]) int f() {}` keeps its generic rejection at 0
- Every fixture and the dev corpus pass
