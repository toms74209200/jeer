# Report a restricted type name in a lambda parameter as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's lambdaExpressionOrStatement checks each explicit parameter's type for a restricted name (restrictedTypeName: `var`, `yield`, `record`, `sealed`, `permits`): an array of one is "'var' is not allowed as an element type of an array" at the parameter, and the names other than `var` are reported as not allowed there. Task 155cnel classifies the parameters (a restricted name is javac's VAR kind) but reports neither. Found in task 155cnel, oracle against jeer, in a method body:
- `r = (var[] a) -> {};`: `L3 ... 'var' is not allowed as an element type of an array` against jeer formatting it (master too)
- `r = (record a, int b) -> {};`: `'record' is not allowed here` against jeer's `invalid lambda parameter declaration (...)` (master formats it)

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
