# Report the end of the file behind annotations of a type

Bounded context: `parser`. Prerequisite: 217z27.

javac reads the annotations of a type, sees that nothing they can belong to follows, and reports at the first of them. When the file has ended by then, it says so. jeer names the missing expression or type instead. The keyword `void` in parentheses behaves the same.

| source | oracle | jeer |
| --- | --- | --- |
| `class A { Object o = (@X i` | 1:23 reached end of file while parsing | 1:23 illegal start of expression |
| `class A { void f() { int @X` | 1:26 reached end of file while parsing | 1:26 illegal start of expression |
| `class A { void f() { x = @A b` | 1:26 reached end of file while parsing | 1:26 illegal start of expression |
| `class A { Object o = (void` | 1:23 reached end of file while parsing | 1:23 illegal start of expression |
| `class A { int @B` | 1:15 reached end of file while parsing | 1:15 illegal start of type |
| `class A { List<B> @A` | 1:19 reached end of file while parsing | 1:19 illegal start of type |
| `record R(String @A` | 1:17 reached end of file while parsing | 1:17 illegal start of type |
| `class A { void f(final int @A` | 1:28 reached end of file while parsing | the same |
| `class A { void f() { x = @A` | 1:28 reached end of file while parsing | the same |

`JavacParser.reportSyntaxError` (JDK 25) gives "reached end of file while parsing" whenever the current token is the end of the file, at whatever place it reports. `Scan::diagnose` in `src/parser/grammar.rs` does the same for the token at `Proposition::at`, and `Rule` gives the place. So `at` has to be the token javac's parser stands at, and the place an earlier one. javac calls `illegal(annos.head.pos)` or `illegal(typeAnnos.head.pos)` for these: look for every such call.

Measured on every prefix of every fixture input (134,030 sources, profile gjf), at the head of 217z27. 1,483 differ this way, 777 with "illegal start of expression" and 706 with "illegal start of type".

## Done when
- Every row is reported as the oracle does, pinned by small tests, with a row for each place javac reports at the first annotation
- None of the 1,483 prefixes is left, or each kind left is named with the reason
- No prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
