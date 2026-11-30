# Reject var in a compound or array resource declaration as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's variableDeclaratorRest reads every declarator after the first as compound, and reports a `var` type there as `'var' is not allowed in a compound declaration`, at the `var`; it reads a try resource through the same method, so a resource whose name carries `[]` is an array of var. Task 155cnj reports the first declarator's dimensions. Found in task 155cnj, oracle against jeer, each in a method body with a newline after `var`:
- `var x, y[] = null;` and `var x = null, y;`: `L3 ... 'var' is not allowed in a compound declaration` against jeer formatting them
- `try (var x[] = null) {}`: `L3 ... 'var' is not allowed as an element type of an array` against jeer's `4:6: Punct(Assign) expected`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
