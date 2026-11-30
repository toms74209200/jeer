# Reject an annotated dimension on a `var` lambda parameter as the oracle does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

The oracle rejects an annotated dimension after `var` in an explicit lambda parameter with a message that is not javac's (`expected token` reads as google-java-format's own token check), where jeer formats it. Found in task 155cnem, oracle against jeer, in a method body:
- `r = (var @A []\n a) -> {};`: `L3 ... expected token: '@'; generated a instead` against jeer formatting it

## Done when
- Oracle fixtures, added in a fixtures task first, cover the case above across a newline and a comment, and pass
- jeer reports it with the oracle's message at the oracle's line
