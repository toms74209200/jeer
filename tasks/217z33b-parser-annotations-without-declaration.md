# Accept annotations at the start of a file that ends behind them

Bounded context: `parser` (`package` in `src/parser/compilation_unit.rs`). Prerequisite: 217z33a, without which jeer would accept these files in the profiles of google-java-format.

`JavacParser.parseCompilationUnit` (JDK 25) reads the modifiers of a possible package declaration first when the file starts with `@`, and its loop over the definitions does not start at the end of the file. So a file of modifiers that starts with an annotation and holds nothing else is accepted, and the modifiers are in no tree. jeer's `package` returns to the first token when no `package` follows, so `items` reads the modifiers again and refuses the end of the file.

Measured at master 20ed2bf4d with the profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `@A` | 1:3 did not generate token "@" | 1:3 reached end of file while parsing |
| `@A\n` | 1:4 did not generate token "@" | 2:1 reached end of file while parsing |
| `@A(b = 1)` | 1:10 did not generate token "@" | 1:10 reached end of file while parsing |
| `@A @B` | 1:6 did not generate token "@" | 1:6 reached end of file while parsing |
| `@A public` | 1:10 did not generate token "@" | 1:10 reached end of file while parsing |
| `@sealed` | 1:8 did not generate token "@" | 1:8 reached end of file while parsing |
| `@X(new B() { })` | 1:16 did not generate token "@" | 1:16 reached end of file while parsing |
| `@X(new B() { void f() { } })` | 1:29 did not generate token "@" | 1:29 reached end of file while parsing |
| `@X(new B() { int x; })` | 1:19 ';' expected | 1:23 reached end of file while parsing |
| `@X(new B() { void f() { int x; } })` | 1:30 ';' expected | 1:36 reached end of file while parsing |
| `public` | 1:7 reached end of file while parsing | the same |
| `package a; @A` | 1:14 reached end of file while parsing | the same |
| `import a.B; @A` | 1:15 reached end of file while parsing | the same |
| `; @A` | 1:5 reached end of file while parsing | the same |
| `@A sealed` | 1:4 reached end of file while parsing | the same |
| `@A @interface` | 1:14 reached end of file while parsing | the same |
| `@A ;` | 1:4 class, interface, annotation type, enum, record, method or field expected | the same |

A `\n` stands for a line break.

What the ten profiles do with the first ten rows:

| profile | oracle | jeer |
| --- | --- | --- |
| gjf, gjf-reflow, gjf-trim | refuses as in the table | refuses with the parser's message |
| unused-imports | returns the source | refuses with the parser's message |
| whitespace, import-order, import-order-newline, toggle | accepts | the same |
| cst-roundtrip | has no oracle; the source has to come back | refuses |
| lexer-roundtrip | has no oracle | returns the source |

unused-imports returns the source with a comment in front of the annotation too, also with one that javac's doc comment parser throws on, as `/// -`, a tab and `a`.

## Measured with a prototype

The prototype gives an end of the file behind the modifiers back as the position to go on from, without anything carried, on top of 217z33a.

- Every row agrees in all profiles, with and without `--check`.
- Of 137,371 prefixes of the fixture inputs without a `///` comment, 235 differ from the oracle this way, and all of them agree afterwards. None differs that agrees today. Of 12,726 prefixes with such a comment, 16 change, and all of them agree afterwards.
- Of 30,000 generated files of annotations, 15,036 differ today and agree afterwards. None differs that agrees today. What is left is in the parser already and refused by both: the column of a repeated `non-sealed`, and "illegal start of expression" for `int x @B int y;` in an anonymous class body.

## Done when
- Every row is reported as the oracle does, pinned by small tests, by oracle fixtures in the gjf table for a missed token and for a dropped semicolon, and by one in the unused-imports table
- The profile cst-roundtrip gives such a file back unchanged
- No prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
