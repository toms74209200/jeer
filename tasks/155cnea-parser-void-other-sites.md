# Report void at the other sites as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac reads `void` in EXPR mode only before a `.`, and then only as `void.class` (bracketsSuffix's `accept(CLASS)`); in TYPE mode it passes `void` on as a type for Attr to reject. Task 155cne covers `void` as a value, an argument, an operand and before a class literal. Found in its fixtures review, oracle against jeer, each on line 3 in a method body:
- jeer formats: `x = void.x;` (`L3 ... class expected`), `x = void::m;`, `return void;` and `x = a ? void : b;` (`L3 ... illegal start of expression`)
- jeer reports another message, where the oracle gives `L3 ... illegal start of expression`: `void;` and `void x;` (`3:5: not a statement`), `for (void : xs) {}` (`3:10: not a statement`), `x = (void);` (`3:10: illegal start of type`), `x = void` with no `;` and `x = void @A [].class;` (`3:13: Punct(Semicolon) expected`)
- in TYPE mode the oracle formats and jeer reports `illegal start of type`: `b = x instanceof void;`, `List<void> l;` and `this.<void>g();`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line, and accepts the TYPE-mode ones as javac does
