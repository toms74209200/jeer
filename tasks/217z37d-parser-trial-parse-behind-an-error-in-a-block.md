# Read a block on behind a syntax error as javac's trial does

Bounded context: `parser`. Prerequisite: 217z37c.

In the body of a top level method the trial goes on behind a syntax error: the statement is finished by javac's methods (`parExpression`, `variableInitializer`, `arguments` and the others accept what is there and leave what is not), and `blockStatements` skips with `skip(false, true, true, true)` while `token.pos <= errorEndPos`, at most once at the same token. `checkExprStat` then logs "not a statement" for the next expression that is none, and for the erroneous one itself when its tree is no statement expression (`void main ( ) { (`, `System.`). Port `blockStatements` with `errorEndPos` and `skip`, and the statements as recovered productions: `RecoveredBlock` and `RecoveredBlockStatement` in `src/parser/modifiers.rs` read a block of an annotation argument today without the skip and with the strict statement first.

Measured at the head of 217z37a, profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `void f() { g(1 2); x + 1; }` | 1:22 not a statement | 1:15 ')' or ',' expected |
| `void f() { int y = ; x + 1; }` | 1:24 not a statement | 1:20 illegal start of expression |
| `void f() { if (a { } x + 1; }` | 1:24 not a statement | 1:17 ')' expected |
| `void f() { x = 1 x + 1; }` | 1:20 not a statement | 1:17 ';' expected |
| `void f() { while (a { x + 1; } }` | 1:25 not a statement | 1:20 ')' expected |
| `void f() { for (;; { } x + 1; }` | 1:26 not a statement | 1:20 illegal start of expression |
| `void f() { return x x + 1; }` | 1:23 not a statement | 1:20 ';' expected |
| `void f() { try { g(1 2); } finally { } y + 1; }` | 1:42 not a statement | 1:21 ')' or ',' expected |
| `void f() { x = new B; y + 1; }` | 1:25 not a statement | 1:21 '(' or '[' expected |
| `void main() { A < var` | 1:17 not a statement | 1:19 reached end of file while parsing |
| `void main ( ) { (` | 1:17 not a statement | 1:18 reached end of file while parsing |
| `void main(){System.` | 1:19 not a statement | 1:20 reached end of file while parsing |
| `void main() { break this; }` | 1:21 not a statement | 1:20 ';' expected |
| `void main() { b: x a() }` | 1:20 variable declaration not allowed here | 1:21 ';' expected |
| `void main() { b: @A this: a(); }` | 1:21 as of release 8, 'this' is allowed as the parameter name for the receiver type only (...) | 1:21 illegal start of type |
| `void main() { g(D<?> @Y []::m); }` | 1:15 not a statement | 1:19 illegal start of expression |
| `Object o = @A this.class;` | 1:25 no annotations are allowed in the type of a class literal | 1:20 <identifier> expected |
| `void f() { g(() -> { int 1; }); y + 1; }` | 1:22 not a statement | the same |
| `class A { void f() { int y = ; x + 1; } }` | 1:30 illegal start of expression | the same |

Of the 1,383 generated differences counted in 217z37b, the oracle answers 254 with "not a statement", 57 with "variable declaration not allowed here" and 29 with "class, interface or enum declaration not allowed here". Of 80,000 sources generated for bodies at the head of 217z28, 406 differed this way.

A bad token behind such a block, as in 217z37c, measured at the head of 217z25d, the same in the profile unused-imports:

| source | oracle | jeer |
| --- | --- | --- |
| `void f() { g(1 2) } } #` | 1:15 ')' or ',' expected | 1:23 illegal character: '#' |
| `void f() { catch (@X A _) { } } } #` | 1:12 'catch' without 'try' | 1:35 illegal character: '#' |
| `void f() { g(q -> { return 1; }) } } #` | 1:33 ';' expected | 1:38 illegal character: '#' |
| `void f() { int[] a = {1 2}; } class A { } #` | 1:24 '}' expected | 1:43 illegal character: '#' |
| `void f() { g(1 2); } #` | 1:22 illegal character: '#' | the same |

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column; every accepted source stays accepted and every refused one refused
- Accepted sources are not parsed more slowly, no nesting shape takes more stack, and a refused long file stays linear
- The dev corpus still matches every file, and every fixture passes
