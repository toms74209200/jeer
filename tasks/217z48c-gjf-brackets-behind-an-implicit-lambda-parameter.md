# Refuse the brackets of an implicit lambda parameter as google-java-format does

Bounded context: `gjf` (`typed_lambda` in `src/gjf/visitor/lambdas.rs`, `typed_declared` in `src/gjf/visitor/declared.rs`, `Walk for Lambda` in `src/gjf/walk.rs`). Prerequisite: none. No source changes its answer: the parser refuses every lambda whose implicit parameter has brackets until 217z48d, so the trees of this task are built by its small tests.

javac accepts `(a [], b) -> 1`: the parameter `a` is a variable whose type is an array of nothing. google-java-format 2.0.0 and its `RemoveUnusedImports` then do this:

- `visitLambdaExpression` syncs to the start of the lambda, writes `(` and calls `visitVariables` for each parameter in turn. For a parameter with a type `variableFragmentDims` calls `DimensionHelpers.extractDims`, which follows the array type to its element type, finds none, and throws: `java.lang.NullPointerException: Cannot invoke "com.sun.source.tree.Tree.getKind()" because "node" is null (...)`. The place is that of the last sync, the start of the lambda, whichever parameter has the brackets, and the parameters before it are written first.
- the scanner of `RemoveUnusedImports` reads the annotations of those brackets like any other, so an import they name is used.

In jeer `typed_lambda` gives every implicit parameter `dimensions: &[]`, and `typed_declared` then writes the brackets it finds behind the name in the tokens, so the lambda would be formatted. `Walk for Lambda` passes over implicit parameters. Give `typed_declared` the dimensions of `Implicit`, a boxed slice that the parser fills, refuse a declaration without a type that has any as google-java-format does (the other crashes of the formatter are written with `rejected` at `input_position`: look for `java.lang.` in `src/gjf/visitor`), and walk the dimensions of implicit parameters as those of explicit ones are walked.

## Measured

At master f0fcebb06, by message, line and column. jeer refuses each source in the parser, in both profiles. NPE stands for the message above.

| source | oracle, gjf |
| --- | --- |
| `class A { Object o = (a [], b) -> 1; }` | 1:22 NPE |
| `class A { Object o = (a, b [], c) -> 1; }` | 1:22 NPE |
| `class A { Object o = (a, b, c [], d) -> 1; }` | 1:22 NPE |
| `class A { Object o = (a @X [] @Y [], b) -> 1; }` | 1:22 NPE |
| `class A { Object o = (a [], b [], c) -> { }; }` | 1:22 NPE |
| `class A { Object o = (Object) (a [], b) -> 1; }` | 1:31 NPE |
| `class A { Object o = g(x, (a [], b) -> 1, y); }` | 1:27 NPE |
| `class A { Object o = x ? (a [], b) -> 1 : 2; }` | 1:26 NPE |
| `class A { Object o = (x)->(c[], d) -> 1; }` | 1:25 NPE (the cleanup has removed the parentheses of `x`) |
| `@X((a [], b) -> 1) class A { }` | 1:4 NPE |
| `class A { void f(Object o) { switch (o) { case R r when g((a [], b) -> 1) -> { } } } }` | 1:59 NPE |
| a class whose method calls `g(x,` and on the next lines `(a,` and `b [], c) -> 1);` | NPE at the `(` of the lambda, on its own line |

The unused import step of the oracle, each source on one line:

| source | oracle, unused-imports |
| --- | --- |
| `import p.X; class A { Object o = (a @X [], b) -> 1; }` | the source |
| `import p.X; import p.Y; class A { Object o = (a @X [], b) -> 1; }` | without `import p.Y;` |
| `import p.Z; class A { Object o = (a @X(Z.class) [], b) -> 1; }` | the source |
| `import p.X; import p.Y; class A { Object o = (a, b [] @Y [], c) -> { }; }` | without `import p.X;` |
| `import p.X; class A { Object o = (a, b [] @p.X [], c) -> { }; }` | without the import |
| `import p.X; class A { Object o = (a [], b) -> 1; }` | without the import |

## Done when
- The visitor refuses a lambda whose implicit parameter has brackets, on the first, a middle or the parameter before the last, annotated or not, with the oracle's message at the start of the lambda, pinned by small tests on trees built for them
- The walk gives a reader the annotations of those brackets, pinned by small tests on such trees with the reader of the unused imports
- The cleanup that removes the parentheses of a lone implicit parameter still leaves the other lists alone
- No generated source and no prefix of a fixture changes its answer in any profile
- The dev corpus still matches every file, and every fixture passes
