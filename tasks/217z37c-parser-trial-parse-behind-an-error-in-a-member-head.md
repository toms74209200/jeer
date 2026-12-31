# Read the head of a top level member on behind a syntax error as javac's trial does

Bounded context: `parser`. Prerequisite: 217z37b, which holds the design.

In the trial parse `formalParameters`, `formalParameter`, `variableDeclaratorId`, `methodDeclaratorRest` and `variableDeclaratorsRest` go on behind a name that is missing (`ident` reads nothing), a token that is missing (`accept` reads nothing and sets `errorEndPos`) and an illegal start (`illegal` sets `errorEndPos`). `methodDeclaratorRest` skips to a brace when the body does not start. Port these as recovered productions of the head of a member: the parameter list, the dimensions, the throws clause, the default value, the start of the body and the declarators of a field up to their initializers. The body itself is read by the strict grammar here; what follows a syntax error inside it is 217z37d.

Measured at the head of 217z37a, profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `void f(b, static int a) { }` | 1:18 modifier static not allowed here | 1:9 <identifier> expected |
| `void f(b, final final int a) { }` | 1:17 repeated modifier | 1:9 <identifier> expected |
| `void f(b, int... c, int d) { }` | 1:18 varargs parameter must be the last parameter | 1:9 <identifier> expected |
| `void f(b, int a) { int 1; }` | 1:20 not a statement | 1:9 <identifier> expected |
| `void f(b) { x + 1; }` | 1:15 not a statement | 1:9 <identifier> expected |
| `void f(int a { x + 1; }` | 1:18 not a statement | 1:13 ',', ')', or '[' expected |
| `void f(int a,) { x + 1; }` | 1:20 not a statement | 1:14 illegal start of type |
| `void f(int[ a, static int b) { }` | 1:23 modifier static not allowed here | 1:12 ']' expected |
| `void f(static @` | 1:16 modifier static not allowed here | 1:16 reached end of file while parsing |
| `void f() throws { x + 1; }` | 1:21 not a statement | 1:16 <identifier> expected |
| `void f() g` | 1:10 not a statement | 1:9 '{' or ';' expected |
| `void f() g { x + 1; }` | 1:10 not a statement | 1:9 '{' or ';' expected |
| `x(int x) thr` | 1:10 not a statement | 1:9 '{' or ';' expected |
| `sealed() t` | 1:10 not a statement | 1:9 '{' or ';' expected |
| `sealed non(final int x) th` | 1:25 not a statement | 1:1 'sealed' is not allowed here |
| `int x = , y = (a, int b) -> 1;` | 1:15 invalid lambda parameter declaration (...) | 1:9 illegal start of expression |
| `void f(b, int a, 1) { }` | 1:9 <identifier> expected | the same |
| `int x = 1 y;` | 1:10 ';' expected | the same |
| `class A { void f(b, static int a) { } }` | 1:19 <identifier> expected | the same |

Of the 1,383 generated differences counted in 217z37b, jeer answers 213 with `<identifier> expected`, 49 with `',', ')', or '[' expected` and 32 with `'{' or ';' expected`. Where the "not a statement" behind a head without a body comes from is not read yet: read `methodDeclaratorRest` and what the second read does with the tokens first.

With a bad token behind the member the trial decides whether it is reached: javac reads on behind the syntax error, and the bad token comes first only if the trial gets there. jeer does not know how far that is, marks the failure as `Reason::ReadPast` and keeps the lexer's error. The recovered productions of this task tell the place, so the failure can be marked by what they read. Measured at the head of 217z25d, the same in the profile unused-imports:

| source | oracle | jeer |
| --- | --- | --- |
| `int x = 1 + ; class A { } #` | 1:13 illegal start of expression | 1:27 illegal character: '#' |
| `int x = 1 + ; #` | 1:15 illegal character: '#' | the same |
| `int x = 1 y; #` | 1:10 ';' expected | 1:14 illegal character: '#' |
| `Object o = g(int a), y; #` | 1:18 '.class' expected | 1:25 illegal character: '#' |
| `A<B> f(1, int #` | 1:8 illegal start of type | 1:15 illegal character: '#' |
| `void f(1, A<B> a, static #` | 1:8 illegal start of type | 1:26 illegal character: '#' |
| `void f(1, A<B> a, int b) #` | 1:8 illegal start of type | 1:26 illegal character: '#' |
| `void f() [] { } } #` | 1:9 '{' or ';' expected | 1:19 illegal character: '#' |
| `char ch = . ] ; int x; #` | 1:11 illegal start of expression | 1:24 illegal character: '#' |

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column; every accepted source stays accepted and every refused one refused
- Accepted sources are not parsed more slowly, no nesting shape takes more stack, and a refused long file stays linear
- The dev corpus still matches every file, and every fixture passes
