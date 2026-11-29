# Report the type-argument errors of a local statement as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's blockStatement parses a statement that starts with a name as term(EXPR | TYPE), whose term3 takes a `<` after `Ident(.Ident)*` as type arguments (typeArgumentsOpt). Task 155cd makes jeer's statement_kind commit to a local variable there when its type fails, so the error comes from the type arguments. Some messages still differ. Found in task 155cd and its review, oracle against jeer, each in a method body:
- `a < b;`: `L3 ... > or ',' expected` (typeArguments' Expected2(GT, COMMA)) against `3:10: '>' expected`
- `a.b < c;`: `L3 ... > or ',' expected` against `3:12: '>' expected`
- `a<?\n_> x;`: `L4 ... underscore not allowed here` (typeArgument's error recovery reads the name through ident()) against `4:1: '>' expected`
- `a < b > c > d;`: `L3 ... ';' expected` against `3:5: not a statement`
- `a<b>[0];`: `L3 ... ']' expected` against `3:9: illegal start of expression`
- `a<b>.class;`: `L3 ... <identifier> expected` against `3:5: not a statement`
- `a<b>.this;`: `L3 ... as of release 8, 'this' is allowed as the parameter name for the receiver type only ...` against `3:5: not a statement`
- `a<b>.<c>d();`: `L3 ... illegal start of type` against `3:5: not a statement`
- `a<b>.new C();`: `L3 ... <identifier> expected` against `3:5: not a statement`
- `try (a<b>::_) {}`: `L3 ... the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable` against `3:16: underscore not allowed here` (javac's resource() checks the term(EXPR | TYPE) it read)

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
