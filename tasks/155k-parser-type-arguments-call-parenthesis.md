# Report a missing `(` after explicit type arguments as javac does

Bounded context: `parser` (`src/parser/expressions.rs`).

After explicit type arguments and `this` or `super` at the start of an expression, javac's JavacParser.arguments(typeArgs, t) reports a missing `(` with `syntaxError(token.pos, Expected(LPAREN))`, at the next token, and Spotless prints that line. jeer's parser (`expressions.rs`, the `Punct::Lt` arm, through `arguments`) reports it at the end of `this` or `super`. Its message, `Punct(LParen) expected`, is task 155j, which comes first. Found in task 155b's review, oracle against jeer:
- `<T> this` then `.x();` on the next line in a constructor: `L4 ... '(' expected` against `3:13: Punct(LParen) expected`
- `<T> super // c`, a blank line, then `.x();` in a constructor: `L5 ... '(' expected` against `3:14: Punct(LParen) expected`

## Done when
- Oracle fixtures, added in a fixtures task first, cover `this` and `super` followed by something other than `(` across a newline and a comment, and pass with javac's message and line
- The parser reports the missing `(` at javac's line for them
