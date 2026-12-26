# Report the rest of the parser's errors that come before a bad token

Bounded context: `parser`. Prerequisite: 217z25b, which parses the tokens in front of a bad token once and takes the parser's error when the parser had not asked for a token behind them. Slice this task again before the first change if it is too large for one branch; no slice may make a source differ from the oracle that agrees before it.

javac's parser (JDK 25) reads tokens as it goes, so an error it reports before its scanner reads a bad token is the first one, and google-java-format reports javac's first error.

## What decides it today

- `Scanned::lexeme` in `src/parser.rs` records in `Scanned::asked` that the parser asked for a token behind the last one, which is where javac's scanner reads the bad token. `Scan::reading` in `src/parser/grammar.rs` gives `Reading::Short` with the parser's error when no such ask happened and `Reading::NotKnown` otherwise; `parse` then keeps the lexer's error.
- A failure with `Reason::ReadPast` is never the first error, because javac read on behind it. It is made at the top level for a member javac tries speculatively, for a start whose type begins with a name and fails (javac's speculative parser recovers there), and for a block behind the modifier `default`.
- So the lexer's error stays wherever jeer asks for more tokens than javac had read, and wherever what javac read is not ported.

## Measured

At the head of 217z25b with the profile gjf, of 62,386 generated sources with a syntax error, a bad token or both, 673 differ from the oracle (20,956 before 217z25b). None of them agreed before 217z25b.

jeer asks for a token javac had not read, so it keeps the lexer's error where the oracle reports the parser's:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { } 1 #` | 1:13 class, interface, annotation type, enum, record, method or field expected | 1:15 illegal character: '#' |
| `class A { Object v = (A & B c # }` | 1:24 ',', ')', or '[' expected | 1:31 illegal character: '#' |

- `start` and `speculated` in `src/parser/compilation_unit.rs` ask for the token behind the first one of a definition whatever that is; javac peeks there behind `@` and behind a name only.
- `parens::analyze` asks for the tokens behind the current one in tuples before it knows that javac peeks there.

The top level, where what javac's speculative parser read is not ported:

| source | oracle | jeer |
| --- | --- | --- |
| `int x = 1 + ; class A { } #` | 1:13 illegal start of expression | 1:27 illegal character: '#' |
| `void f() { int 1; } #` | 1:12 not a statement | 1:21 illegal character: '#' |
| `x [ ( ; class A { } #` | 1:4 ']' expected | 1:21 illegal character: '#' |
| `A<B x; class A { } #` | 1:5 > or ',' expected | 1:20 illegal character: '#' |
| `x [ 1 class A { } #` | 1:1 class, interface, annotation type, enum, record, method or field expected | 1:19 illegal character: '#' |

Errors of the parser that differ from the oracle without a bad token, and so in front of one:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { default { } }` | 1:11 expected token: 'default'; generated { instead | 1:19 illegal start of type |
| `class A { default { } int 1; }` | 1:26 <identifier> expected | 1:19 illegal start of type |
| `package a.b; record [ (int a) { char ch; }` | 1:22 ']' expected | 1:14 class, interface, enum, or record expected |
| `_ x; class A { }` | 1:1 underscore not allowed here | 1:1 class, interface, annotation type, enum, record, method or field expected |

By the message jeer gives, the largest such classes in the generated sources are a member in an enum body that jeer refuses with "',', '}', or ';' expected" where the oracle reports "illegal start of type", "'(' expected", "'{' or ';' expected" or "';' expected" (148 sources), `this` as a name where the oracle reports "as of release 8, 'this' is allowed as the parameter name for the receiver type only" (12), and the formatter's "did not generate token "@"" where jeer reports the end of the file (24).

## Done when
- Every row of the first two tables is reported as the oracle does, pinned by small tests, or the reason it cannot be known is written down
- No generated source that agrees with the oracle today differs
- Accepted sources are not parsed more slowly, and a rejected long file stays linear
- The dev corpus still matches every file, and every fixture passes
