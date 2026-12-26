# Reject a modifier at the end of the file in a pattern without a panic

Bounded context: `parser`. Prerequisite: none. Do this before the other parser tasks: jeer panics (exit 3) on a file that is still being typed.

`Scan::diagnose` in `src/parser/grammar.rs` indexes `lexemes` with the token of `Rule::Earlier`. For a modifier a pattern does not allow that is the token behind the modifiers, which is missing when the file ends there.

Measured at master 4dbeda8ea with the profile gjf, each source ending without a line break:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void k(Object o) { switch (o) { case static` | 1:54 modifier static not allowed here | panic |
| `class A { void k(Object o) { switch (o) { case public static` | 1:61 modifier public not allowed here | panic |
| `class A { void k(Object o) { switch (o) { case final static` | 1:60 modifier static not allowed here | panic |
| `class A { void k(Object o) { if (o instanceof static` | 1:53 modifier static not allowed here | panic |
| `class A { void k(Object o) { if (o instanceof abstract` | 1:55 modifier abstract not allowed here | panic |
| `class A { void k(Object o) { switch (o) { case static }` | 1:55 modifier static not allowed here | the same |

Measure the same with a line break, blanks or a comment behind the modifier, and with a bad token there.

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No other use of `lexemes[...]` in the parser can be reached with a token that is missing: every one is made impossible by its type or shown to hold, and no prefix of a generated or corpus source makes jeer panic
- The dev corpus still matches every file, and every fixture passes
