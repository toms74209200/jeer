# Report the rest of the parser's errors that come before a bad token

Bounded context: `parser`. Prerequisites: none left. The parser parses the tokens in front of a bad token once and takes its own error when it had not asked for a token behind them, and it asks for a token only where javac peeks. Slice this task again before the first change if it is too large for one branch; no slice may make a source differ from the oracle that agrees before it.

javac's parser (JDK 25) reads tokens as it goes, so an error it reports before its scanner reads a bad token is the first one, and google-java-format reports javac's first error.

## What decides it today

- `Scanned::lexeme` in `src/parser.rs` records in `Scanned::asked` that the parser asked for a token behind the last one, which is where javac's scanner reads the bad token. `Scan::reading` in `src/parser/grammar.rs` gives `Reading::Short` with the parser's error when no such ask happened and `Reading::NotKnown` otherwise; `parse` then keeps the lexer's error.
- A failure with `Reason::ReadPast` is never the first error, because javac read on behind it. It is made at the top level for a member javac tries speculatively, for a start whose type begins with a name and fails (javac's speculative parser recovers there), and for a block behind the modifier `default`.
- So the lexer's error stays wherever jeer asks for more tokens than javac had read, and wherever what javac read is not ported.

## Measured

At the head of 217z25b with the profile gjf, of 62,386 generated sources with a syntax error, a bad token or both, 673 differ from the oracle (20,956 before 217z25b). None of them agreed before 217z25b.

The top level, where what javac's speculative parser read is not ported:

| source | oracle | jeer |
| --- | --- | --- |
| `int x = 1 + ; class A { } #` | 1:13 illegal start of expression | 1:27 illegal character: '#' |
| `void f() { int 1; } #` | 1:12 not a statement | 1:21 illegal character: '#' |
| `x [ ( ; class A { } #` | 1:4 ']' expected | 1:21 illegal character: '#' |
| `A<B x; class A { } #` | 1:5 > or ',' expected | 1:20 illegal character: '#' |
| `x [ 1 class A { } #` | 1:1 class, interface, annotation type, enum, record, method or field expected | 1:19 illegal character: '#' |

Measured at the head of 217z26a, where 174 of 160,000 generated sources still take the lexer's error behind a definition refused at the top level:

| source | oracle | jeer |
| --- | --- | --- |
| `A<B> @interface #` | 1:1 class, interface, annotation type, enum, record, method or field expected | 1:17 illegal character: '#' |
| `A[] :: #` | 1:1 class, interface, annotation type, enum, record, method or field expected | 1:8 illegal character: '#' |
| `<T> switch 1 #` | 1:14 illegal character: '#' | 1:1 class, interface, annotation type, enum, record, method or field expected |

`speculated` in `src/parser/compilation_unit.rs` reads the type without what `term3Rest` reads behind the brackets of an array, so it refuses `A[] . x y;`, which javac reads as a field.

Errors of the parser that differ from the oracle without a bad token, and so in front of one:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { default { } }` | 1:11 expected token: 'default'; generated { instead | 1:19 illegal start of type |
| `class A { default { } int 1; }` | 1:26 <identifier> expected | 1:19 illegal start of type |
| `interface I { default { } }` | 1:23 initializers not allowed in interfaces | 1:23 illegal start of type |
| `record R(int a) { default { } }` | 1:27 instance initializers not allowed in records | 1:27 illegal start of type |
| `package a.b; record [ (int a) { char ch; }` | 1:22 ']' expected | 1:14 class, interface, enum, or record expected |
| `_ x; class A { }` | 1:1 underscore not allowed here | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `assert x;` | 1:1 as of release 1.4, 'assert' is a keyword, and may not be used as an identifier | 1:1 statements not expected outside of methods and initializers |

By the message jeer gives, the largest such classes in the generated sources are a keyword as the name of a member, which task 217z36 has corrected for fields and methods (217z36b has the enum constants), and the formatter's "did not generate token "@"" where jeer reported the end of the file, which task 217z33b has corrected.

## Done when
- Every row of the first table is reported as the oracle does, pinned by small tests, or the reason it cannot be known is written down
- No generated source that agrees with the oracle today differs
- Accepted sources are not parsed more slowly, and a rejected long file stays linear
- The dev corpus still matches every file, and every fixture passes
