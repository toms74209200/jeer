# Report javac's error at a catch parameter's unclosed dimension

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

`try {} catch (E e[) {}`: javac rejects it with `']' expected`. A catch parameter's name reads its dimensions through `DIMENSIONS` (`src/parser/types.rs`), which peeks a whole dimension before it reads one. An unclosed `[` therefore ends the dimensions without committing, and the clause reports `')' expected` at the end of `e` instead. Found in the review of task 167dc.

## Done when
- A reject fixture from the oracle for an unclosed dimension after a catch parameter's name passes with javac's line and message
- Every fixture and the dev corpus pass, as before
