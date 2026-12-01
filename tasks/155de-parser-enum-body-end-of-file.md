# Report the end of file in an enum body as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's enumBody loops `while (token.kind != RBRACE && token.kind != EOF)` and then accepts `}`, so an enum body cut off by the end of the file gives `reached end of file while parsing`. jeer's enum_body sends EOF to estimateEnumeratorOrMember's MEMBER arm, added in task 155d, and reports `enum constant expected here` at the end. Found in task 155dd, oracle against jeer:
- `enum E { A,` with no newline at the end: `L1 ... reached end of file while parsing` against jeer's `1:12: enum constant expected here`
- `enum E { A` with no newline at the end: `L1 ... reached end of file while parsing` against jeer's `1:11: enum constant expected here`
- `enum E {` with no newline at the end: `L1 ... reached end of file while parsing` against jeer's `1:9: enum constant expected here`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above, and pass
- The parser reports each with javac's message at javac's line
