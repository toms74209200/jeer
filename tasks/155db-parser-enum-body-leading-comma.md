# Report a constant after an enum body's leading comma as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's enumBody reads a `,` right after `{`, and unless `;` or `}` follows, reports `'}' or ';' expected` at the end of the `,`. jeer reads the `,` as a separator between constants and goes on, so the parse succeeds and google-java-format's token check rejects it instead. Found in task 155d, oracle against jeer:
- `enum E {` then `, x` on the next line: `L2 ... '}' or ';' expected` against jeer's `1:1: expected token: ','; generated x instead`

## Done when
- Oracle fixtures, added in a fixtures task first, cover the case above across a newline and a comment, and pass
- The parser reports it with javac's message at javac's line
