# Reject var as a field or parameter type as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac reports `var` as the type of a field or a method parameter as `'var' is not allowed here`, at the `var`. Task 155cnd reports `var` with dimensions in a local; jeer formats them. Found in task 155cnd, oracle against jeer:
- a field `var[] x;` in a class body (`var[]` on line 2): `L2 ... 'var' is not allowed here` against jeer formatting it
- a parameter `void f(var[] x) {}` on line 2: `L2 ... 'var' is not allowed here` against jeer formatting it

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
