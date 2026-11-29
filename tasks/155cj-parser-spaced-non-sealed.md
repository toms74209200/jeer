# Reject a top-level `non-sealed` that is not one token run as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's isNonSealedIdentifier takes `non`, `-` and `sealed` as the non-sealed modifier only when the three touch. Task 155ce makes modifiers() and the local class start ask the same, so a spaced `non - sealed` in a block or a class body gets javac's message. At top level the message still differs. Found in task 155ce's review, oracle against jeer:
- `non - sealed class B {}` at top level: `L1 ... class, interface, annotation type, enum, record, method or field expected` against `1:4: <identifier> expected`

## Done when
- Oracle fixtures, added in a fixtures task first, cover the case above across a space and a comment, and pass
- The parser reports it with javac's message at javac's line
