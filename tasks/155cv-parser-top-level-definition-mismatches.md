# Report the remaining top-level definition mismatches as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's updateUnexpectedTopLevelDefinitionStartError picks `class, interface, enum, or record expected` after a package declaration. Its compilation unit rejects a top-level method or field after a package declaration, and checks a restricted type name for a top-level field. Task 155cj ports the choice of a top-level definition with the implicit-class message only. Found in task 155cj and its review, oracle against jeer:
- `package a; non - sealed class B {}` and `package a; }`: `L1 ... class, interface, enum, or record expected` against `1:12: class, interface, annotation type, enum, record, method or field expected`
- `package a; int x;` and `package a; void f() {}`: `L1 ... compact source file should not have package declaration` against jeer formatting them
- `var x = 1;` at top level: `L1 ... 'var' is not allowed here` against jeer formatting it

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
