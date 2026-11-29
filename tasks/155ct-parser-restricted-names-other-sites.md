# Reject the restricted type names at the sites beyond task 155cs as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's restrictedTypeNameStartingAtSource holds `var`, `yield`, `record`, `sealed` and `permits`, and javac checks it for a local's element type, a catch parameter, a pattern's type and a lambda parameter. Task 155ci reports `sealed` as a local's type; task 155cs takes fields, parameters and `final yield x;`. Found in the review of task 155ci, oracle against jeer, each in a method body:
- `permits x;` and `permits[] x;`: `L3 ... 'permits' is not allowed here` against jeer formatting them
- `record[] x;`: `L3 ... 'record' is not allowed here` against jeer formatting it
- `yield[] x;`: `L3 ... 'yield' is not allowed here` against jeer formatting it
- `try {} catch (sealed e) {}`: `L3 ... 'sealed' is not allowed here` against jeer formatting it
- `if (o instanceof sealed s) {}`: `L3 ... 'sealed' is not allowed here` against jeer formatting it
- `I i = (sealed x) -> 1;`: `L3 ... 'sealed' is not allowed here` against jeer formatting it

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
