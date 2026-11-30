# Report a lambda parameter named this as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac reads `(A this) -> 1` and `(a.this, b) -> 1` and reports `')' expected`. jeer reports `Punct(RParen) expected`, a message javac never gives, at the same line. Found in the review of task 155cza, oracle against jeer:
- `g((A this) -> 1);` in a method body: `L1 ... ')' expected` against `1:26: Punct(RParen) expected`
- `g((a.this, b) -> 1);` in a method body: `L1 ... ')' expected` against `1:31: Punct(RParen) expected`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
