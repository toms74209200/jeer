# Report void at the other sites as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac reads `void` in EXPR mode only before a `.`, and then only as `void.class` (bracketsSuffix's `accept(CLASS)`); in TYPE mode it passes `void` on as a type for Attr to reject. Since task 155cne jeer reports `void` before anything but `.` as javac does, so of the sites found in its fixtures review these still differ, oracle against jeer, each in a method body with the `void` on its own line:
- `x =` then `void` then `.x;`: `L5 ... class expected`, at the token after the dot, against jeer formatting it
- `x = (` then `void` then `)` then `;`: analyzeParens takes `(void)` for a cast (JavacParser 1987), so the error is at the token after the `)`: `L6 ... illegal start of expression` against `4:9: illegal start of type`
- in TYPE mode the oracle formats and jeer reports `illegal start of type`: `b = x instanceof` then `void` then `;`, `List<` then `void` then `> l;` and `this.<` then `void` then `>g();`

The fixtures of the other sites (`void::m`, `return void`, `a ? void : b`, `void;`, `void x;`, `for (void : xs)`, `x = void` with no `;`, `void @A [].class`) guard what jeer already matches.

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line, and accepts the TYPE-mode ones as javac does
