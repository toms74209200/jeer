# Leave ignorable characters out of a word before it is looked up as a keyword

Bounded context: `lexer`. Prerequisite: none.

`JavaTokenizer.scanIdent` (JDK 25) reads over a character that `Character.isIdentifierIgnorable` accepts and does not put it into the name, so `private` with U+001A or U+00AD in it or behind it is the keyword. A U+001A at the end of the file ends the word and belongs to no token. jeer keeps the character in the word and looks that up, so it reads an identifier.

Measured with 217z33b in place, with the profile gjf. `^Z` stands for U+001A, `<AD>` for U+00AD:

| source | oracle | jeer |
| --- | --- | --- |
| `@B @interface^Z` | 1:15 reached end of file while parsing | 1:15 did not generate token "@" |
| `@B @interface<AD>` | 1:15 reached end of file while parsing | 1:15 did not generate token "@" |
| `class A { } class^Z` | 1:19 reached end of file while parsing | 1:13 reached end of file while parsing |
| `int^Z` | 1:1 class, interface, annotation type, enum, record, method or field expected | 1:1 reached end of file while parsing |
| `class A { } true^Z` | 1:13 class, interface, annotation type, enum, record, method or field expected | 1:13 reached end of file while parsing |
| `@A public^Z` | 1:11 did not generate token "@" | 1:4 reached end of file while parsing |
| `@A public<AD>` | 1:11 did not generate token "@" | 1:4 reached end of file while parsing |
| `@A pri^Zvate` | 1:12 did not generate token "@" | 1:4 reached end of file while parsing |
| `class A { } @B @interface^Z` | 1:27 reached end of file while parsing | the same |
| `class A { } @B i^Z` | 1:16 reached end of file while parsing | the same |
| `class A { boolean b = true<AD>; }` | accepted | the same |

In the profile unused-imports jeer accepts the first two rows, which the oracle refuses, and refuses `@A public^Z`, which the oracle accepts. Of 25,000 files generated with a bad token or a U+001A at many places, 5 are accepted wrongly this way.

## Done when
- Every row is reported as the oracle does in both profiles, pinned by small tests
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not read more slowly
- The dev corpus still matches every file, and every fixture passes
