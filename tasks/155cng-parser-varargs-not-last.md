# Reject a varargs parameter that is not the last as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's formalParameters reports a varargs parameter followed by another parameter as `varargs parameter must be the last parameter`, at the varargs parameter. jeer formats it. Found in task 155cnc's review, oracle against jeer, in a class body:
- `void f(int... a, int b) {}` and `void f(b @C @D ... e, int y) {}`: that message against jeer formatting them

The same formalParameters reads an explicit lambda's parameters and a record's components. Found in task 155cng, oracle against jeer: `r = (int... a, int b) -> {};` in a method body and `record R(int... a, int b) {}` in a class body, that message against jeer formatting them.

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
