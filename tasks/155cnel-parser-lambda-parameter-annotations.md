# Read a lambda's parameter list as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac decides a lambda's parameters as implicit or explicit before reading them (lambdaClassifier, reporting a mix as "invalid lambda parameter declaration"), and reads an explicit parameter's type with permitTypeAnnotationsPushBack, so annotations after the type are pushed back to the varargs and, with no `...`, left for the parameter list's end. jeer reads both kinds in one loop and an explicit parameter's type with `ty()`, which rejects annotations after it. Found in task 155cnek, oracle against jeer, in a method body:
- `r = (a, b c) -> {};`: `L3 ... invalid lambda parameter declaration` against jeer formatting it (master too)
- `r = (int @A x) -> {};` and `r = (int[] @A x) -> {};`: `')' expected` against jeer's `illegal start of type` (master too)
- `r = (@A int) -> {};`: `illegal start of expression` against jeer's `<identifier> expected` (master too)

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
