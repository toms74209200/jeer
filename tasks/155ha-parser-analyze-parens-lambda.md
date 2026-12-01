# Port javac's lookahead for lambdas

Bounded context: `parser` (`src/parser/expressions.rs`).

The analyzeParens part of task 155h, split from it: task 155h made case labels follow javac's analyzePattern (a pattern's missing name at the previous token's end; a label javac reads as an expression rejecting a primitive or array type with `'.class' expected`), and these lambda forms are left.

javac decides what a parenthesis holds before it parses it: JavacParser.analyzeParens (line 1967 of JDK 25's JavacParser.java) tells a cast, a parenthesized expression and an explicit or implicit lambda apart. Task 155cl ports its CAST result as `Parser::analyze_parens` (`src/parser/expressions.rs`), which tells only a cast from anything else: it leaves out the cases that return EXPLICIT_LAMBDA or IMPLICIT_LAMBDA (a primitive or a name followed by a name, `(` `)`, `final`, `...`, `[` `]` followed by a name, and a closing `>` followed by a name and `,` or `)` `->`, or by `...`), and the IMPLICIT_LAMBDA default result that a name followed by `,` at depth 0 sets. Where a name is missing, an explicit lambda reports `<identifier> expected` at the end of the previous token.

Oracle against jeer, with the fixtures of task 155h's fixtures task (#265):
- `(B...` then `) -> 1`: an explicit lambda, `<identifier> expected` on L2, which jeer accepts (reject-lambda-varargs-parameter-without-name-after-{newline,comment}, skipped)
- `(a @A ...) y`: `<identifier> expected` on L3, where jeer reports `-> expected` (reject-lambda-annotated-varargs-after-name)
- `x = a > d -> e;` and `g(a < b, c > d -> e);` format, a lambda `d -> e` after a comparison, which jeer rejects (lambda-after-greater-than, lambda-after-comparison-argument, skipped)

## Done when
- The fixtures above pass, the skipped ones with their skip markers deleted, and each has a row in the oracle-message test (`when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message`) and an offset row (`when_parse_with_invalid_input_then_returns_an_error_at_its_offset`), as scripts/test-fixtures.sh checks only that a reject fixture is rejected
- The 155h lambda and parenthesized fixtures that already pass (reject-lambda-*-parameter-without-name-*, reject-lambda-void-parameter, reject-lambda-annotated-void-parameter, reject-lambda-primitive-parameter-without-name-before-primitive-after-comment, reject-parenthesized-*, and task 155cnc's reject-lambda-parameter-annotation-before-name-after-{newline,comment}, `g((a` then `@A` then `x) -> 1);`, which analyzeParens takes for a parenthesized expression) have their rows there too, as analyzeParens decides them
- The parser decides a lambda's parameters as analyzeParens does
