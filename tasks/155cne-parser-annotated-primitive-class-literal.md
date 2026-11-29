# Report annotations before a primitive class literal as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

In an expression, javac reads a primitive type through bracketsOpt and then bracketsSuffix; annotations after the primitive with no `[` after them are pushed back when type annotations may be (`permitTypeAnnotationsPushBack`), and the `.class` that follows them then fails. Found in task 155cnc, oracle against jeer:
- `x = int @A .class;` in a method body: `L1 ... <identifier> expected` against jeer's `illegal start of expression` at the `@` (master: `Punct(Semicolon) expected`)

## Done when
- Oracle fixtures, added in a fixtures task first, cover the case across a newline and a comment, and pass
- The parser reports it with javac's message at javac's line, through javac's pushback of the annotations
