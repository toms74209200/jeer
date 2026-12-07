# Reject a block lambda with statements in a top-level annotation's value

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac rejects a lambda whose block holds a statement in the value of an annotation before a top-level type (checked on the oracle, found by task 168b4-gjf-typed-dot-chains): `@B(f(() -> { g(); })) class T {}` fails with `';' expected` and `@B(f(() -> { return; })) class T {}` with `illegal start of expression`, both at line 1, where jeer formats them; an empty block (`@B(f(() -> {})) class T {}`) is accepted, and so is the same annotation on a member or a local variable (`class T { @B(f(() -> { g(); })) void m() {} }`). The cause is to be found in javac's compilation unit parse of top-level modifiers (JDK 25's compact source files) before porting it.

## Done when
- Oracle fixtures of the cases above are added in a fixtures commit first, and the rejected ones pass with the oracle's message and line, each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every fixture and the dev corpus pass
