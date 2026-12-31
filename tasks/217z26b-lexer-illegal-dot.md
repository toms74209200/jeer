# Report two dots in a row as javac's tokenizer does

Bounded context: `lexer`. Prerequisites: 217z37c and 217z37e, whose rows `char ch = . ] ; int x; #` and `static a.b.*. #` stand for the last two rows of the table below. Without them the parser's error in front of two dots, which is reported today, would give way to the lexer's.

`JavaTokenizer.readToken` (JDK 25) has one choice for a dot: with two more dots right behind it, it is an ellipsis; with just one more, "illegal '.'" at the second one; with a digit, a number; or else a dot. jeer reads two dots as two tokens, and the parser refuses one of them.

Measured at master 4dbeda8ea with the profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { Object x = a..b; }` | 1:24 illegal '.' | 1:24 <identifier> expected |
| `import a..b;` | 1:10 illegal '.' | 1:10 <identifier> expected |
| `class A { int x = ..; }` | 1:20 illegal '.' | 1:19 illegal start of expression |
| `class A { Object x = a..5; }` | 1:24 illegal '.' | 1:24 <identifier> expected |
| `class A { Object x = 1...5; }` | 1:25 illegal '.' | 1:25 <identifier> expected |
| `class A { int 1; Object x = a..b; }` | 1:14 <identifier> expected | the same |
| `class A { Object x = a. .b; }` | 1:24 <identifier> expected | the same |
| `class A { Object x = a....b; }` | 1:23 ';' expected | the same |
| `class A { Object x = 1..5; }` | 1:24 ';' expected | the same |
| `class A { }.....` | 1:12 class, interface, annotation type, enum, record, method or field expected | the same |
| `class A { Object v = (a 1...) c; }` | 1:24 ')' expected | the same |
| `char ch = ..... ] ;` | 1:11 illegal start of expression | the same |
| `static a.b.*..` | 1:8 class, interface, annotation type, enum, record, method or field expected | the same |

A dot written as a unicode escape counts as a dot, and the column is the one of the second dot's escape.

The tokenizer reads the character behind the second dot before it refuses, so a malformed unicode escape there is reported first, and neither dot is a token by then. `lexer::read` drops only the last token in front of such an escape and still returns the first dot. Since 217z26a the parser reports that dot, as in `..\u12` (oracle 1:7 illegal unicode escape): 35 of 30,000 sources rich in dots, each with just two dots in front of the escape.

## Measured with a prototype

The rule is one arm for `'.'` in `src/lexer/scan.rs`, whose refusal has read up to the character behind the second dot. The `Ellipsis` and the `Dot` row of `Punct::leading` are then never reached. In 30,000 generated sources rich in dots:

| | corrected | differ anew |
| --- | --- | --- |
| this task alone | 2,535 | 307 |
| with 217z26a | 2,659 | 2 |

The 2 are of the kind of the last two rows of the table above, which jeer cannot keep before 217z37c and 217z37e are done.

## Done when
- Every row is reported as the oracle does, those of the lexer pinned by small tests
- `lexer::read` returns no dot for two dots in front of a malformed unicode escape
- No generated source that agrees with the oracle today differs
- No row of `Punct::leading` is left that is never reached
- An accepted dot costs no more than today
- The dev corpus still matches every file, and every fixture passes
