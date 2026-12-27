# Report a bad token javac reads before a late error of the parser

Bounded context: `parser`. Prerequisite: 217z26a.

javac reports some errors only when it has read what they are about, and by then its scanner has read the token behind it. When that token is a bad one, the lexer's error comes first. jeer finds the error without asking for that token, so `Scan::reading` in `src/parser/grammar.rs` takes the parser's.

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { if (x) int y; #` | 1:36 illegal character: '#' | 1:33 variable declaration not allowed here |
| `class A { void f() { if (x) class B { } #` | 1:41 illegal character: '#' | 1:29 class, interface or enum declaration not allowed here |
| `class A { void f() { finally { } #` | 1:34 illegal character: '#' | 1:22 'finally' without 'try' |
| `class A { void f() { else { } #` | 1:31 illegal character: '#' | 1:22 'else' without 'if' |
| `class A { void f() { x = o instanceof @B R() #` | 1:46 illegal character: '#' | 1:39 annotations not allowed on record patterns |
| `class A { void f() { x = (var[] a) #` | 1:36 illegal character: '#' | 1:33 'var' is not allowed as an element type of an array |
| `class A { void f() { x = (a, b c) #` | 1:35 illegal character: '#' | 1:26 invalid lambda parameter declaration (...) |
| `class A { void f() { switch (x) { case 1 -> ; #` | 1:47 illegal character: '#' | 1:45 unexpected statement in case, expected is an expression, a block or a throw statement |
| `class A { void f() { x = yield(1) #` | 1:35 illegal character: '#' | 1:26 invalid use of a restricted identifier 'yield' (...) |
| `class A { void f() { g((int a .b) #` | 1:35 illegal character: '#' | 1:33 ',', ')', or '[' expected |
| `class A { void f() { switch (o) { case R(final Q(int y) #` | 1:57 illegal character: '#' | 1:42 modifier final not allowed here |
| `class A { void f() { x = (a [], b) -> 1; #` | 1:42 illegal character: '#' | 1:28 ')' expected |
| `class A { void f() { if (x) int y; } int z = #` | 1:33 variable declaration not allowed here | the same |

The token javac stands at when it reports is what `Proposition::at` means, and `Rule` gives the place: with the right `at`, `Scan::diagnose` asks for that token, and the end of the file behind such an error is reported as javac does as well (217z31 has rows of that kind).

Measured at the head of 217z26a: of 102,882 fixture inputs cut behind a token and followed by a bad token, 251 differ this way, 59 of them with "variable declaration not allowed here".

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
