# Read void as a type in a pattern as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

In TYPE mode javac's term3 passes `void` on as `TypeIdent(VOID)`, for Attr to reject, and takes no dimensions after it. Task 155cnea reads `void` so in a cast, an instanceof type and type arguments. Found in task 155cne's review, oracle against jeer, each in a method body:
- `(void) () -> {}` and `(void) A::m`: the oracle formats them, as jeer does since task 155cnea; their fixtures guard that
- `x instanceof void v`: the oracle formats it, against `illegal start of type`, as jeer's pattern reads its type with `ty()`
- `x instanceof void[]`: `';' expected`, and `(void[]) y`: `')' expected`, at the `[`, where jeer now reports `Punct(Semicolon) expected` and `Punct(RParen) expected` there (its spelling is task 155j's)

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reads each as javac does, formatting the accepted ones and reporting the others with javac's message at javac's line
