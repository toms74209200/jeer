# Read the text behind a U+001A as google-java-format does

Bounded context: `gjf`. Prerequisite: none.

google-java-format takes the text from the last token or comment to the end of the file for one piece. If white space starts it, each of its lines is white space, also a line that starts with the unicode escape of U+001A, which jeer splits into characters. A line that starts with `/**` is a doc comment to google-java-format: it formats a closed one and crashes on one that the line does not close. If no white space starts the piece, each of its characters is a token, and the cleanups remove a `;` among them, which moves the place of the rejection.

Measured with the profile gjf. `^Z` stands for U+001A, `<LF>` for a line feed:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { }<LF>\u001a` | accepted | 2:7 did not generate token "\" |
| `class A { }<LF>\u001a class B { }` | accepted | 2:19 did not generate token "\" |
| `class A { }<LF>^Z<LF>/** <p>c */` | accepted, writes `/** c */` | accepted, writes `/** <p>c */` |
| `class A { }<LF> ^Z<LF>/** @deprecated */` | accepted, writes the comment on three lines | accepted, keeps the comment |
| `class A { }<LF>^Z<LF>/** c */ class B { }` | Missing */: /** c */ class B { } (...) | accepted |
| `class A { }<LF>^Z<LF>/** c<LF> */` | Missing */: /** c (...) | accepted |
| `class A { }^Z;` | 1:13 did not generate token "^Z" | 1:14 did not generate token "^Z" |
| `;^Z a;` | 1:4 did not generate token "^Z" | 1:5 did not generate token "^Z" |
| `class A { } \u001a` | accepted | the same |
| `class A { }^Z` | 1:13 did not generate token "^Z" | the same |

## Done when
- Every row is reported or written as the oracle does, pinned by small tests and by an oracle fixture
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- The dev corpus still matches every file, and every fixture passes
