# Report an error of the parser that comes before a bad token

Bounded context: `parser`. Prerequisite: 217z25a, which makes `lexer::read` hand out the tokens in front of the bad token. Slice this task again before the first change if it is too large for one branch; no slice may make a source differ from the oracle that agrees before it.

javac's parser (JDK 25) reads tokens as it goes, so an error it reports before its scanner reads a bad token is the first one, and google-java-format reports javac's first error. `Scanned::new` in `src/parser.rs` scans the whole source first and gives the error of the lexer, whatever stands in front of it.

## The rule

The lexer's error comes first exactly when javac's scanner has read the bad token, as the current token or by a look ahead, before the parser reports.

- `Scanner.nextToken` reads one token, so the current token is always read. `Scanner.token(n)` reads `n` tokens ahead and keeps them.
- `JavaTokenizer.lexError` logs at once and sets `errPos`; `JavacParser.reportSyntaxError` logs only at a position behind `S.errPos()`. A malformed unicode escape is logged by `UnicodeReader` without `errPos` and without an `ERROR` token.
- The tokens in front of the bad token are the same for javac whatever follows. So jeer can parse them alone: when that fails, the lexer's error comes first exactly when javac had read their end before it reported that failure.
- `Proposition::at` is not that token everywhere: it is the token whose being the end of the file picks javac's message. javac logs "not a statement" after the expression and "class, interface, annotation type, enum, record, method or field expected" after it tried a member, with `at` at their start.
- javac looks ahead without a bound in `analyzeParens` (to one token behind the matching parenthesis), `analyzePattern`, `isUnboundMemberRef`, `skipAnnotation` and for `yield (` (to one token behind the matching parenthesis). It peeks one to three tokens in `term3` at an identifier (`->`), in `ident` at `_` (`[`), `isRecordStart`, `isSealedClassStart`, `isNonSealedClassStart`, `estimateEnumeratorOrMember`, `parsePattern` at `(`, at `import module` and at `requires transitive`.
- jeer backtracks and looks ahead in other ways, so what jeer touched does not decide it.

## Measured

At master 6129de117 with the profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { int 1; int x = 1_; }` | 1:14 <identifier> expected | 1:27 illegal underscore |
| `class A { int 1; int x = "a; }` | 1:14 <identifier> expected | 1:26 unclosed string literal |
| `class A { int 1; # }` | 1:14 <identifier> expected | 1:18 illegal character: '#' |
| `class A { int 1 # }` | 1:14 <identifier> expected | 1:17 illegal character: '#' |
| `class A { int 1; /* open` | 1:14 <identifier> expected | 1:18 unclosed comment |
| `class A { int 1;\u12 }` | 1:14 <identifier> expected | 1:21 illegal unicode escape |
| `class A { a b c; char d = ''; }` | 1:14 ';' expected | 1:27 empty character literal |
| `class A { int x = 1 + ; # }` | 1:23 illegal start of expression | 1:25 illegal character: '#' |
| `class A { void f() { a + b; int x = #; } }` | 1:24 not a statement | 1:37 illegal character: '#' |
| `class A { void f() { g(a b, #); } }` | 1:25 ')' or ',' expected | 1:29 illegal character: '#' |
| `class A { Object x = (A<B, C>) ) d; int y = #; }` | 1:32 illegal start of expression | 1:45 illegal character: '#' |
| `class A { void f(Object o) { switch (o) { case A(B b, , C c) -> 1; default -> #; } } }` | 1:55 illegal start of type | 1:79 illegal character: '#' |
| `class A { void f() { if (x instanceof A(B b, , C c) && #) { } } }` | 1:46 illegal start of type | 1:56 illegal character: '#' |
| `class A { void f() { a < b , > :: c; x = #; } }` | 1:30 illegal start of type | 1:42 illegal character: '#' |
| `class A { void f() { yield (a b); x = #; } }` | 1:33 -> expected | 1:39 illegal character: '#' |
| `class A { void f() { x = enum; y = #; } }` | 1:26 as of release 5, 'enum' is a keyword, and may not be used as an identifier | 1:36 illegal character: '#' |
| `class A { record 1 # }` | 1:11 'record' is not allowed here | 1:20 illegal character: '#' |
| `enum E { A, B c # }` | 1:14 ',', '}', or ';' expected | 1:17 illegal character: '#' |

The oracle reports the bad token for these, as jeer does today; they must stay:

| source | oracle | javac read the bad token |
| --- | --- | --- |
| `class A { int x = 1_ }` | 1:20 illegal underscore | as the current token |
| `class A { int x\u12 }` | 1:20 illegal unicode escape | with `x`, which touches it |
| `class A { void f() { a + b # } }` | 1:28 illegal character: '#' | before it logs "not a statement" |
| `a # b; class A { }` | 1:3 illegal character: '#' | before it gives up the member |
| `class A { Object x = (A<B, , C> #) d; }` | 1:33 illegal character: '#' | in `analyzeParens` |
| `class A { void f(Object o) { switch (o) { case A(B b, , C c, #) -> 1; } } }` | 1:62 illegal character: '#' | in `analyzePattern` |
| `class A { void f() { a < b , # > :: c; } }` | 1:30 illegal character: '#' | in `isUnboundMemberRef` |
| `class A { void f() { x = enum # } }` | 1:31 illegal character: '#' | peeking for `->` |
| `class A { record # }` | 1:18 illegal character: '#' | in `isRecordStart` |

Of 24,500 generated sources with a syntax error, a bad token or both, 9,654 differ from the oracle at master. A throwaway build that parsed the tokens in front of the bad token and took the parser's error whenever its `Proposition::at` was in front of the bad token left 607: 9,474 agreed anew, and 427 differed anew, where javac had read further than `at`. By the message jeer gave: "not a statement" 168, "class, interface, annotation type, enum, record, method or field expected" 66, "',', '}', or ';' expected" 49, "illegal start of expression" 35, "class, interface, enum, or record expected" 23, "';' expected" 23, "illegal start of type" 10, "'record' is not allowed here" 9, "')' expected" 7, "'sealed' is not allowed here" 6, "'var' is not allowed here" 6, "underscore not allowed here" 6, others 19.

## Done when
- Every row of both tables is reported as the oracle does, pinned by small tests
- A source whose bad token javac reads before its parser reports is still reported at that token, for a look ahead over a long parenthesis or pattern, for a short peek and for none
- An error whose place in javac's reading is not known keeps the lexer's error
- Accepted sources are not parsed more slowly, and a rejected long file stays linear
- The dev corpus still matches every file, and every fixture passes
