# Report a type read where javac reads one as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac reads a block statement that starts with a name as term(EXPR | TYPE), and takes a name after the type as a local variable declaration whatever follows it. It reads a cast's parenthesized type with typeArgument(), so an error inside its type arguments is reported there. Task 155cf does both for a statement that starts with type arguments. Task 155ci takes a name after any type as a local variable declaration, so the first case below reaches `';' expected` at javac's line, with jeer's message for it left to task 155j. jeer still parses the cast as an expression. Found in task 155cf, oracle against jeer, each in a method body:
- `a.b c` then `> d;` (no type arguments): `L3 ... ';' expected` against `3:5: not a statement`
- `x = (List<?` then `_>) y;` (a cast): `L4 ... underscore not allowed here` against `3:15: illegal start of expression`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
