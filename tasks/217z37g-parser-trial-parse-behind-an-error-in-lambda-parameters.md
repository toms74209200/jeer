# Read lambda parameters on behind a syntax error as javac's trial does

Bounded context: `parser`. Prerequisite: 217z37d.

A lambda in the initializer of a top level field or in the body of a top level method has its parameters read by `formalParameters(true, false)` in the trial, which goes on behind a bad parameter, and `lambdaExpressionOrStatementRest` then logs what it finds in the list (the kinds mixed, the varargs not last, the names `_`, `this`, `assert` and `enum`). `RecoveredExplicitParameters` in `src/parser/lambdas.rs` does so for a lambda in an annotation argument; use it for the trial of the member too.

Measured at the head of 217z37a, profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `Object o = (D b,` | 1:12 invalid lambda parameter declaration (...) | 1:17 reached end of file while parsing |
| `Object o = (a, int, _) -> { };` | 1:21 underscore not allowed here (...) | 1:15 ')' expected |
| `Object o = (A @B [] @B _) -> 1;` | 1:24 underscore not allowed here | 1:21 illegal start of expression |
| `Object o = (sealed, assert, enum\n@X [])` | 1:21 as of release 1.4, 'assert' is a keyword, and may not be used as an identifier | 1:13 'sealed' is not allowed here |
| `Object o = (a,a...,b [][]) = { return 1` | 1:19 varargs parameter must be the last parameter | 1:19 <identifier> expected |
| `Object o = (this[], this @X @Y [ ] = b -> 1;` | 1:21 as of release 8, 'this' is allowed as the parameter name for the receiver type only (...) | 1:18 illegal start of expression |
| `Object o = (c[/* e */] , assert) 1;` | 1:26 as of release 1.4, 'assert' is a keyword, and may not be used as an identifier | 1:23 ')' expected |
| `Object o = (non,a b, ) = { g(); };` | 1:12 invalid lambda parameter declaration (...) | 1:22 illegal start of type |
| `Object o = (permits,\n      D b ...` | 1:12 invalid lambda parameter declaration (...) | 1:13 'permits' is not allowed here |
| `Object o = (a...,\n      yield` | 1:17 varargs parameter must be the last parameter | 1:17 <identifier> expected |
| `Object o = (int a, a [ }` | 1:12 invalid lambda parameter declaration (...) | 1:23 ']' expected |
| `void f() { g((b, a.b, enum) -> { }); }` | 1:23 as of release 5, 'enum' is a keyword, and may not be used as an identifier | 1:18 <identifier> expected |
| `void f() { g((when, a.b@X [/* e */])->a` | 1:39 not a statement | 1:19 ')' expected |
| `void f() { g((final a, a..., int a, assert /* c */ @X(1)` | 1:28 varargs parameter must be the last parameter | 1:22 <identifier> expected |
| `Object o = (var[] @B x) -> 1;` | 1:19 illegal start of expression | the same |
| `class A { Object o = (a, int, _) -> { }; }` | 1:25 ')' expected | the same |

Of the 1,383 generated differences counted in 217z37b, the oracle answers 21 with "invalid lambda parameter declaration".

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column; every accepted source stays accepted and every refused one refused
- Accepted sources are not parsed more slowly, no nesting shape takes more stack, and a refused long file stays linear
- The dev corpus still matches every file, and every fixture passes
