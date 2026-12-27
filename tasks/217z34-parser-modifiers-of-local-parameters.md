# Refuse a wrong modifier of a lambda parameter, a loop variable or a resource

Bounded context: `parser`. Prerequisite: 217z27.

`JavacParser.optFinal` (JDK 25) reads any modifiers and then refuses every one but `final`, at the token behind them, with "modifier ... not allowed here". jeer does this for the parameters of methods and of `catch`. In a lambda, the header of a `for` and the resources of a `try` it refuses the first token of the list instead, and it accepts one source the oracle rejects.

Measured at the head of 217z27 with the profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { Object o = (int b, static int a) -> 1; }` | 1:37 modifier static not allowed here | accepted |
| `class A { Object o = (final static int a) -> 1; }` | 1:36 modifier static not allowed here | 1:23 illegal start of expression |
| `class A { void f() { for (final static int i = 0; ; ) {} } }` | 1:40 modifier static not allowed here | 1:27 illegal start of expression |
| `class A { void f() { for (final static int i : x) {} } }` | 1:40 modifier static not allowed here | 1:27 illegal start of expression |
| `class A { void f() { try (final static R r = a) {} } }` | 1:40 modifier static not allowed here | 1:27 illegal start of expression |
| `class A { Object o = (final static` | 1:35 modifier static not allowed here | 1:35 reached end of file while parsing |
| `class A { Object o = (int a, static` | 1:36 modifier static not allowed here | 1:36 reached end of file while parsing |
| `class A { void f() { for (final static` | 1:39 modifier static not allowed here | 1:39 reached end of file while parsing |
| `class A { void f() { try (final static` | 1:39 modifier static not allowed here | 1:39 reached end of file while parsing |
| `class A { Object o = (static int a) -> 1; }` | 1:23 illegal start of expression | the same |
| `class A { void f() { for (static int i = 0; ; ) {} } }` | 1:27 illegal start of expression | the same |
| `class A { void f() { try (static R r = a) {} } }` | 1:27 illegal start of expression | the same |
| `class A { void f(static int a) { } }` | 1:25 modifier static not allowed here | the same |

`JavacParser.modifiersOpt` counts a declaration's keyword that ends the modifiers, `enum` or `interface`, among them, so `optFinal` refuses it as well. jeer does this for a pattern only. Measured at the head of 217z26a, where 154 of 160,000 generated sources differ this way:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f(enum a) { } }` | 1:18 modifier enum not allowed here | 1:18 as of release 5, 'enum' is a keyword, and may not be used as an identifier |
| `class A { void f(interface a) { } }` | 1:18 modifier interface not allowed here | 1:18 illegal start of type |
| `class A { void f(@interface a) { } }` | 1:19 modifier interface not allowed here | 1:19 <identifier> expected |
| `class A { Object o = (enum a) -> 1; }` | 1:23 modifier enum not allowed here | 1:23 as of release 5, 'enum' is a keyword, and may not be used as an identifier |
| `class A { void f(enum` | 1:18 modifier enum not allowed here | 1:18 as of release 5, 'enum' is a keyword, and may not be used as an identifier |

## Done when
- Every row is reported as the oracle does, pinned by small tests, with rows for other modifiers and for annotations between them
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
