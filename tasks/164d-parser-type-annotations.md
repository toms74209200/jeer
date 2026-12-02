# Read type annotations inside expressions

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

An annotated type in an expression (docs/design.md §8.2): javac's MONKEYS_AT arm of term3, the qualident loop's and term3Rest's type annotations before a selector, and a statement's annotated head; read with task 164's answers. The first parser's `primary` `@` arm, `annotated_reference`, `expression_in_statement`'s annotated branch, `head_select` and `annotated_head` go, with ANNOTATED_TERM, ANNOTATED_OPERAND and `annotated_assignment`, their bridges (task 163c).

The cases the first parser's tasks named, with their fixtures (from task 164-fixtures):
- term3Rest's type annotations before a selector, not yet ported (task 163a's review): `f() @A;` (javac: `illegal start of expression` at `@`), `f() @A [0]`, `f() @A .g()`, `f() @A ::g`, `this @A .f`, `int.class @A`, with oracle fixtures added in a fixtures commit first
- type arguments before an annotated head (task 163aa's review), by the sub-case of javac's MONKEYS_AT arm (JavacParser.java 1515-1550): a class literal logs NoAnnotationsOnDotClass and returns, dropping the type arguments, so `<T>@A String.class` gives `no annotations are allowed in the type of a class literal` where jeer reports `illegal start of expression` at the head; a select (`<T>@A f.g`) hits the arm's own `illegal()`, and a method reference (`<T>@A A::f`) reaches term3Rest's `if (typeArgs != null) illegal()`, both `illegal start of expression` at the token after the term (illegal() is illegal(token.pos)), where jeer reports at the head: the same line on one line, and on the oracle a line apart when `;` follows on the next line (L4 against jeer's L3); any other term (`<T>@A f()`, `<T>@A a`) gets the arm's illegal(typeAnnos.head.pos) at `@`, which jeer gives already, also across a newline; oracle fixtures, across a newline, first
- NOLAMBDA through an annotated name's index (task 164c's review, checked on the oracle): javac's MONKEYS_AT arm reads the annotated term in the term's mode, so `case String s when @A a[(b) -> c] -> {}` and `when @A a.b[(c) -> d]` give `']' expected`, where jeer reports `illegal start of expression` at the `@` (ANNOTATED_TERM reads QUALIFIED in lambda mode); oracle fixtures, across a newline and a comment, first

## Done when
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree as task 161 does, with small tests per construct, and the first parser's procedures named above are gone
- The fixtures above pass with javac's message and line, their skip markers deleted, each rejected one, the already-passing ones included, with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Every fixture and the dev corpus pass
