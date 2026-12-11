# Recover type arguments after a name, `super` or `::`, lambda parameters and block bodies of an annotation value after a top-level method's type parameters

Bounded context: `parser` (`src/parser.rs`, `src/parser/`). After task 168aa3b3, which recovers innerCreator, cast types, term3's `void` arm, lambda bodies and type arguments after `.` in term3Rest and in a creator's type under VirtualParser. Found in the review of task 168aa3b3.

In `src/parser/modifiers.rs` some parts of an annotation value after a top-level method's type parameters are still read strictly:
- type arguments after `.` in an identifier's selectors: `STRICT_AFTER_DOT` keeps `<`, read by the strict `RestSelector` under Cut
- type arguments after `super.` in `RecoveredSuperSuffix` and after `::` in `RECOVERED_REFERENCE`, read by the strict `EXPRESSION_ARGUMENTS`
- a lambda's parameters, read by the strict `LambdaHead`, and a lambda's block body, which `RecoveredLambda` leaves to the strict `UNARY`

javac's speculative parse goes on past an error in those places (VirtualParser's syntaxError returns an Erroneous tree without consuming the token), so it takes the method as a member. In jeer the strict failure makes `speculated` return `None`, and jeer reports `class, interface, annotation type, enum, record, method or field expected` at 0.

`javac -XDrawDiagnostics` on JDK 25 (first error, column), with jeer's result today:

| source | javac's first error | jeer today |
| --- | --- | --- |
| `<T> @A(a.<-) int f() {}` | 1:11 `illegal start of type` | 1:1 generic |
| `<T> @A(super.<-) int f() {}` | 1:15 `illegal start of type` | 1:1 generic |
| `<T> @A(f()::<-) int f() {}` | 1:14 `illegal start of type` | 1:1 generic |
| `<T> @A((int a, -) -> a) int f() {}` | 1:8 `invalid lambda parameter declaration` (implicit and explicit not allowed) | 1:1 generic |
| `<T> @A(a -> {-}) int f() {}` | 1:14 `not a statement` | 1:1 generic |

## Done when
- `speculated` reads type arguments after `.` in an identifier's selectors, after `super.` and after `::`, a lambda's parameters and a lambda's block body of an annotation value after a top-level method's type parameters with their recovery under VirtualParser, and `parse` reports javac's error at javac's position for each source in the table, with a case each in `when_parse_with_a_top_level_then_returns_its_tree_or_javac_s_error` (offsets 10, 14, 13, 7 and 13)
- `<T> @A(switch) int f() {}` keeps its generic rejection at 0
- Every fixture and the dev corpus pass
