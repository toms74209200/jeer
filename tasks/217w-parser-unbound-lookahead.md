# Look ahead for an unbound member reference only at `<`

Bounded context: `parser` (`src/parser/names.rs`), with its shapes in `scripts/check-parse-scaling.sh`.

`UnboundMemberRef` builds the tuple `(parser.kind(0), unbound(&parser, 0, 0))` before it matches on it. Only the arm whose first token is `<` reads the second result, but `unbound` is computed for every token that follows a name. It walks on over identifiers, `?`, `.`, `,`, `[`, `]` and `@`, and at a `(` it walks with `skipped` to the matching parenthesis. A name followed by `? (` or `, (` does that walk for itself, and every such name inside the parentheses does it again, so nested parentheses take quadratic time. javac calls `isUnboundMemberRef` only when the token after the name is `<`.

Measured at 9a659568 with the yield lookahead of 217t fixed, under `cst-roundtrip`, as the body of `class A { void f() { ... } }`:

| input | n=4000 | n=8000 | n=16000 | n=32000 |
| --- | --- | --- | --- | --- |
| `x = ` + `a ? (` × n + `c` + `) : d` × n + `;` | 0.23 s | 0.79 s | 2.96 s | 12.29 s |
| `x = ` + `f(a, (` × n + `c` + `))` × n + `;` | 0.28 s | 0.94 s | 3.53 s | 13.97 s |

At n=3000 of the first input `names::unbound` and the `Parser::token` it calls are more than 1200M of 1426.0M instructions (callgrind).

Out of scope, since both scan as javac does:
- `unbound` at a token that is `<`. `x = a` + ` < b` × n + `;` takes 0.77 s for n=16000 and 2.97 s for n=32000: javac's `isUnboundMemberRef` walks from every `<` as well.
- `parenthesized` (`src/parser/switch.rs`) for a statement that begins with `yield (`. `yield(() -> { ` × n + `}); ` × n takes 11.13 s for n=16000 and 45.51 s for n=32000: javac walks to the matching parenthesis there too, tracking the commas and the `<` and `>` on the way.

`scripts/check-parse-scaling.sh` has no shape for either defect, nor for the one 217t fixed: `class A { void f() { ` + `f(() -> { ` × n + `}); ` × n + `} }` took 0.78 s for n=4000 and 11.39 s for n=16000 before that fix (14.6x) and takes 0.10 s and 0.38 s after it (3.8x). The check compares n=4000 with n=16000 and fails above 8x: the two inputs of the table are at 12.7x and 12.4x today.

If the script and the parser cannot change in one branch, slice the task: the shape of the nested block lambda first, which passes today, then the fix with its two shapes.

## Done when
- `unbound` runs only when the token after the name is `<`, and what decides that stays in one place
- Both inputs of the table take time linear in n under `cst-roundtrip`: n=32000 in about twice the time of n=16000
- `scripts/check-parse-scaling.sh` has three more shapes: the nested block lambda in statement position and the two inputs of the table. The two fail before the fix and pass after it. No limit and no existing shape is loosened, and the run time of the check grows by no more than a few seconds
- The deepest nesting that parses did not shrink
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
