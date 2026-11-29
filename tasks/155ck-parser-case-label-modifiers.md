# Report the modifiers of a case label pattern as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's parseCaseLabel reads a label's modifiers through optFinal, which calls `checkNoMods(mods.flags & ~(Flags.FINAL | Flags.DEPRECATED))`: a modifier other than `final` is reported as `modifier <name> not allowed here`. A record pattern takes no modifier at all. jeer does not port either. Found in task 155ce's review, oracle against jeer, each in a method body:
- `switch (o) { case static String s -> {} default -> {} }`: `L3 ... modifier static not allowed here` against jeer formatting it
- `switch (o) { case final R(int x) -> {} default -> {} }`: `L3 ... modifier final not allowed here` against `3:29: expected token: 'final'; generated R instead`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
