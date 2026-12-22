# Follow GJF on U+001A and on input of escapes only

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`). Depends on task 216g.

Two kinds of input without an ordinary token still differ from GJF:
- U+001A after white space: for a newline and U+001A, GJF writes a newline, U+001A and a newline; for a space and U+001A, a space, U+001A, a space, U+001A and a newline. jeer rejects both with `illegal character`
- White space written only as a unicode escape: GJF rejects `\u000a`, `\u0020` and `\u000c` with `did not generate token`. jeer accepts them and adds a newline

## Done when
- Both kinds, alone, with ordinary white space around them and after a token or a comment, give the oracle's output or are rejected as it does
- Oracle fixtures of our own in the gjf table cover the inputs above, and small tests check each arm
