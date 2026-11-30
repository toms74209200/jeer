# Read an annotated qualified name at the start of a statement as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

At the start of a statement javac's term3 reads in `EXPR | TYPE` mode, so a `.` followed by `@` takes the type annotations before `ident()` (JavacParser, term3's `DOT` case, `tyannos`); in an expression, the case of task 155cnef, the mode has no `TYPE` and `ident()` reports "<identifier> expected". jeer reads the statement's name with the expression rule. Found in task 155cnef, oracle against jeer, in a method body:
- `a.@A B.c();`: the oracle formats it, jeer reports `L3 ... <identifier> expected` (master too)

Formatting it is task 157h's (`gjf`): this task's fixtures task, checking the cut, found the oracle's output differing from jeer's once the parser reads it.

## Done when
- The parser reads `a.@A B.c();` as javac does, the annotated qualifier as the class type a declaration's `a.@A B` is, with a parse row for it; its `annotated-qualified-statement` fixtures keep their skip markers for task 157h
