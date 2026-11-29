# Report a top-level statement and brackets after a method's parameters as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's compilation unit parses a token that definitely starts a statement (isDefiniteStatementStartToken) as a block statement and reports `statements not expected outside of methods and initializers`. Its methodDeclaratorRest reads brackets after the parameters before the body. Task 155cj leaves these on jeer's earlier path. Found in task 155cj, oracle against jeer:
- `if (true) {}` at top level: `L1 ... statements not expected outside of methods and initializers` against `1:1: class, interface, annotation type, enum, record, method or field expected`
- `void f() [] {}` at top level: `L1 ... '{' or ';' expected` against jeer formatting it

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
