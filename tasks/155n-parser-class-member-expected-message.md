# Report a stray token among top-level declarations as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac reports a token that starts no declaration after a type declaration with `class, interface, annotation type, enum, record, method or field expected`, and Spotless prints that message. jeer reports `illegal start of type` (ty()'s message since task 155ca). Found in the review of shampoo's review-workflow, oracle against jeer:
- `tests/fixtures/gjf/reject-extra-brace` (`class A {`, `}` then `}`): `L3 ... class, interface, annotation type, enum, record, method or field expected` against `3:1: illegal start of type`
- `abstract` then `;` at top level: `L2 ... class, interface, annotation type, enum, record, method or field expected` against `2:1: illegal start of type`. Task 155ca gives this message for the same input in a block, through type_declaration

Task 155cj ports javac's top-level choice (a type declaration start, else a method or field shape, else this message; the message after a package declaration is task 155cv's), so jeer now gives both cases above javac's message at javac's line; their fixtures and the message test rows remain. jeer also has `class, interface, enum, or record expected` at `src/parser.rs` (an import after a declaration); whether javac 25 reaches that message there is part of this task.

## Done when
- jeer rejects `reject-extra-brace` with its `expected.error` message at its line
- Oracle fixtures, added in a fixtures task first, cover top-level `abstract` then `;` across a newline and a comment, and pass
- Every site in the parser that reports a missing declaration gives the message javac gives there, checked against the oracle
