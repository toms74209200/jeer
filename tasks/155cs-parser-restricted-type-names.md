# Reject the other restricted type names and local modifiers as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's variableDeclaratorRest reports a restricted type name (`sealed`, `yield`) as the type of any local, not only one without modifiers; task 155cni takes fields and parameters. javac's term3 reports annotations after a name in a class literal with their own message. javac's blockStatement reads a statement that starts with a modifier other than `final` or an annotation as an expression. Task 155ci reports `sealed` as a local's type and rejects annotations after a name. Found in task 155ci, oracle against jeer:
- `final yield x;` in a method body: `L1 ... 'yield' is not allowed here` against jeer formatting it
- `x = a @A [].class;` in a method body: `L1 ... no annotations are allowed in the type of a class literal` against jeer accepting it
- `static int x;` in a method body: `L3 ... illegal start of expression` against jeer formatting it

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
