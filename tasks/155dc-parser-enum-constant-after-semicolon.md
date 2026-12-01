# Report an enum constant after the constants' semicolon as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

After the first `;` of an enum body, javac's enumBody still asks estimateEnumeratorOrMember for each declaration, and for an ENUMERATOR (an identifier or `_` followed by `(`, `{`, `,` or `;`) reports `enum constant not expected here` at it. jeer reads every declaration there as a member, which fails elsewhere. Found in the review of task 155d, oracle against jeer:
- `enum E {`, `A;`, then `B;`: `L3 ... enum constant not expected here` against jeer's `3:2: <identifier> expected`
- `enum E {`, `A;`, then `B(1);`: `L3 ...` the same, against `3:3: illegal start of type`
- `enum E {`, `A;`, then `B {}`: `L3 ...` the same, against `3:2: <identifier> expected`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
