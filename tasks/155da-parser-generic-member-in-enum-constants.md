# Report a generic member among enum constants as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's estimateEnumeratorOrMember takes `<` as UNKNOWN, which before the first `;` of an enum body is an enumerator, and enumeratorDeclaration then reads the type arguments and meets a token that is not a name. jeer reads `<` as the start of a constant too and reports `<identifier> expected` at it. Found in task 155d, oracle against jeer:
- `enum E {` then `<T> void f() {}` on the next line: `L2 ... illegal start of type` against jeer's `2:1: <identifier> expected`

## Done when
- Oracle fixtures, added in a fixtures task first, cover the case above across a newline and a comment, and pass
- The parser reports it with javac's message at javac's line
