# Report the end of the source at its U+001A

Bounded context: `parser`. Prerequisite: none.

The end-of-file token of javac lies at the U+001A that ends the source. The lexer ends the tokens there, but the parser reports an error at the end of the source at the length of the text. So the message is the same, but the column or the line differs. An error at the end of the previous token is right.

Measured with the profiles gjf and unused-imports. `^Z` stands for U+001A:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { int x = ^Z; }` | 1:19 reached end of file while parsing | 1:23 reached end of file while parsing |
| `class A { int x = ^Z` | 1:19 reached end of file while parsing | 1:20 reached end of file while parsing |
| `class A { void f(^Z) { } }` | 1:18 reached end of file while parsing | 1:26 reached end of file while parsing |
| `@A(b = ^Z) class B { }` | 1:8 reached end of file while parsing | 1:22 reached end of file while parsing |
| `class A { Object o = @A b.class ^Z; }` | 1:33 no annotations are allowed in the type of a class literal | 1:37 no annotations are allowed in the type of a class literal |
| `class A { void f(A ... this ^Z) { } }` | 1:29 varargs notation not allowed on receiver parameter | 1:37 varargs notation not allowed on receiver parameter |
| `module m { provides a.B ^Z with c.D; }` | 1:25 'with' expected | 1:38 'with' expected |
| `class A { ^Z }` | 1:10 reached end of file while parsing | the same |

## Done when
- Every row is reported as the oracle does in both profiles, pinned by small tests and by an oracle fixture
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- The dev corpus still matches every file, and every fixture passes
