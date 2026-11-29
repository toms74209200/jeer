# Report the modifier messages of a local declaration as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's modifiersOpt and blockStatement give messages of their own for some modifiers of a local declaration, which jeer does not. Found in task 155cc's review, oracle against jeer, each in a method body:
- `final final @\n1 x;`: `L3 ... repeated modifier` (modifiersOpt's repeated-flag check) against `3:18: <identifier> expected`
- `sealed @\n1 class B {}`: `L3 ... sealed or non-sealed local classes are not allowed` against `3:5: not a statement`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
