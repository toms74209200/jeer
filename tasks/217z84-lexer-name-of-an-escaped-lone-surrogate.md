# Name a lone surrogate written as a unicode escape by its own value

Bounded context: `lexer` first; what the gjf step makes of an escape beside a character reference is a slice of its own in `gjf`. Prerequisite: none. Both refuse every row; only the message differs, for the last row also the error itself.

`UnicodeReader` (JDK 25) keeps a lone surrogate of a unicode escape as its UTF-16 unit, and the illegal character is named by it. `src/lexer/unicode_escapes.rs` decodes it to U+FFFD, so the message names that. A surrogate that a doc comment decodes from a character reference is named by its own value since 213a3c, but it forms no pair with an escape beside it.

Measured at the head of 213a3c with the profile gjf. The comments stand above a method in a class:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { \ud83d }` | 1: illegal character: '\ud83d' | 1:11: illegal character: '\ufffd' |
| `class A { \ude00 }` | 1: illegal character: '\ude00' | 1:11: illegal character: '\ufffd' |
| `` /// ```a&#10;\ud83d&#xDE00; // `` | 3: illegal character: '\ud83d\ude00' | 3:1: illegal character: '\ufffd' |
| `` /// ```a&#10;&#xD83D;\ude00 // `` | 3: illegal character: '\ud83d\ude00' | 3:1: illegal character: '\ud83d' |
| `` /// ```a&#10;&#xD840;\udc00 x; // `` | 3: illegal start of type | 3:1: illegal character: '\ud840' |

Rare: 85 of 3,300 sources generated with surrogates.

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No generated source that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not read more slowly
- The dev corpus still matches every file, and every fixture passes
