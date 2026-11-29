# Read void as a type in a pattern as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

In TYPE mode javac's term3 passes `void` on as `TypeIdent(VOID)`, for Attr to reject, and takes no dimensions after it. Task 155cnea reads `void` so in a cast, an instanceof type and type arguments, but jeer's pattern still reads its type with `ty()`. Found in task 155cne's review, oracle against jeer, each in a method body with the `void` on its own line:
- `b = x instanceof` then `void` then `v;`: the oracle formats it, against `illegal start of type`
- `x = (` then `void` then `) () -> {};` and `x = (` then `void` then `) A::m;`: the oracle formats them, as jeer does since task 155cnea; their fixtures guard that

The arrays it listed, `x instanceof void[]` and `(void[]) y`, fail at the `[` with only jeer's spelling of the expected token left, which is task 155j's; its fixtures task moved them there.

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reads the pattern's `void` as javac does, formatting it, and the casts still format
