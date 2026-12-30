# Accept the brackets behind the name of an implicit lambda parameter

Bounded context: `parser` (`LambdaTerm` in `src/parser/lambdas.rs`, `From<Implicit>` in `src/parser/projection.rs`). Prerequisite: none.

javac accepts a lambda whose implicit parameter has brackets behind its name. The parser reads them into `Implicit` and refuses the lambda at its end, because `gjf` could not answer for such a tree. It can now: the visitor refuses it as google-java-format does, and the walk reads the annotations of the brackets, both pinned by small tests on built trees. Remove the refusal, and give the brackets to the projection of the tree as those of an explicit parameter are given.

`analyzeParens` of `JavacParser` reads `(a[], b)` followed by an arrow as an implicit lambda only when the last name has no brackets: `(a, b[])` and `(a[])` are casts, `(a[] b)` is an explicit lambda. So the brackets stand on any parameter but the last, unless the list is cut off or an annotation is pushed back.

## Measured

At master f0fcebb06, by message, line and column, the column of jeer with the brackets refused at the end of the lambda. NPE stands for `java.lang.NullPointerException: Cannot invoke "com.sun.source.tree.Tree.getKind()" because "node" is null (...)`.

| source | oracle, gjf | oracle, unused-imports | jeer, both profiles |
| --- | --- | --- | --- |
| `class A { Object o = (a [], b) -> 1; }` | 1:22 NPE | the source | 1:24 ')' expected |
| `class A { Object o = (a @A [], b) -> 1; }` | 1:22 NPE | the source | 1:27 ')' expected |
| `class A { Object o = (var[], b) -> 1; }` | 1:22 NPE | the source | 1:26 ')' expected |
| `class A { Object o = (a, b [], c) -> 1; }` | 1:22 NPE | the source | 1:27 ')' expected |
| `class A { Object o = (a [] [], b) -> 1; }` | 1:22 NPE | the source | 1:24 ')' expected |
| `class A { Object o = (yield [], b) -> 1; }` | 1:22 NPE | the source | 1:28 ')' expected |
| `class A { Object o = (record [], b) -> 1; }` | 1:22 NPE | the source | 1:29 ')' expected |
| `class A { Object o = (a\u005b], b) -> 1; }` | 1:22 NPE | the source | 1:24 ')' expected |
| `class A { Object o = (a [/* c */], b) -> 1; }` | 1:22 NPE | the source | 1:24 ')' expected |
| `class A { Object o = (a [],, b) -> 1; }` | 1:22 NPE | the source | 1:24 ')' expected |
| `class A { Object o = (a [], b) -> (c [], d) -> 1; }` | 1:22 NPE | the source | 1:37 ')' expected |
| `class A { Object o = (Object) (a [], b) -> 1; }` | 1:31 NPE | the source | 1:33 ')' expected |
| `class A { Object o = g((a [], b) -> 1); }` | 1:24 NPE | the source | 1:26 ')' expected |
| `@X((a [], b) -> 1) class A { }` | 1:4 NPE | the source | 1:6 ')' expected |
| `class A { void f(Object o) { switch (o) { case R(@X((a [], b) -> 1) int x) -> { } } } }` | 1:53 NPE | the source | 1:55 ')' expected |
| `class A { void f(Object o) { switch (o) { case R r when g((a [], b) -> 1) -> { } } } }` | 1:59 NPE | the source | 1:61 ')' expected |
| `class A { void f(int x @X((a [], b) -> 1) []) { } }` | 1:27 NPE | the source | 1:29 ')' expected |
| `class A { void f(int @X((a, b [] @Y, d) -> 1) ... c) { } }` | 1:25 NPE | the source | 1:30 ')' expected |
| `class A { Object o = (a [], b) -> 1; int; }` | 1:41 <identifier> expected | the same | 1:24 ')' expected |
| `import p.X; class A { Object o = (a @X [], b) -> 1; }` | 1:34 NPE | the source | 1:39 ')' expected |
| `import p.X; import p.Y; class A { Object o = (a, b [] @Y [], c) -> { }; }` | 1:46 NPE | without `import p.X;` | 1:51 ')' expected |

The test `when_pipeline_with_a_lambda_javac_reads_with_brackets_behind_an_implicit_parameter_then_returns_the_refusal_at_the_first` in `src/gjf.rs` pins the refusal of such sources in both profiles, and the rows with `Start::Implicit` of `when_lambda_term_with_a_failure_behind_its_parenthesis_then_returns_it_committed` in `src/parser/lambdas.rs` pin its place. Both give way to the answers of the oracle here.

The refusal also makes javac's reading of annotations behind type parameters in a compact source (`<T> @X((a [], b) -> (a [], b) -> 1) int f() { }`) read nested lambdas again at every level: 1,600 of them take 4 seconds, where the same lambdas without brackets take 2.6 seconds when the innermost body is missing and 0.05 when it is not. Without the refusal the time grows with the depth again.

Among 7,500 generated sources of such parameters in the profile unused-imports, 62 are accepted by the oracle and refused by jeer today. Without the refusal, and with the brackets in the projection, each row above is answered as the oracle answers it in both profiles. Of 3,200 generated sources in the profile gjf and 1,800 in the profile unused-imports, 875 and 675 are answered as the oracle answers them that are not today, none differs anew, and the 14 and 5 that still differ do so today.

The fixtures `reject-lambda-implicit-array-parameter-after-newline` and `reject-lambda-implicit-array-parameter-after-comment` of the profile gjf hold such a lambda already; the fixture check compares neither message nor line.

## Done when
- Each row is refused in the profile gjf as the oracle refuses it, pinned by small tests and oracle fixtures
- Each row that the profile unused-imports of the oracle accepts is written as the oracle writes it, pinned by oracle fixtures
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by acceptance, message, line and column, and by output where both accept
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
