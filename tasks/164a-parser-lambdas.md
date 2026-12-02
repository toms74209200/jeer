# Read lambdas with the typed combinators

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's lambdaExpressionOrStatement and its Rest: the explicit and implicit parameters, `var` and varargs, and the body (an expression, or a block bridged until task 165), and the lambda term3's IDENTIFIER arm starts after a name (`x -> ...`, JavacParser.java 1555) with its NOLAMBDA check; and javac's NOLAMBDA setting, a case label's constant and its `when` guard read with term(EXPR | NOLAMBDA) (3370, 3385) and kept through term's mode, so the first parser's guard (`expression()` in `switch_label`) and case constant (`conditional()` in `case_element`, whose else branch reaches `conditional_operand`'s lambda arm) read through it, with lambdas off; read with task 164's answers. The first parser's `lambda`, `explicit_parameters`, `explicit_rest`, `classify`, `explicit_parameter`, `declared_kind`, `implicit_parameters`, `implicit_parameter`, `lambda_start`'s IDENTIFIER-ARROW arm, `expression`'s lambda arm and `conditional_operand`'s lambda arm go; a lambda after `(` is reached through the first parser's `analyze_parens` until task 164b.

The cases the first parser's tasks named, with their fixtures:
- reject-lambda-varargs-parameter-without-name-after-{newline,comment} and reject-lambda-annotated-varargs-after-name (`<identifier> expected` at the end of `...`), and the 155h lambda fixtures (reject-lambda-*-parameter-without-name-*, reject-lambda-void-parameter, reject-lambda-annotated-void-parameter)
- reject-lambda-parameter-annotation-before-name-{after-newline,after-comment} (`g((a` then `@A` then `x) -> 1);`): analyzeParens chooses IMPLICIT_LAMBDA, and bracketsOpt inside the implicit parameter's reader reports `illegal start of expression` at the `@` (L4), where jeer reports `')' expected` on line 3 (task 164's review)
- lambda-after-greater-than and lambda-after-comparison-argument (a lambda as a comparison's right operand, started at term3's IDENTIFIER arm)
- NOLAMBDA at term3's IDENTIFIER arm (task 164's review, checked on the oracle), with fixtures from task 164-fixtures: javac accepts `case String s when b -> 1;` and `case a ? b : c -> 1;`, which jeer rejects (`: or -> expected`)

## Done when
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree as task 161 does, with small tests per construct, and the first parser's procedures named above are gone
- The fixtures above pass with javac's message and line, their skip markers deleted, each rejected one, the already-passing ones included, with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Every fixture and the dev corpus pass
