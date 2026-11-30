# Reject var with declarator dimensions as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's variableDeclaratorRest reads the dimensions after a declarator's name with bracketsOpt before its restricted-type check, so a `var` local whose name carries `[]` is a TYPEARRAY too and gets `'var' is not allowed as an element type of an array`, at the `var`. Task 155cnd checks only the type before the name. Found in task 155cnd's review, oracle against jeer, each in a method body:
- `var x[] = null;` and `var x[], y = null;`: `L3 ... 'var' is not allowed as an element type of an array` against jeer formatting them
- a lambda parameter `(var[] x) -> {}`: `L3 ...` that message against jeer formatting it; task 155cnem reports it (`reject-lambda-var-array-parameter-after-{newline,comment}`)

The same variableDeclaratorRest reads a for-each variable. Found in task 155cnj, oracle against jeer, in a method body: `for (var x[] : xs) {}`, that message at the `var` against jeer formatting it.

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
