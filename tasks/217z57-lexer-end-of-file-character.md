# End the source at U+001A

Bounded context: `lexer`. Prerequisite: none.

`JavaTokenizer.readToken` (JDK 25) returns the end of the file for a U+001A that starts a token, wherever it stands, and javac reads nothing behind it. jeer takes it for the end only as the last character of the file; elsewhere it is an illegal character. A file that ends with a line break and U+001A, as old DOS editors write it, is refused this way: the first pass writes a line break behind the character.

Measured with the profile gjf. `^Z` stands for U+001A, `<LF>` for a line feed:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { }<LF>^Z` | `class A {}<LF>^Z<LF>` | 2:1 illegal character |
| `class A { }<LF>^Z<LF>` | `class A {}<LF>^Z<LF>` | 2:1 illegal character |
| `class A { } ^Z class B { }` | accepted | 1:13 illegal character |
| `class A { } ^Z #` | accepted | 1:13 illegal character |
| `class A { ^Z }` | 1:10 reached end of file while parsing | 1:11 illegal character |
| `class A { int x = 1^Z; }` | 1:20 reached end of file while parsing | 1:20 illegal character |
| `class A { } ^Z` | accepted | the same |

In the profile unused-imports the oracle accepts `class A { }^Z class B { }` and `^Zclass A { }` as well, which jeer refuses at the character.

## Done when
- Every row is reported or written as the oracle does in both profiles, pinned by small tests and by an oracle fixture
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- The dev corpus still matches every file, and every fixture passes
