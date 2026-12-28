# Refuse a U+001A right behind the last token

Bounded context: `gjf`. Prerequisite: 217z57.

google-java-format refuses a file whose U+001A at the end follows a token or a comment without white space between them, because no operation generates the character. Behind white space it is accepted. jeer accepts both and drops the character.

Measured with the profile gjf. `^Z` stands for U+001A:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { }^Z` | 1:13 did not generate token "^Z" | accepted |
| `class A { };^Z` | 1:13 did not generate token "^Z" | accepted |
| `class A { } /* c */^Z` | 1:21 did not generate token "^Z" | accepted |
| `package a;^Z` | 1:12 did not generate token "^Z" | accepted |
| `import a.B;^Z` | 1:13 did not generate token "^Z" | accepted |
| `class A { } \u001a` | accepted | 1:19 did not generate token "\" |
| `class A { } ^Z` | accepted | the same |

## Done when
- Every row is reported as the oracle does, pinned by small tests and by an oracle fixture
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- The dev corpus still matches every file, and every fixture passes
