# Read the brackets behind the name of an implicit lambda parameter

Bounded context: `parser` (`ImplicitParameter` and `LambdaTerm` in `src/parser/lambdas.rs`). Prerequisite: none. Both profiles refuse all of these sources before and after this task: where javac refuses a source the message and the place become the oracle's, and where javac accepts it jeer goes on refusing it until 217z48d.

`implicitParameter` of `JavacParser` (JDK 25) calls `variableDeclaratorId` without a type, which reads the brackets behind the name with `bracketsOpt`, with their annotations, and goes on: the tree is a variable whose type is an array of nothing. Annotations that no bracket follows are refused where they start, or pushed back where `permitTypeAnnotationsPushBack` holds. jeer refuses the annotations although a `[` follows, and stops at a bracket without any. `ExplicitParameter` reads the same brackets with `Refusing(BracketsOpt, Message::IllegalStartOfExpression)`.

The parser cannot accept such a lambda yet, measured with the rule ported and nothing else changed:

- the profile gjf formats `class A { Object o = (a [], b) -> 1; }` (the visitor writes the brackets it finds behind a name), where google-java-format crashes
- the profile unused-imports removes the import of `import p.X; class A { Object o = (a @X [], b) -> 1; }`, which the oracle keeps: the walk of `src/gjf/walk.rs` does not look into an implicit parameter

So this task gives the tree its place and keeps the refusal: `Implicit` gets the dimensions that were read, and a lambda whose implicit parameter holds any is refused once it is read to its end, with the message jeer has today for a bracket (`')' expected` at the first of them). The refusal is the reader of the new field. 217z48c makes `gjf` read the field, 217z48d removes the refusal.

## Measured

At master f0fcebb06, by message, line and column, the same in both profiles.

| source | oracle | jeer |
| --- | --- | --- |
| `class A { Object o = (a, b @A []` | 1:33 reached end of file while parsing | 1:28 illegal start of expression |
| `class A { Object o = (a, b @A [] ;` | 1:33 ')' expected | 1:28 illegal start of expression |
| `class A { Object o = (a, b []` | 1:30 reached end of file while parsing | 1:27 ')' expected |
| `class A { Object o = (a, b [] ;` | 1:30 ')' expected | 1:27 ')' expected |
| `class A { Object o = (a, b @X [] @Y` | 1:34 reached end of file while parsing | 1:28 illegal start of expression |
| `class A { Object o = (a [] @X, b) -> 1; }` | 1:28 illegal start of expression | 1:24 ')' expected |
| `class A { Object o = (a, b [] @X, c) -> 1; }` | 1:31 illegal start of expression | 1:27 ')' expected |
| `class A { Object o = (a, b [], c ->` | 1:33 ')' expected | 1:27 ')' expected |
| `class A { Object o = (a, b [], c) ; }` | 1:34 -> expected | 1:27 ')' expected |
| `class A { Object o = (a, b [], c)` | 1:34 reached end of file while parsing | 1:27 ')' expected |
| `class A { Object o = (a [], b) ->` | 1:34 reached end of file while parsing | 1:24 ')' expected |
| `class A { Object o = (a [], b) -> 1 #; }` | 1:37 illegal character: '#' | 1:24 ')' expected |
| `class A { Object o = (a [], b) -> { # }; }` | 1:37 illegal character: '#' | 1:24 ')' expected |

These agree today and must stay:

| source | oracle and jeer |
| --- | --- |
| `class A { Object o = (a, b @A []) -> 1; }` | 1:24 ')' expected |
| `class A { Object o = (a, b []) -> 1; }` | 1:24 ')' expected |
| `class A { Object o = (a, b @A` | 1:28 reached end of file while parsing |
| `class A { Object o = (a [], b` | 1:27 '.class' expected |
| `class A { Object o = (a @X, b) -> 1; }` | 1:25 illegal start of expression |
| `class A { Object o = (_ [], b) -> 1; }` | 1:23 the underscore keyword '_' is not allowed to be followed by brackets |
| `class A { Object o = (a, b [] [, c) -> 1; }` | 1:24 ')' expected |
| `class A { Object o = (a, b @X(new int[] @Y {}) [], c) -> 1; }` | 1:41 illegal start of expression |
| `class A { Object o = (a [@X] [], b) -> 1; }` | 1:28 illegal start of expression |
| `class A { Object o = (a [] ..., b) -> 1; }` | 1:31 <identifier> expected |
| `class A { Object o = (a [#], b) -> 1; }` | 1:26 illegal character: '#' |
| `class A { void f(int @X((a, b @Y) -> 1) ... c) { } }` | 1:27 ')' expected |

javac accepts these, so they stay refused here, with another message than the oracle's in the profile gjf (NPE stands for `java.lang.NullPointerException: Cannot invoke "com.sun.source.tree.Tree.getKind()" because "node" is null (...)`) and against the oracle's acceptance in the profile unused-imports:

| source | oracle, gjf | oracle, unused-imports | jeer |
| --- | --- | --- | --- |
| `class A { Object o = (a [], b) -> 1; }` | 1:22 NPE | the source | 1:24 ')' expected |
| `class A { Object o = (a @A [], b) -> 1; }` | 1:22 NPE | the source | 1:25 illegal start of expression |
| `class A { Object o = (var[], b) -> 1; }` | 1:22 NPE | the source | 1:26 ')' expected |
| `class A { Object o = (a [], b) -> 1; int; }` | 1:41 <identifier> expected | the same | 1:24 ')' expected |
| `class A { void f(int @X((a, b [] @Y, d) -> 1) ... c) { } }` | 1:25 NPE | the source | 1:30 ')' expected |

Among 6,000 generated sources of such parameters (whole and cut at every token), 261 differ from the oracle today in the profile gjf, none in acceptance. With the rule ported and the refusal at the end of the lambda 168 of them agree, none differs anew and none is accepted; the 46 that javac accepts stay refused.

Of the 151,054 prefixes of the fixture inputs, 22 change their answer with it in each profile, all of them prefixes of the two fixtures that hold `r = (a [], b) -> 1;`: 4 come to agree with the oracle, 18 still differ in message or place (the end of the file behind the lambda, and the whole inputs, which javac accepts), and none that agrees today differs.

## Done when
- Each row of the first table is reported as the oracle does, pinned by small tests
- Each row of the second table still is
- No source of the third table is accepted in either profile, pinned by small tests
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
