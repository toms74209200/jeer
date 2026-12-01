# Report a second comma between enum constants as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's enumBody takes one `,` after an enum constant; estimateEnumeratorOrMember takes a second `,` as a MEMBER, and before the first `;` enumBody reports `enum constant expected here` at it. jeer's enum_body reads every `,` there as a separator, so the parse succeeds and google-java-format's token check rejects the input instead. Found in task 155db, oracle against jeer:
- `enum E { A,, B }`: `L1 ... enum constant expected here` against jeer's `1:1: expected token: ','; generated B instead`

## Done when
- Oracle fixtures, added in a fixtures task first, cover the case above across a newline and a comment, and pass
- The parser reports it with javac's message at javac's line
