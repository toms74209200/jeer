# Read the ambiguity points as covers refined by context

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

docs/design.md §8.2's points, each a type of its own: a cover reading of what the alternatives share, refined to one alternative once the context decides (§8.5): a type or an expression (class literals, method references, an annotated type), `(` as a parenthesized expression, a cast or lambda parameters (javac's analyzeParens), `<` as less-than or type arguments, and lambdas where javac's term3 starts one, off under NOLAMBDA (a case label, a `when` guard). Before the code that depends on them, the §8.6 questions are settled on the oracle's rejected fixtures: whether a refined cover reports javac's position and first error where javac rejects in the middle of a term, and how a lookahead decision that changes the diagnostic is a proof.

The cases the first parser's tasks named, with their fixtures:
- reject-lambda-varargs-parameter-without-name-after-{newline,comment} and reject-lambda-annotated-varargs-after-name (`<identifier> expected` at the end of `...`), lambda-after-greater-than and lambda-after-comparison-argument (a lambda as a comparison's right operand), and the 155h lambda and parenthesized fixtures (reject-lambda-*-parameter-without-name-*, reject-lambda-void-parameter, reject-lambda-annotated-void-parameter, reject-parenthesized-*)
- reject-lambda-parameter-annotation-before-name-after-{newline,comment} (`g((a` then `@A` then `x) -> 1);`): the oracle gives `L4 ... illegal start of expression`, where analyzeParens read alone takes an implicit lambda, so javac's path for it is traced first
- the case-label forms of task 155h's fixtures (#265), which the first parser matches since #266
- a plain name before `.class` or `::` (`a.class`, `a.b::c`, `A::<T>f`, `a::new`), which javac reads from an Ident through the qualident loop's CLASS case and term3Rest's COLCOL; the first parser's name arm reads it with its type probe into a ClassType, which task 163a keeps bridged, so the cover decides it with the other names that start a type
- term3Rest's type annotations before a selector, not yet ported (task 163a's review): `f() @A;` (javac: `illegal start of expression` at `@`), `f() @A [0]`, `f() @A .g()`, `f() @A ::g`, `this @A .f`, `int.class @A`, with oracle fixtures added in a fixtures commit first

## Done when
- The §8.6 questions above are answered in docs/design.md §8.6 with the fixtures that settle them
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree as task 161 does, with small tests per construct, and the first parser's procedures for them are gone
- The fixtures above pass with javac's message and line, their skip markers deleted, each rejected one, the already-passing ones included, with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Every fixture and the dev corpus pass
