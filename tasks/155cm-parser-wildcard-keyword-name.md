# Report a wildcard followed by assert or enum as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's typeArgument reads a LAX_IDENTIFIER after `?` through ident(), which reports `assert` and `enum` with a message of its own. Task 155cf reports an identifier and `_` there. Found in task 155cf's review, oracle against jeer, each in a method body:
- `a<?` then `assert> x;`: `L4 ... as of release 1.4, 'assert' is a keyword, and may not be used as an identifier` against `4:5: > or ',' expected`
- `a<?` then `enum> x;`: `L4 ... as of release 5, 'enum' is a keyword, and may not be used as an identifier` against `4:5: > or ',' expected`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
