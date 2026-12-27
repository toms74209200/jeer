# Read annotations at the start of a file that ends behind them

Bounded context: `parser`. Prerequisite: 217z27. Slice this task per context before the first change if the formatter has to change as well.

`JavacParser.parseCompilationUnit` (JDK 25) reads the modifiers of a possible package declaration first, and its loop over the definitions does not start at the end of the file. So a file of modifiers with an annotation and nothing else is accepted, and google-java-format refuses it because the first token was not written. jeer's parser refuses it.

| source | oracle | jeer |
| --- | --- | --- |
| `@A` | 1:3 did not generate token "@" | 1:3 reached end of file while parsing |
| `@A\n` | 1:4 did not generate token "@" | 2:1 reached end of file while parsing |
| `@A(b = 1)` | 1:10 did not generate token "@" | 1:10 reached end of file while parsing |
| `@A @B` | 1:6 did not generate token "@" | 1:6 reached end of file while parsing |
| `@A public` | 1:10 did not generate token "@" | 1:10 reached end of file while parsing |
| `@X(new B() { })` | 1:16 did not generate token "@" | 1:16 reached end of file while parsing |
| `@X(new B() { void f() { } })` | 1:29 did not generate token "@" | 1:29 reached end of file while parsing |
| `@X(new B() { int x; })` | 1:19 ';' expected | 1:23 reached end of file while parsing |
| `@X(new B() { void f() { int x; } })` | 1:30 ';' expected | 1:36 reached end of file while parsing |
| `public` | 1:7 reached end of file while parsing | the same |
| `package a; @A` | 1:14 reached end of file while parsing | the same |
| `import a.B; @A` | 1:15 reached end of file while parsing | the same |

The rows with "';' expected" come from the formatter as well: it is refused at a field or a local variable in a class body inside the annotation, before it can miss the first token. Find out why in GJF before the first change.

A `\n` stands for a line break; the oracle's place is the one of the formatter, which does not count it as a line.

Measured on every prefix of every fixture input (134,030 sources, profile gjf), at the head of 217z27. 218 differ this way. Task 217z25c counts 24 of them among its generated sources.

## Done when
- Every row is reported as the oracle does, pinned by small tests and by an oracle fixture
- The profile cst-roundtrip gives such a file back unchanged
- No prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
