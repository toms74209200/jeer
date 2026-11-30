# Read an annotated qualified name at the start of a statement as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

At the start of a statement javac's term3 reads in `EXPR | TYPE` mode, so a `.` followed by `@` takes the type annotations before `ident()` (JavacParser, term3's `DOT` case, `tyannos`); in an expression, the case of task 155cnef, the mode has no `TYPE` and `ident()` reports "<identifier> expected". jeer reads the statement's name with the expression rule. Found in task 155cnef, oracle against jeer, in a method body:
- `a.@A B.c();`: the oracle formats it, jeer reports `L3 ... <identifier> expected` (master too)

## Done when
- Oracle fixtures, added in a fixtures task first, cover the case above across a newline and a comment, and pass
- The parser reads it as javac does
