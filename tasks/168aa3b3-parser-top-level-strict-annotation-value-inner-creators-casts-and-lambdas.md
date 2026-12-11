# Recover inner creators, cast types, `void`, lambdas and type arguments of an annotation value after a top-level method's type parameters

Bounded context: `parser` (`src/parser.rs`, `src/parser/`). After task 168aa3b2, which recovers term3Rest, arrayCreatorRest and term3's `this`, `super`, literal and cast arms under VirtualParser. Found by task 168aa3b2.

In `src/parser/modifiers.rs` some parts of an annotation value after a top-level method's type parameters are still read strictly:
- innerCreator after `.new` in term3Rest and in an identifier's selectors is the strict `RestSelector` under Cut
- the type of a cast that `Casting` reads is the strict `UNRESTRICTED_SELECTED_TYPE_OR_VOID`
- term3's `void` arm and a lambda are read with the strict `UNARY` under Cut
- type arguments after `.` in term3Rest and in a creator's type are read strictly

javac's speculative parse goes on past an error in those places (VirtualParser's syntaxError returns an Erroneous tree without consuming the token), so it takes the method as a member. In jeer the strict failure makes `speculated` return `None`, and jeer reports `class, interface, annotation type, enum, record, method or field expected` at 0.

`javac -XDrawDiagnostics` on JDK 25 (first error, column), with jeer's result today:

| source | javac's first error | jeer today |
| --- | --- | --- |
| `<T> @A(f().new a(-)) int f() {}` | 1:19 `illegal start of expression` | 1:1 generic |
| `<T> @A((int.) a) int f() {}` | 1:13 `<identifier> expected` | 1:1 generic |
| `<T> @A(void.) int f() {}` | 1:13 `class expected` | 1:1 generic |
| `<T> @A(void.class.) int f() {}` | 1:19 `<identifier> expected` | 1:1 generic |
| `<T> @A(a -> -) int f() {}` | 1:14 `illegal start of expression` | 1:1 generic |
| `<T> @A(f().<-) int f() {}` | 1:13 `illegal start of type` | 1:1 generic |
| `<T> @A(new a<b>[-]) int f() {}` | 1:18 `illegal start of expression` | 1:1 generic |

## Done when
- `speculated` reads innerCreator, a cast's type, term3's `void` arm, a lambda and type arguments after `.` and in a creator's type of an annotation value after a top-level method's type parameters with their recovery under VirtualParser, and `parse` reports javac's error at javac's position for each source in the table, with a case each in `when_parse_with_a_top_level_then_returns_its_tree_or_javac_s_error` (offsets 18, 12, 12, 18, 13, 12 and 17)
- `<T> @A(switch) int f() {}` keeps its generic rejection at 0
- Every fixture and the dev corpus pass
