# Report the type-start errors javac reports

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's term3 reports a token that cannot start a type in TYPE mode as `illegal start of type` (JavacParser.illegal), and ident() reports `_` where a name is required as `underscore not allowed here`. jeer reports `<type> expected` in the first case and accepts `_` in the second. Found in task 155c's review, oracle against jeer:
- `class A extends` then `{` on the next line: `L2 ... illegal start of type` against `2:1: <type> expected`
- `class A implements` then `{`: `L2 ... illegal start of type` against `2:1: <type> expected`
- `b = a instanceof` then `;` (line 4): `L4 ... illegal start of type` against `4:5: <type> expected`
- `try (final` then `) {}` (line 4): `L4 ... illegal start of type` against `3:10: illegal start of expression`
- `final` then `;` in a method body (line 4): `L4 ... illegal start of type` against `3:5: illegal start of expression`
- `@B` then `;` in a method body (line 4): `L4 ... illegal start of type` against `4:5: <type> expected`
- `void f() throws` then `_ {}` (line 3): `L3 ... underscore not allowed here`, which jeer formats
- `a = new` then `_();` (line 4): `L4 ... underscore not allowed here`, which jeer formats
- `abstract R` then `;` in a method body (line 3): `L3 ... class, interface, annotation type, enum, record, method or field expected` (JavacParser.blockStatement case ABSTRACT, STRICTFP) against `3:5: illegal start of expression`
- `strictfp R` then `;` in a method body: the same `L3` message against `3:5: illegal start of expression`
- `synchronized R` then `;` in a method body: `L3 ... '(' expected` (case SYNCHRONIZED, accept(LPAREN)) against `3:17: Punct(LParen) expected`

Task 155c made a block statement that starts with `final` or `@` a declaration whatever follows (JavacParser.blockStatement). The oracle gives `L3 ... <identifier> expected` for `final R` then `;` and for `@B R` then `;`, and jeer now matches. Oracle fixtures do not yet cover these cases.

statement_kind (`src/parser/statements.rs`) decides that rule after `p.ty()?`, so when no type follows `final` or `@`, the probe fails and the statement is parsed as an expression. JavacParser.resource and blockStatement decide before parseType(). Moving the decision ahead of `ty()` lets local_variable_head's `ty()` report the missing type at javac's token.

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, including the two block-statement declarations, and pass
- The parser reports each with javac's message at javac's line
