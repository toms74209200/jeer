# Require an initializer on an unnamed local variable as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's variableDeclaratorRest reports an unnamed local variable (`_`) with no initializer, not followed by `:`, as `= expected` while it reads the declarator. That comes before parseStatementAsBlock's `variable declaration not allowed here`. Found in the review of task 155ch, oracle against jeer, each in a method body:
- `a<b> _;` and `int _;` in a block: `L3 ... = expected` against jeer formatting them
- `if (x) a<b> _;` and `if (x) int _;`: `L3 ... = expected` against `variable declaration not allowed here`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
