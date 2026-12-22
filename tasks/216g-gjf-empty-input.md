# Format an input without a token as GJF does

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

An input that holds no token and no comment comes out of jeer's `gjf` profile empty, while GJF writes a single newline: for an empty file and for a file of two spaces alike. `--check` therefore passes an empty file that Spotless rewrites.

GJF rejects some inputs of white space: for two spaces, a form feed and a newline, the oracle reports a `NullPointerException` in the steps `googleJavaFormat("2.0.0")`, `trimTrailingWhitespace()`, while jeer gives an empty output. The condition under which GJF reaches the exception is looked up in its source and ported.

## Done when
- jeer gives the oracle's output, or rejects as it does, for an empty input and for inputs of spaces, tabs, form feeds and each kind of line break, alone and mixed
- Oracle fixtures of our own in the gjf table cover the empty input, one of spaces, one of newlines and a rejected one, and small tests check each arm
- Every other fixture and the dev corpus pass
