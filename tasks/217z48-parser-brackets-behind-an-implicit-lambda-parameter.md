# Read the brackets behind the name of an implicit lambda parameter

Bounded context: `parser` (`ImplicitParameter` in `src/parser/lambdas.rs`). Prerequisite: 217z30. Only sources that both refuse.

`implicitParameter` of `JavacParser` (JDK 25) calls `variableDeclaratorId` without a type, which reads the brackets behind the name of a lambda parameter, with their annotations, and goes on. jeer refuses the annotations although a `[` follows, and stops at brackets without any.

## Measured

At the head of 217z30, by message, line and column.

| source | oracle | jeer |
| --- | --- | --- |
| `class A { Object o = (a, b @A []` | 1:33 reached end of file while parsing | 1:28 illegal start of expression |
| `class A { Object o = (a, b @A [] ;` | 1:33 ')' expected | 1:28 illegal start of expression |
| `class A { Object o = (a, b []` | 1:30 reached end of file while parsing | 1:27 ')' expected |
| `class A { Object o = (a, b [] ;` | 1:30 ')' expected | 1:27 ')' expected |
| `class A { Object o = (a @A [], b) -> 1; }` | 1:22 java.lang.NullPointerException: Cannot invoke "com.sun.source.tree.Tree.getKind()" because "node" is null (...) | 1:25 illegal start of expression |
| `class A { Object o = (a [], b) -> 1; }` | the same NullPointerException at 1:22 | 1:24 ')' expected |
| `class A { Object o = (a, b @A []) -> 1; }` | 1:24 ')' expected | the same |
| `class A { Object o = (a, b []) -> 1; }` | 1:24 ')' expected | the same |
| `class A { Object o = (a, b @A` | 1:28 reached end of file while parsing | the same |
| `class A { Object o = (a [], b` | 1:27 '.class' expected | the same |

In the rows with the NullPointerException, javac accepts the source and google-java-format crashes on it. The crash belongs to the formatter: do the parser's part here, and leave the message to a task of its own if it needs a change in `gjf`.

## Done when
- Each row that javac refuses is reported as the oracle does, pinned by small tests
- Neither row with the NullPointerException is accepted by jeer
- No prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
