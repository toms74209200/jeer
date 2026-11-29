# Reject a class declared as an embedded statement as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's parseStatementAsBlock reports a CLASSDEF that blockStatement returns as `class, interface or enum declaration not allowed here`, after the declaration is read; blockStatement reports a sealed or non-sealed class first with `sealed or non-sealed local classes are not allowed`. Task 155ch reports an embedded variable declaration and leaves the class path as it was. Found in task 155ch, oracle against jeer, each in a method body:
- `if (x) class B {}`, `while (x) interface B {}`, `if (x) abstract class B {}`: `L3 ... class, interface or enum declaration not allowed here` against `illegal start of expression`
- `x: record B() {}`: `L3 ...` that message against `3:8: not a statement`
- `switch (x) { case 1 -> class B {} }`: `L3 ...` that message against `3:28: illegal start of expression`
- `if (x) sealed class B {}`: `L3 ... sealed or non-sealed local classes are not allowed` against `3:12: not a statement`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
