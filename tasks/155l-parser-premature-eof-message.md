# Report a syntax error at the end of the file as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's JavacParser.reportSyntaxError reports `reached end of file while parsing` (compiler.err.premature.eof) in place of the error it was given when the current token is EOF, and Spotless prints that message. jeer's `Parser::fail` and `Parser::missing` report the error they are given at the end of input. Found in task 155b's review, oracle against jeer:
- `class A {`, `  void f() {`, then `    <T>` and the end of the file: `L3 ... reached end of file while parsing` against `3:8: illegal start of expression`
- `class A {`, `  void f() {`, then `    x =` and the end of the file: `L3 ... reached end of file while parsing` against `3:8: illegal start of expression`
- An enum body that ends after a constant (`enum E {` then `A` and the end of the file): `L2 ... reached end of file while parsing` against `3:1: <identifier> expected`, moved here from task 155c
- `tests/fixtures/gjf/reject-unbalanced-brace` (a class body left open at the end of the file, its method closed by the last `}`): `L4 ... reached end of file while parsing` against `4:2: '}' expected`

## Done when
- Oracle fixtures, added in a fixtures task first, cover a syntax error at the end of the file at each kind of site (`fail`, `missing`, `expect`), and pass with javac's message and line
- jeer rejects `reject-unbalanced-brace` with its `expected.error` message at its line
- The parser applies javac's end-of-file rule once, where it reports a syntax error, not per site
