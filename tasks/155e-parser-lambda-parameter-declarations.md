# Reject the lambda parameter lists javac rejects

Bounded context: `parser` (`src/parser/expressions.rs`).

javac checks a lambda's parameter list as a whole and reports `invalid lambda parameter declaration` when it mixes forms; jeer accepts some of these or reports another message. Found in task 155's review, oracle against jeer:
- `Object o = (String` then `, int b) -> 1;`: the oracle rejects it at L2, jeer accepts it
- `Object o = (int a, int` then `) -> 1;`: the oracle reports `invalid lambda parameter declaration` at L2, jeer `<identifier> expected` on line 2
- `I i = (String @A ... xs) -> {};` in a method body (found in the review of task 155ci): the oracle formats it, against jeer reporting `3:19: <identifier> expected` at the annotation before `...`

## Done when
- Oracle fixtures, added in a fixtures task first, cover mixed and incomplete lambda parameter lists and the annotated varargs parameter, and pass with javac's message and line
