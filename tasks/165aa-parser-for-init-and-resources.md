# Read a for loop's init and update and a try resource

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's forInit and forUpdate (moreStatementExpressions, with checkExprStat on each expression, and forInit's `bad initializer` for a type followed by `:`) and resource(): each reads a term(EXPR | TYPE) and decides at the token after it, as a block statement does; task 165a reads that decision (`src/parser/blocks.rs`'s `Classify`, the type through `TYPE`, the expression through `STATEMENT_OPERAND`), and a `final` or annotated start reads modifiers, then a type, as the block statement's modifier path does. Cut from task 165a, whose block statements it reads beside; before task 165b, whose `for` and `try` statements read these. The first parser's `statement_kind`, `bare_type`, `type_end`, `generic_start`, `local_modifiers`, `local_variable_head`, `statement_expression`, `expression_list`, `resource_term`, `bare_resource` and `array_resource` go, and `for_statement` and `try_statement` read the init, the update and the resources through the combinators.

The cases the first parser's tasks named, with their fixtures:
- an annotated head in a for-init and a resource (task 164d's review): javac reads both with term(EXPR | TYPE) (JavacParser.java 3509 and 3985), whose ident loop reads `.@A b`; for-init-annotated-head-{assignment,call}, which the oracle formats, and reject-resource-annotated-head(-after-newline,-after-comment), `the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable` on the resource's line; task 164d's AnnotatedHead reads it for a statement
- a type that no name follows in a for-init or update reports `not a statement` at the type's own position, as task 165a's block statements do (the TypeApply's `<`, the TypeArray's first dimension, the Select's `.`): `for (a<b>::_;;)` at the `<`, where the first parser reports at the type's start (its offset row, 26, moves to 27)

## Done when
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree as task 161 does, with small tests per construct, and the first parser's procedures named above are gone
- The fixtures above pass with javac's message and line, their skip markers deleted, each rejected one, the already-passing ones included, with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Every fixture and the dev corpus pass
