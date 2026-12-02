# Read statements and blocks

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

Blocks and every statement of javac's blockStatement and parseSimpleStatement: local variables and classes, `if`, loops (a for loop's init and update as javac reads them, at a statement's start in EXPR | TYPE), `try` with resources, `switch` statements and expressions with their labels (javac's analyzePattern: patterns, record patterns, guards, `default`), `yield`, `assert`, `synchronized`, labels and expression statements (javac's checkExprStat).

javac's arguments(typeArgs, t) rejects an unqualified call of `yield` in an expression (`x = yield(1);`: `invalid use of a restricted identifier 'yield'`, isInvalidUnqualifiedMethodIdentifier), which jeer accepts; task 163a reads the call as the qualident loop's `(` and names the case here, beside the `yield` statement whose reading decides the same name.

javac's SWITCH arm of term3 reads a switch expression and drops type arguments before it, so `int y = <T>switch (x) { default -> 1; };` passes javac's parser and GJF reports `did not generate token "<"`, where jeer reports `illegal start of expression` (task 163aa's review); an oracle fixture, across a newline, first.

The case-label forms of task 155h's fixtures (#265), which the first parser matches since #266; parseCaseLabel's analyzePattern decides them (task 164's review), and they settle task 164's case-label question.

javac's parseGuard also rejects a guard after `default` (parseGuard(defaultPattern), JavacParser.java 3322, and the switch-expression path, 1779): `switch (x) { default when b -> {} }` and `int y = switch (o) { default when b -> 2; };` give `guards are only allowed for case with a pattern` at `when`, where jeer reports `: or -> expected` (task 164a's review); oracle fixtures, across a newline and a comment, first.

The first parser's tasks recorded this case with no fixture yet, oracle against the first parser (task 155i, from task 155's review):
- `return o instanceof final String` then `;` on the next line: `L3 ... modifier final not allowed here`, which the first parser formats
- an annotated head in a for-init and a resource (task 164d's review, checked on the oracle): javac reads both with term(EXPR | TYPE) (JavacParser.java 3509 and 3985), whose ident loop reads `.@A b`, so the oracle formats `for (a.@A b = 1; ; ) {}` and `for (a.@A b.c(); ; ) {}`, and rejects `try (a.@A b) {}` with `the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable`, where jeer reports `<identifier> expected`; task 164d's AnnotatedHead reads it for a statement; oracle fixtures first

## Done when
- The case-label forms' fixtures of task 155h (#265) pass, each rejected one with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- An oracle fixture for `<T>switch` is added in a fixtures commit first, and it passes with GJF's message and line
- An oracle fixture for `x = yield(1);` is added in a fixtures commit first, and it passes with javac's message and line, its skip marker deleted, with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row (at `yield`) in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Oracle fixtures for the case above, across a newline and a comment, are added in a fixtures task first
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree as task 161 does, with small tests per construct, and the first parser's procedures for them are gone
- The fixtures of the case above pass with javac's message and line, their skip markers deleted, each with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- The fixtures for a guard after `default` pass with javac's message and line, each with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Every fixture and the dev corpus pass
- The parse-scaling check passes on deep nesting of these constructs, and docs/design.md §8.6's recursion item records how nesting is read
