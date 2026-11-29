# Report a stray token among top-level declarations as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac reports a token that starts no declaration after a type declaration with `class, interface, annotation type, enum, record, method or field expected`, and Spotless prints that message. jeer reports `<type> expected`. Found in the review of shampoo's review-workflow, oracle against jeer:
- `tests/fixtures/gjf/reject-extra-brace` (`class A {`, `}` then `}`): `L3 ... class, interface, annotation type, enum, record, method or field expected` against `3:1: <type> expected`

jeer also has `class, interface, enum, or record expected` at `src/parser.rs` and `src/parser/declarations.rs`; whether javac 25 reaches that message at those sites is part of this task.

## Done when
- jeer rejects `reject-extra-brace` with its `expected.error` message at its line
- Every site in the parser that reports a missing declaration gives the message javac gives there, checked against the oracle
