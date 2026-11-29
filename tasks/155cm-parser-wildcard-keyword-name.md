# Report a wildcard followed by assert or enum as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's typeArgument reads a LAX_IDENTIFIER after `?` through ident(), which reports `assert` and `enum` with a message of its own. Task 155cf reports an identifier and `_` there. Found in task 155cf's review, oracle against jeer, each in a method body:
- `a<?` then `assert> x;`: `L4 ... as of release 1.4, 'assert' is a keyword, and may not be used as an identifier` against `4:5: > or ',' expected`
- `a<?` then `enum> x;`: `L4 ... as of release 5, 'enum' is a keyword, and may not be used as an identifier` against `4:5: > or ',' expected`

The same reading reaches every type argument. Found in this task's fixtures review, oracle against jeer:
- a field type `a<?` then `assert> x;`: `L3 ... 'assert' is a keyword` against `3:7: > or ',' expected`
- a creator `x = new a<?` then `enum>();` in a method body: `L4 ... 'enum' is a keyword` against `4:9: > or ',' expected`
- a parameter type `void f(a<?` then `enum> x) {}`: `L3 ... 'enum' is a keyword` against `3:7: > or ',' expected`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
