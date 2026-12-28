# Follow GJF on input of escapes only

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`). Depends on task 216g.

One kind of input without an ordinary token still differs from GJF:
- White space written only as a unicode escape: GJF rejects `\u000a`, `\u0020` and `\u000c` with `did not generate token`. jeer accepts them and adds a newline

## Done when
- Such input, alone, with ordinary white space around it and after a token or a comment, gives the oracle's output or is rejected as it does
- Oracle fixtures of our own in the gjf table cover the inputs above, and small tests check each arm
