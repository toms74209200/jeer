# Report a modifier error in a declaration as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's blockStatement takes a statement whose first token is `final` or `@` as a declaration before it parses the modifiers (case FINAL, MONKEYS_AT), so an error inside the modifiers is reported by modifiersOpt. jeer's `statement_kind` (`src/parser/statements.rs`) decides that only after `modifiers()` succeeds inside its probe. When the modifiers fail, the probe gives `Statement::Other` and the statement is parsed as an expression. Found in task 155ca's review, oracle against jeer:
- `final @ 1 x;` in a method body: `L3 ... <identifier> expected` against `3:5: illegal start of expression`

## Done when
- Oracle fixtures, added in a fixtures task first, cover the case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
