# Bridge from the combinators into the first parser, for annotations and dimensions

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

A type holds annotations, whose element values are expressions the first parser still reads (task 163 takes them over), so the combinators must run a first-parser procedure at their position: a `Legacy` combinator builds a parser on the shared `Scan` at the input's position and returns what it built as a woven piece (its leading trivia goes before its first token in its innermost node, where the first parser's `bump` puts it). A first-parser error is carried as reported, beside the failed propositions, as a sum (no placeholder position). `Input` carries the rest of a split closing token as the first parser's `split` does, so the bridge starts where the first parser stands. Read type annotations (`@` annotation while `@`) and dimensions (annotations `[` `]` while they are there) through it, with a lookahead that declines on any failure, and replace the first parser's `type_annotations` and `dimensions` with the bridges.

## Done when
- The first parser's `type_annotations` and `dimensions` are gone, their callers read through the combinators, with one table test per bridge and a test of where the trivia goes
- Every fixture and the dev corpus pass as before
