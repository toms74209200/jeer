# Report an annotated qualified generic name in an expression as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

In an expression javac's term3 reads a qualified name's parts as field accesses through `ident()`, which takes no type annotations after a `.`, before it reaches a `<`; jeer's name_end stops at the `@`, so the isUnboundMemberRef scan of task 155cned never runs, and the name's type probe reads the annotations as a type's. Found in task 155cned's review, oracle against jeer, in a method body:
- `x = a.@A B<C>::m;`: `L3 ... <identifier> expected` against jeer formatting it (master too)
- `x = a.@A B<void>::m;` gives `<identifier> expected` as the oracle does, through the probe's argument reader; its offset row guards that

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
- `Parser::expression_argument` (`src/parser/types.rs`, called from `expression_type` in `src/parser/expressions.rs`) is deleted, every type site reading with `type_or_void`: handed over from task 155cnee, as its last caller, the name probe, is what keeps `x = a.@A B<void>::m;` rejected until this task reads the annotated part of a qualified name as javac does
