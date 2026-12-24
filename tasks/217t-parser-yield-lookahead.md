# Look ahead for a yield statement only after `yield`

Bounded context: `parser` (`src/parser/blocks.rs`, `src/parser/switch.rs`).

`BlockStatementGrammar` builds a tuple of three results before it matches on them. The third, `yielding(input)`, is computed for every statement, also for one that does not begin with `yield`, although only the arm of a statement that begins with `yield` reads it. When the second token of the statement is `(`, `yielding` walks with `parenthesized` to the matching parenthesis. A call whose argument is a lambda with a block does that walk for itself, and every call in the block does it again, so nested calls take quadratic time. javac looks ahead only when the token is the identifier `yield`.

Measured at master 44df16b4 under `cst-roundtrip`, on `class A { void f() { ` + `f(() -> { ` × n + `}); ` × n + `} }`: 0.8 s for n=4000, 11.4 s for n=16000, 46.1 s for n=32000. At n=2000 `Parser::token` is 541.0M and `switch::parenthesized` 366.2M of 988.4M instructions (callgrind): 907.1M for the lookahead.

Measured on the cold sample of `scripts/benchmark.sh`, every 50th dev corpus file by size: `parenthesized` is 4.1M of 2883.1M instructions, 0.14%.

## Done when
- `yielding` runs only for a statement that begins with `yield`
- The input above takes time linear in n under `cst-roundtrip`: n=32000 in about twice the time of n=16000
- The deepest nesting that parses did not shrink
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
