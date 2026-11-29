# Read void as a type in a cast and a pattern as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

In TYPE mode javac's term3 passes `void` on as `TypeIdent(VOID)`, for Attr to reject; so a cast and an instanceof pattern with a `void` type parse, and only what follows decides the error. jeer reports `illegal start of type` at each. Task 155cy already lists `(void) y`. Found in task 155cne's review, oracle against jeer, each in a method body:
- the oracle formats `(void) () -> {}`, `(void) A::m` and `x instanceof void v`, against `illegal start of type`
- `x instanceof void[]`: `';' expected`, and `(void[]) y`: `')' expected`, against `illegal start of type`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reads each as javac does, formatting the accepted ones and reporting the others with javac's message at javac's line
