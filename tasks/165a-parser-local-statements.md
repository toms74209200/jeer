# Read blocks, local declarations and expression statements

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

Blocks and javac's blockStatement: local variables (with `var`, restricted names and dimensions), local classes, records, enums and interfaces, labels, and expression statements: javac's term(EXPR | TYPE) at a statement's start, the declaration-or-expression decision, and checkExprStat's `not a statement`; a for loop's init and update (forInit, forUpdate) and a try resource, which javac reads with the same term(EXPR | TYPE). Cut from task 165; first of its three sub-tasks, since control statements (165b) and switch bodies (165c) are read through these blocks and statements. The first parser's `block`, `block_statement`, `statement_kind` (all but its `yield` check, task 165c's), `bare_type`, `type_end`, `generic_start`, `local_modifiers`, `local_variable_head`, `variable_type_of`, `statement_expression`, `expression_statement`, `expression_list`, `resource_term`, `bare_resource`, `array_resource` and `statement`'s label arm go.

The cases the first parser's tasks named, with their fixtures:
- an annotated head in a for-init and a resource (task 164d's review): javac reads both with term(EXPR | TYPE) (JavacParser.java 3509 and 3985), whose ident loop reads `.@A b`; for-init-annotated-head-{assignment,call}, which the oracle formats, and reject-resource-annotated-head(-after-newline,-after-comment), `the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable` on the resource's line; task 164d's AnnotatedHead reads it for a statement

## Done when
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree as task 161 does, with small tests per construct, and the first parser's procedures named above are gone
- The fixtures above pass with javac's message and line, their skip markers deleted, each rejected one, the already-passing ones included, with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Every fixture and the dev corpus pass
- The parse-scaling check passes on deep nesting of blocks and local declarations, and docs/design.md §8.6's recursion item records how nesting is read
